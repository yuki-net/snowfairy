//! 接続単位の拡張宣言。Host の変更を共有設定の正本にしない。
use std::{
    collections::BTreeSet,
    sync::{Arc, Mutex, Weak, mpsc},
};

use sf_protocol::localization::{
    ActiveLocale, ExtensionLocalizations, LocaleId, LocalePack, MessageId,
};
use sf_protocol::settings::{ExtensionSettingsCatalog, SettingValue, SettingsError, SettingsScope};
use sf_protocol::wire::{HostExtension, HostExtensionContributions, HostExtensionsListResponse};

use crate::state::SettingsModel;
use crate::state::settings_resolve::ResolvedSettings;

const MAX_DECLARATIONS: usize = 256;
const MAX_BYTES: usize = 256 * 1024;

/// 特定の接続で有効な宣言。値の保存先は持たない。
#[derive(Clone)]
pub struct ExtensionContributionSnapshot(Arc<Snapshot>);

struct Snapshot {
    extensions: Vec<HostExtension>,
    contributions: Vec<HostExtensionContributions>,
    settings: ExtensionSettingsCatalog,
    translations: ExtensionLocalizations,
    core_locales: Vec<LocalePack>,
}

impl ExtensionContributionSnapshot {
    pub fn extensions(&self) -> &[HostExtension] {
        &self.0.extensions
    }
    pub fn contributions(&self) -> &[HostExtensionContributions] {
        &self.0.contributions
    }
    /// 現在稼働中の拡張が宣言した View を、提供元と共に列挙する。
    /// enabled は次回起動時の設定なので、現在の表示可否には active を使う。
    pub fn active_views(
        &self,
    ) -> impl Iterator<Item = (&str, &sf_protocol::extension_ui::ContributedView)> + '_ {
        self.contributions()
            .iter()
            .filter(move |entry| {
                self.extensions().iter().any(|extension| {
                    extension.id == entry.extension_id && extension.active == Some(true)
                })
            })
            .flat_map(|entry| {
                entry.views.iter().flat_map(move |views| {
                    views
                        .views
                        .iter()
                        .map(move |view| (entry.extension_id.as_str(), view))
                })
            })
    }

    pub fn active_view(
        &self,
        owner: &str,
        content_type: &str,
    ) -> Option<&sf_protocol::extension_ui::ContributedView> {
        self.active_views()
            .find(|(extension, view)| *extension == owner && view.content_type == content_type)
            .map(|(_, view)| view)
    }

    pub fn has_active_view(&self, owner: &str, content_type: &str) -> bool {
        self.active_view(owner, content_type).is_some()
    }

    /// 稼働中の拡張が公開したパネル外宣言。停止中の拡張は含めない。
    pub fn active_chrome(
        &self,
    ) -> impl Iterator<Item = (&str, &sf_protocol::extension_ui::StaticChrome)> + '_ {
        self.contributions()
            .iter()
            .filter(move |entry| {
                self.extensions().iter().any(|extension| {
                    extension.id == entry.extension_id && extension.active == Some(true)
                })
            })
            .filter_map(|entry| {
                entry
                    .chrome
                    .as_ref()
                    .map(|chrome| (entry.extension_id.as_str(), chrome))
            })
    }
    pub fn core_locales(&self) -> &[LocalePack] {
        &self.0.core_locales
    }

    pub fn resolve_text(&self, owner: &str, locale: &LocaleId, message: &MessageId) -> String {
        self.0.translations.resolve(owner, locale, message)
    }

    /// アプリが公開する現在言語の契約を使って拡張の文言を解決する。
    pub fn resolve_text_for(
        &self,
        owner: &str,
        context: &impl ActiveLocale,
        message: &MessageId,
    ) -> String {
        self.0.translations.resolve_for(owner, context, message)
    }
}

struct State {
    source: u64,
    model: Weak<SettingsModel>,
    generation: u64,
    current: Option<ExtensionContributionSnapshot>,
    subscribers: Vec<mpsc::Sender<Option<ExtensionContributionSnapshot>>>,
}

impl Drop for State {
    fn drop(&mut self) {
        if let Some(model) = self.model.upgrade() {
            model.remove_contribution_source(self.source);
        }
    }
}

