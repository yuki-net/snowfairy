use sf_protocol::extension_ui::ViewId;
use sf_protocol::ids::DocumentId;
use std::path::PathBuf;

use crate::model::workbench::{ViewInstanceKey, ViewScope};

#[derive(Clone, Debug, PartialEq, gpui::Action)]
#[action(namespace = snowfairy, no_json)]
pub struct InvokeCommand(pub String);

#[derive(Clone)]
pub enum UiCommand {
    NewDocument,
    OpenFile,
    OpenWorkspace,
    OpenRecent(PathBuf),
    OpenPath(PathBuf),
    /// ディレクトリ行のクリック。展開／折りたたみの判断と子の取得は Editor 側が行う。
    ToggleDirectory(PathBuf),
    Save,
    SaveAs,
    CloseWorkspace,
    NewFolder,
    CloneRepository,
    NewWindow,
    ConnectHost,
    SwitchWorkspace(String),
    CloseWindow,
    MoveTab(crate::DraggedPanelTab, crate::PanelId),
    ReleaseTab(crate::DraggedPanelTab, crate::ScreenPoint),
    Undo,
    Redo,
    Find,
    FindNext,
    Quit,
    Cut,
    Copy,
    Paste,
    ActivateDocument(DocumentId),
    /// 外部 Resource を参照するタブを操作対象にする。Resource の意味は View が決める。
    ActivateViewResource {
        view: ViewId,
        resource: String,
    },
    CloseDocument(DocumentId),
    CloseTabs(Vec<crate::PanelTab>),
    SelectConversation(sf_protocol::ids::ConversationId),
    SetViewBinding {
        view: ViewInstanceKey,
        scope: ViewScope,
    },
    AcceptRemoteWorkbench,
    RetryLocalWorkbench,
    QuickSearch,
}
