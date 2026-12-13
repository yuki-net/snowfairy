use super::*;

impl Shell {
    pub fn set_status(&mut self, status: String, cx: &mut Context<Self>) {
        self.status = status;
        cx.notify();
    }
    /// 通常の status と独立した警告を設定する。空文字列で解除する。
    pub fn set_warning(&mut self, warning: String, cx: &mut Context<Self>) {
        if self.warning == warning {
            return;
        }
        self.warning = warning;
        cx.notify();
    }
    pub fn set_locale(
        &mut self,
        locale: sf_protocol::localization::LocaleId,
        cx: &mut Context<Self>,
    ) {
        let _ = self.locale.set_active(&locale);
        self.notification_center
            .update(cx, |center, cx| center.set_locale(&locale, cx));
        cx.notify();
    }
    /// 新規 View の生成だけを制御する。既存のタブは一時切断で終了しない。
    pub fn set_view_available(&mut self, view: ViewId, available: bool, cx: &mut Context<Self>) {
        self.feature_registry.set_view_available(view, available);
        self.synchronize_view_instances(cx);
        cx.notify();
    }

    /// View の登録名だけを差し替え、タブ個体と接続中の Resource を維持する。
    pub fn can_rekey_extension_view(&self, old: &ViewId, new: &ViewId) -> bool {
        self.feature_registry.can_rekey_view(old, new)
    }
    pub fn rekey_extension_view(
        &mut self,
        old: &ViewId,
        new: &ViewId,
        cx: &mut Context<Self>,
    ) -> bool {
        if !self.feature_registry.rekey_view(old, new) {
            return false;
        }
        let tabs = self
            .shell
            .layout
            .placements()
            .into_iter()
            .map(|(tab, _)| tab)
            .filter(|tab| tab.view_id() == Some(old))
            .collect::<Vec<_>>();
        for tab in tabs {
            self.shell
                .layout
                .rebind_tab(&tab, tab.with_view(new.clone()));
        }
        if let Some(value) = self.extension_view_titles.remove(old) {
            self.extension_view_titles.insert(new.clone(), value);
        }
        if self.shell.hidden_view_types.remove(old) {
            self.shell.hidden_view_types.insert(new.clone());
        }
        self.shell.unregistered_view_types.remove(old);
        self.shell.unregistered_view_types.remove(new);
        self.synchronize_view_instances(cx);
        self.refresh_feature_activation(cx);
        cx.notify();
        true
    }
    /// 拡張の表示だけを隠す。Layout の保存値と他の非表示条件は変えない。
    pub fn set_view_hidden(&mut self, view: ViewId, hidden: bool, cx: &mut Context<Self>) {
        let changed = if hidden {
            self.shell.hidden_view_types.insert(view)
        } else {
            self.shell.hidden_view_types.remove(&view)
        };
        if changed {
            self.synchronize_view_instances(cx);
            self.refresh_feature_activation(cx);
            cx.notify();
        }
    }
    /// View の表示名は提供元の翻訳を使い、選択言語の変更時にも解決し直す。
    pub fn set_extension_view_title(
        &mut self,
        view: ViewId,
        snapshot: sf_app_core::client_state::ExtensionContributionSnapshot,
        owner: String,
        title: sf_protocol::localization::MessageId,
        cx: &mut Context<Self>,
    ) {
        self.extension_view_titles
            .insert(view, (snapshot, owner, title));
        cx.notify();
    }

    pub fn set_extension_view_command(
        &mut self,
        view: ViewId,
        command: Option<sf_protocol::extension_ui::CommandId>,
        default_zone: ZonePosition,
        multiple_instances: bool,
        cx: &mut Context<Self>,
    ) {
        self.feature_registry
            .set_view_default_zone(&view, default_zone);
        self.feature_registry.set_view_instance_policy(
            &view,
            if multiple_instances {
                sf_protocol::extension_ui::ToolInstancePolicy::Multiple
            } else {
                sf_protocol::extension_ui::ToolInstancePolicy::Shared
            },
        );
        if !self.feature_registry.set_view_open_command(view, command) {
            tracing::warn!("拡張の View コマンドが重複しています");
        }
        cx.notify();
    }

    pub(super) fn contribution_title(
        &self,
        contribution: &sf_protocol::extension_ui::UiContribution,
    ) -> String {
        contribution
            .view
            .as_ref()
            .and_then(|view| self.extension_view_titles.get(view))
            .map(|(snapshot, owner, title)| snapshot.resolve_text_for(owner, &self.locale, title))
            .unwrap_or_else(|| self.locale.resolve(&contribution.title))
    }
}