/// 1 接続が所有する宣言と非同期応答の世代。複数接続で共有しない。
#[derive(Clone)]
pub struct ExtensionContributionSession {
    model: Arc<SettingsModel>,
    state: Arc<Mutex<State>>,
}

impl ExtensionContributionSession {
    pub(crate) fn new(model: Arc<SettingsModel>) -> Self {
        let source = model.new_contribution_source();
        let state = State {
            source,
            model: Arc::downgrade(&model),
            generation: 0,
            current: None,
            subscribers: Vec::new(),
        };
        Self {
            model,
            state: Arc::new(Mutex::new(state)),
        }
    }

    /// 応答を要求する前に呼ぶ。同じ接続の古い応答を無効にする。
    pub fn begin_reload(&self) -> u64 {
        let mut state = self.state.lock().unwrap();
        state.generation = state
            .generation
            .checked_add(1)
            .expect("extension generation overflow");
        state.generation
    }

    /// 接続終了時はこの接続の宣言だけを除き、保存済み設定は残す。
    pub fn disconnect(&self) {
        let mut state = self.state.lock().unwrap();
        state.generation = state
            .generation
            .checked_add(1)
            .expect("extension generation overflow");
        self.model.remove_contribution_source(state.source);
        state.current = None;
        Self::publish(&mut state);
    }

    pub fn snapshot(&self) -> Option<ExtensionContributionSnapshot> {
        self.state.lock().unwrap().current.clone()
    }

    pub fn subscribe(&self) -> mpsc::Receiver<Option<ExtensionContributionSnapshot>> {
        let (sender, receiver) = mpsc::channel();
        self.state.lock().unwrap().subscribers.push(sender);
        receiver
    }

    /// 全宣言と既存の保存値を検証してから一括適用する。古い応答は false。
    pub fn apply(
        &self,
        generation: u64,
        response: HostExtensionsListResponse,
    ) -> Result<bool, SettingsError> {
        if self.state.lock().unwrap().generation != generation {
            return Ok(false);
        }
        let snapshot = build_snapshot(response.extensions, response.contributions);
        let mut state = self.state.lock().unwrap();
        if state.generation != generation {
            return Ok(false);
        }
        let snapshot = snapshot?;
        let replacement = snapshot.clone();
        self.model
            .with_validated_extension_catalog(state.source, &snapshot.0.settings, || {
                state.current = Some(replacement);
                Self::publish(&mut state);
            })?;
        Ok(true)
    }

    pub fn resolved(&self) -> Option<ResolvedSettings> {
        let state = self.state.lock().unwrap();
        state.current.as_ref().map(|snapshot| {
            self.model
                .resolved_with_extension_catalog(&snapshot.0.settings)
        })
    }

    /// 接続が保持する定義と許可されたスコープで保存する。I/O を含むため worker で呼ぶ。
    pub fn update(
        &self,
        scope: SettingsScope,
        values: &[(&str, Option<SettingValue>)],
    ) -> Result<(), SettingsError> {
        let mut state = self.state.lock().unwrap();
        let snapshot = state
            .current
            .as_ref()
            .ok_or_else(|| SettingsError::new("拡張の宣言がありません"))?;
        self.model
            .update_with_extension_catalog(&snapshot.0.settings, scope, values)?;
        Self::publish(&mut state);
        Ok(())
    }

    fn publish(state: &mut State) {
        let snapshot = state.current.clone();
        state
            .subscribers
            .retain(|sender| sender.send(snapshot.clone()).is_ok());
    }
}

fn locale_pack(
    locale: &str,
    messages: &std::collections::BTreeMap<String, String>,
) -> Result<LocalePack, SettingsError> {
    let manifest =
        serde_json::json!({"id": locale, "name": locale, "version": "1", "fallback": "en-US"});
    let contents =
        serde_json::to_string(messages).map_err(|error| SettingsError::new(error.to_string()))?;
    LocalePack::from_json(&manifest.to_string(), &[&contents])
        .map_err(|error| SettingsError::new(format!("翻訳データが不正です: {error:?}")))
}

mod snapshot_build;
use snapshot_build::*;
#[cfg(test)]
mod tests;
