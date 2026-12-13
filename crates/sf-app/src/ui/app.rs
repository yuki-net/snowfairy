#[cfg(not(target_family = "wasm"))]
use gpui::Application;
use gpui::{App, AppContext};
use sf_editor::state::{ConversationSession, EditorSession};
use sf_files::ProcessSession;
use sf_terminal::state::TerminalSession;
use sf_workspace::client_state::SettingsSession;

use crate::ui::root::DesktopRoot;

/// Workspace の view state 共有のハンドル。Desktop は購読 session、Web は watch。
pub use sf_workspace::runtime::session_view::SessionViewHandle;

pub(crate) use sf_workspace::actions::*;
pub(crate) use sf_workspace::commands::InvokeCommand;
pub use sf_workspace::{ConnectionIdentity, WorkspaceOption};
pub(crate) fn shortcut_label(
    cx: &gpui::App,
    command: &sf_protocol::extension_ui::CommandId,
) -> String {
    cx.try_global::<crate::ui::keymap::KeymapRegistry>()
        .map(|registry| registry.shortcut_label(command))
        .unwrap_or_default()
}

#[cfg(not(target_family = "wasm"))]
pub type ExtensionManager = std::sync::Arc<
    dyn Fn(sf_protocol::editor_core::WorkspaceId, String, bool) -> Result<(), String> + Send + Sync,
>;

#[cfg(not(target_family = "wasm"))]
pub type ExtensionCapabilityManager = std::sync::Arc<
    dyn Fn(
            sf_protocol::editor_core::WorkspaceId,
            String,
            Option<sf_workspace::client_state::HostExtensionSetCapabilityRequest>,
        ) -> Result<sf_workspace::client_state::HostExtensionCapabilitiesResponse, String>
        + Send
        + Sync,
>;

/// 外部拡張の Client 実装を作る。Window ごとに 1 度だけ呼ぶ。
pub type ExtensionsFactory =
    std::sync::Arc<dyn Fn() -> Vec<Box<dyn crate::ui::composition::ClientExtension>> + Send + Sync>;

/// 招待リンクを受け取って接続を開く経路。
pub(crate) type InviteConnector =
    std::sync::Arc<dyn Fn(String) -> Result<(), String> + Send + Sync>;

/// クリップボードの文字列が招待リンクなら、その文字列を返す。
///
/// ページ URL や通常のコピーを接続先として扱わないよう、接頭辞だけを見る。
pub(crate) fn invite_link_in(text: Option<String>) -> Option<String> {
    let text = text?.trim().to_owned();
    if text.starts_with(sf_workspace::client_state::INVITE_SCHEME)
        || text.starts_with(sf_workspace::client_state::INVITE_FRAGMENT_PREFIX)
    {
        Some(text)
    } else {
        None
    }
}

#[cfg(test)]
mod invite_link_tests {
    use super::invite_link_in;

    #[test]
    fn only_invite_links_are_taken_from_the_clipboard() {
        let token = "ab".repeat(32);
        let sha256 = "cd".repeat(32);
        let scheme =
            format!("snowfairy://connect?host=127.0.0.1:4787&token={token}&sha256={sha256}");
        assert_eq!(
            invite_link_in(Some(format!("  {scheme}  "))).as_deref(),
            Some(scheme.as_str())
        );
        assert!(
            invite_link_in(Some(format!("#/connect?host=127.0.0.1:4787&token={token}"))).is_some()
        );
        // ページ URL や無関係なコピーは接続に使わない。
        assert_eq!(
            invite_link_in(Some(format!(
                "http://127.0.0.1:4747/#/connect?token={token}"
            ))),
            None
        );
        assert_eq!(invite_link_in(Some("const value = 1;".to_owned())), None);
        assert_eq!(invite_link_in(Some("  ".to_owned())), None);
        assert_eq!(invite_link_in(None), None);
    }
}

pub struct DesktopServices {
    pub(crate) connect_host: Option<std::sync::Arc<dyn Fn() -> Result<(), String> + Send + Sync>>,
    /// 招待リンクを渡して接続を開く経路。リンクの検証と起動は受け取る側が行う。
    pub(crate) connect_invite: Option<InviteConnector>,
    pub(crate) connection: Option<ConnectionIdentity>,
    /// 外部拡張の Client 実装。Window ごとに個体を作り直す。
    pub(crate) extensions: ExtensionsFactory,
    pub(crate) terminal: TerminalSession,
    pub(crate) extension_terminal: bool,
    pub(crate) conversation: ConversationSession,
    pub(crate) settings: SettingsSession,
    pub(crate) process: ProcessSession,
    pub(crate) panels: sf_workspace::client_state::PanelsSession,
    /// Desktop からの Web 招待発行と端末管理。リモート接続では `None`。
    pub(crate) web_access_control:
        Option<std::sync::Arc<dyn sf_workspace::client_state::WebAccessControl>>,
    pub(crate) workbench_watch: Option<sf_workspace::client_state::WorkbenchWatch>,
    /// アプリ側の更新処理。install layout を検出できない実行では持たない。
    pub(crate) updater: Option<UpdaterHandle>,
    /// Workspace の view state 共有。Web は接続側の watch をそのまま渡す。
    pub(crate) session_view: Option<SessionViewHandle>,
    /// 直近の公開宣言とウィンドウ配置。保存先を持たない実行では `None`。
    pub(crate) declaration_cache: Option<sf_workspace::client_state::DeclarationCache>,
    #[cfg(not(target_family = "wasm"))]
    pub(crate) extension_loader: Option<crate::ui::extension_loading::Loader>,
    #[cfg(not(target_family = "wasm"))]
    pub(crate) extension_manager: Option<ExtensionManager>,
    #[cfg(not(target_family = "wasm"))]
    pub(crate) extension_capability_manager: Option<ExtensionCapabilityManager>,
}

/// 更新処理の共有 handle。UI は Controller だけを呼び、状態は Watch を購読する。
#[derive(Clone)]
pub struct UpdaterHandle {
    pub(crate) controller: std::sync::Arc<dyn sf_workspace::client_state::UpdateController>,
    pub(crate) watch: sf_workspace::client_state::UpdateWatch,
    pub(crate) interval: std::time::Duration,
    /// 設定変更の通知。方針が変わったときだけ再確認する。
    pub(crate) settings_changed: Option<std::sync::Arc<dyn Fn() + Send + Sync>>,
}

impl UpdaterHandle {
    pub fn new(
        controller: std::sync::Arc<dyn sf_workspace::client_state::UpdateController>,
        watch: sf_workspace::client_state::UpdateWatch,
        interval: std::time::Duration,
    ) -> Self {
        Self {
            controller,
            watch,
            interval,
            settings_changed: None,
        }
    }

    pub fn with_settings_changed(mut self, changed: impl Fn() + Send + Sync + 'static) -> Self {
        self.settings_changed = Some(std::sync::Arc::new(changed));
        self
    }

    pub fn notify_settings_changed(&self) {
        if let Some(changed) = &self.settings_changed {
            changed();
        }
    }
}

include!("part1.rs");

impl DesktopServices {
    /// 接続先の v2 拡張の宣言パネルを有効にする。
    pub fn with_panels_session(
        mut self,
        panels: sf_workspace::client_state::PanelsSession,
    ) -> Self {
        self.panels = panels;
        self
    }
}
