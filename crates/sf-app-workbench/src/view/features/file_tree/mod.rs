mod view;

pub(crate) use sf_app_shell::file_display::display_info;

use gpui::{Context, Render, Window, div, prelude::*, px};
use sf_app_shell::{commands::UiCommand, runtime::client_adapter::ClientSnapshot};
use sf_protocol::workspace::{FileEntry, FileEntryKind};
use sf_ui_kit::theme;
use std::{collections::HashSet, path::PathBuf};

pub struct FilesFeature {
    workspace_name: String,
    entries: Vec<FileEntry>,
    active_path: Option<PathBuf>,
    root: Option<PathBuf>,
    expanded_directories: HashSet<PathBuf>,
    languages: sf_protocol::language::LanguageRegistry,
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
            entries: Vec::new(),
            active_path: None,
            root: None,
            expanded_directories: HashSet::new(),
            languages: sf_protocol::language::LanguageRegistry::bundled(),
        }
    }
    pub fn update(&mut self, snapshot: &ClientSnapshot, cx: &mut Context<Self>) {
        if self.root != snapshot.root {
            self.expanded_directories.clear();
        }
        self.root = snapshot.root.clone();
        self.workspace_name = snapshot.workspace_name.clone();
        self.entries = snapshot.files.clone();
        self.active_path = snapshot
            .tabs
            .iter()
            .find(|tab| tab.active)
            .and_then(|tab| tab.path.clone());
        cx.notify();
    }
}
impl Render for FilesFeature {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.render_files_content(cx)
    }
}
