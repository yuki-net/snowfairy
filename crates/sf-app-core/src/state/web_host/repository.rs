//! Workspace・設定のうち Web が提供しない操作の実装。

use std::path::{Path, PathBuf};

use sf_protocol::settings::{SettingsDocument, SettingsError, SettingsRepository, SettingsScope};
use sf_protocol::wire::WorkspaceRelativePath;
use sf_protocol::workspace::{FileEntry, WorkspaceError, WorkspaceIdentity, WorkspaceRepository};

use super::ROOT;
use super::backend::WebBackend;
use crate::state::web_switch::Command;
use crate::state::{WorkspaceDialog, WorkspaceStateRepository, WorkspaceViewState};

impl WorkspaceRepository for WebBackend {
    fn identity(&self, _: &Path) -> Result<Option<WorkspaceIdentity>, WorkspaceError> {
        self.with(|state| Some(state.workspace_identity.clone()))
            .map_err(WorkspaceError::new)
    }

    fn create_directory(&self, _: &Path, _: &str) -> Result<(), WorkspaceError> {
        Err(WorkspaceError::new("Webからはフォルダーを作成できません"))
    }

    fn list_tree(&self, _: &Path) -> Result<Vec<FileEntry>, WorkspaceError> {
        self.with(|state| state.replica.borrow().entries.clone())
            .map_err(WorkspaceError::new)
    }

    fn list_child_entries(
        &self,
        _: &Path,
        directory: Option<&Path>,
    ) -> Result<Vec<FileEntry>, WorkspaceError> {
        let prefix = directory.unwrap_or_else(|| Path::new(""));
        self.with(|state| {
            let mut replica = state.replica.borrow_mut();
            let children = replica
                .entries
                .iter()
                .filter(|entry| {
                    entry
                        .relative_path
                        .parent()
                        .unwrap_or_else(|| Path::new(""))
                        == prefix
                })
                .cloned()
                .collect::<Vec<_>>();
            // root は接続時に取得済み。子孫は空で未要求のときだけ Host へ要求する。
            if children.is_empty()
                && let Some(directory) = directory
                && !replica.loaded_directories.contains(prefix)
                && let Ok(relative) = WorkspaceRelativePath::from_path(directory)
            {
                replica.loaded_directories.insert(prefix.to_owned());
                let _ = state.commands.unbounded_send(Command::LoadChildren {
                    directory: relative,
                });
            }
            children
        })
        .map_err(WorkspaceError::new)
    }

    fn changed_tree(
        &self,
        _: &Path,
        current: &[FileEntry],
    ) -> Result<Option<Vec<FileEntry>>, WorkspaceError> {
        self.with(|state| {
            let entries = &state.replica.borrow().entries;
            (entries.as_slice() != current).then(|| entries.clone())
        })
        .map_err(WorkspaceError::new)
    }
}

impl WorkspaceDialog for WebBackend {
    fn choose_workspace_path(&self) -> Option<PathBuf> {
        Some(ROOT.into())
    }
    fn choose_file_path(&self) -> Option<PathBuf> {
        None
    }
    fn choose_save_path(&self, suggested_name: &str) -> Option<PathBuf> {
        Some(Path::new(ROOT).join(suggested_name))
    }
}

impl WorkspaceStateRepository for WebBackend {
    fn load(&self) -> Result<Option<WorkspaceViewState>, WorkspaceError> {
        Ok(None)
    }
    fn save(&self, _: &WorkspaceViewState) -> Result<(), WorkspaceError> {
        Ok(())
    }
}

impl SettingsRepository for WebBackend {
    fn load(&self) -> Result<SettingsDocument, SettingsError> {
        // Web はこのブラウザーセッションだけの設定を持つ。保存先はまだ無い。
        Ok(SettingsDocument::empty(SettingsScope::User))
    }
    fn save(&self, _: &SettingsDocument) -> Result<(), SettingsError> {
        Ok(())
    }
}
