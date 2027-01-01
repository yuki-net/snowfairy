mod view;

pub(crate) use sf_app_shell::file_display::display_info;

use gpui::{Context, Render, Window, div, prelude::*, px};
use sf_app_shell::runtime::client_adapter::FileRow;
use sf_app_shell::{commands::UiCommand, runtime::client_adapter::ClientSnapshot};
use sf_ui_kit::theme;

enum FilesSelection {
    Root,
    File(std::path::PathBuf),
}

pub struct FilesFeature {
    workspace_name: String,
    /// 表示行だけを受け取る。展開状態の所有は core（EditorSession）が持ち、
    /// View は状態を持たない。
    files: Vec<FileRow>,
    active_path: Option<std::path::PathBuf>,
    selection: Option<FilesSelection>,
    languages: sf_protocol::language::LanguageRegistry,
    _focus_scope: Option<gpui::Subscription>,
}
impl Default for FilesFeature {
    fn default() -> Self {
        Self::new()
    }
}

impl gpui::EventEmitter<UiCommand> for FilesFeature {}
impl FilesFeature {
    pub fn new() -> Self {
        Self {
            workspace_name: String::new(),
            files: Vec::new(),
            active_path: None,
            selection: None,
            languages: sf_protocol::language::LanguageRegistry::bundled(),
            _focus_scope: None,
        }
    }
    pub(crate) fn new_in(cx: &mut Context<Self>) -> Self {
        let mut feature = Self::new();
        feature._focus_scope =
            Some(cx.observe_global::<sf_ui_kit::focus_scope::FocusScope>(|_, cx| cx.notify()));
        feature
    }
    pub fn update(&mut self, snapshot: &ClientSnapshot, cx: &mut Context<Self>) {
        self.workspace_name = snapshot.workspace_name.clone();
        self.files = snapshot.files.clone();
        let active_path = snapshot
            .tabs
            .iter()
            .find(|tab| tab.active)
            .and_then(|tab| tab.path.clone());
        if self.active_path != active_path {
            self.selection = None;
        }
        self.active_path = active_path;
        cx.notify();
    }
}
impl Render for FilesFeature {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.render_files_content(cx)
    }
}
