use std::path::PathBuf;

pub use sf_protocol::document::Encoding;
pub use sf_protocol::wire::{
    HostExtension, HostExtensionCapabilitiesResponse, HostExtensionCapability,
    HostExtensionSetCapabilityRequest,
};

mod connection_display;
mod declaration_cache;
mod document_close;
mod document_tab;
mod extension_contributions;
mod extension_dispatch;
#[cfg(any(target_arch = "wasm32", test))]
mod extension_management;
mod notifications;
mod panels;
mod settings_resolve;
mod settings_store;
mod update;
mod view_state;
mod web_control;
mod workbench_sync;
// Session 共有の適用判定は platform 共通。Desktop だけが背景 thread で受信する。
mod session_view;
pub use connection_display::{
    connected_host_label, connected_workspace_name, connection_label, host_label,
    host_name_from_url, short_workspace_label, window_title, workspace_label,
};
pub use declaration_cache::{
    DECLARATION_CACHE_TTL_SECONDS, DECLARATION_CACHE_VERSION, DeclarationCache,
    DeclarationCacheRecord, DeclarationCacheRepository, RestoredDeclarations,
};
pub use document_close::{DocumentCloseFailure, DocumentCloseProgress, DocumentCloseStage};
pub use document_tab::DocumentTab;
pub use extension_contributions::{ExtensionContributionSession, ExtensionContributionSnapshot};
pub use extension_dispatch::{ExtensionDispatch, ExtensionDispatchError, ExtensionEventStream};
pub use notifications::{SessionViewHandle, SyncEvent, SyncNotifications};
pub use panels::PanelsSession;
pub use session_view::{SessionViewCursor, SessionViewReplica, SessionViewWatch};
#[cfg(not(target_arch = "wasm32"))]
pub use session_view::{SessionViewSession, SessionViewSync};
pub use settings_resolve::{ResolvedSetting, ResolvedSettings};
pub use settings_store::{SettingsModel, SettingsWatch};
pub use sf_protocol::wire::{INVITE_FRAGMENT_PREFIX, INVITE_SCHEME};
pub use update::{UpdateController, UpdateStatus, UpdateWatch};
pub use view_state::{DocumentViewState, WorkspaceStateRepository, WorkspaceViewState};
pub use web_control::{HostDevice, WebAccessControl};
pub use workbench_sync::{WorkbenchSync, WorkbenchSyncResult, WorkbenchWatch};

#[cfg(any(target_arch = "wasm32", test))]
mod web_cache;
#[cfg(target_arch = "wasm32")]
pub mod web_host;
#[cfg(any(target_arch = "wasm32", test))]
#[path = "web_host/state.rs"]
mod web_replica;
#[cfg(any(target_arch = "wasm32", test))]
mod web_switch;
#[cfg(any(target_arch = "wasm32", test))]
#[path = "web_host/tree.rs"]
mod web_tree;

mod settings_session;

pub use settings_session::SettingsSession;

#[cfg(test)]
mod tests;

/// ネイティブダイアログを利用するユースケース側の契約。
pub trait WorkspaceDialog: Send + Sync {
    /// Remoteではnative pickerを使わず、この名前空間内の相対pathを入力する。
    fn path_scope(&self) -> Option<PathBuf> {
        None
    }
    fn choose_workspace_path(&self) -> Option<PathBuf>;
    fn choose_file_path(&self) -> Option<PathBuf> {
        None
    }
    fn choose_save_path(&self, suggested_name: &str) -> Option<PathBuf>;
}

/// Worktree の作業環境を解決する Client 側の port。
///
/// 実装は Git 拡張が持つ。本体は Git の型や状態を知らず、検証済みの
/// Worktree ID から作業ディレクトリを得るだけ。
pub trait WorktreeEnvironments: Send + Sync {
    fn open_worktree(
        &self,
        workspace: &sf_protocol::editor_core::WorkspaceId,
        worktree: &sf_protocol::editor_core::TaskId,
    ) -> Result<PathBuf, String>;
    fn discard_worktree(
        &self,
        workspace: &sf_protocol::editor_core::WorkspaceId,
        worktree: &sf_protocol::editor_core::TaskId,
    ) -> Result<(), String>;
}

pub use sf_protocol::workspace::WorkspaceRepository;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DocumentAction {
    Completed,
    Cancelled,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DocumentCloseDisposition {
    PreserveChanges,
    DiscardChanges,
}

pub use sf_protocol::workbench::{
    ConversationViewState, ExplicitResolution, MAX_EXPLICIT_RESENDS, PanelLayoutViewState,
    SharedDocumentView, SharedWorkspaceView, TabRef, ViewBindingState, ViewScopeState,
    WorkbenchSaveIntent, WorkbenchViewState, WorkspaceView, ZONE_LAYOUT_VERSION,
    ZoneLayoutViewState, ZonePanelViewState, ZoneViewState,
};

mod conversation;
pub use conversation::{
    ConversationRecord, ConversationRepository, ConversationState, ParkedSource, WorktreeSelection,
    new_conversation_id,
};
pub use sf_protocol::project::{Project, SourceRole};
