use super::*;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use sf_app_core::state::runtime::snapshot::FileRow;
use sf_protocol::document::{DocumentCache, DocumentConnection, DocumentError};
use sf_protocol::workspace::{
    FileEntryKind, WorkspaceError, merge_root_children, merge_tree_children,
};

impl EditorSession {
    pub fn choose_workspace(&mut self) -> Result<DocumentAction, WorkspaceError> {
        let Some(root) = self.file_dialog.choose_workspace_path() else {
            return Ok(DocumentAction::Cancelled);
        };
        self.open_workspace(root)?;
        Ok(DocumentAction::Completed)
    }

    pub fn choose_file(&mut self) -> Result<DocumentAction, DocumentError> {
        let Some(path) = self.file_dialog.choose_file_path() else {
            return Ok(DocumentAction::Cancelled);
        };
        self.open_path(path)?;
        Ok(DocumentAction::Completed)
    }

    pub fn open_workspace(&mut self, root: PathBuf) -> Result<(), WorkspaceError> {
        let workspace_id = self
            .document_connection
            .workspace(&root)
            .map_err(|error| WorkspaceError::new(error.to_string()))?;
        // 初期取得は root の 1 階層だけ。子は展開時に取得する。
        let tree = self.repository.list_child_entries(&root, None)?;
        let identity = self.repository.identity(&root);
        self.detach_documents();
        if self.workspace_root.as_deref() != Some(root.as_path()) {
            // 別の Workspace へ移るときは前の名前を引き継がない。
            self.workspace_name.clear();
        }
        if let Some(name) = workspace_display_name(identity, &root) {
            self.workspace_name = name;
        }
        self.workspace_root = Some(root);
        self.workspace_restore_root = None;
        self.workspace_id = Some(workspace_id);
        self.file_tree = tree;
        self.expanded_directories.clear();
        self.documents.clear();
        self.active = None;
        self.persist()?;
        Ok(())
    }

    pub fn close_workspace(&mut self) -> Result<(), WorkspaceError> {
        self.detach_documents();
        self.workspace_root = None;
        self.workspace_restore_root = None;
        self.workspace_id = None;
        self.workspace_name = "No Workspace".to_owned();
        self.file_tree.clear();
        self.expanded_directories.clear();
        self.documents.clear();
        self.active = None;
        self.persist()?;
        Ok(())
    }

    pub fn repository(&self) -> Arc<dyn WorkspaceRepository> {
        self.repository.clone()
    }

    /// 残すattachmentを再確立する。一部の取得失敗でも他のcache更新は保持する。
    pub fn refresh_documents(&mut self) -> Result<(), DocumentError> {
        let mut failure = None;
        for open in &mut self.documents {
            match self.document_connection.attach(&open.id) {
                Ok(cache) => open.update(cache),
                Err(error) => {
                    failure.get_or_insert(error);
                }
            }
        }
        failure.map_or(Ok(()), Err)
    }

    /// I/Oを行わず、Clientが最後に確認したattachmentと文書cacheを返す。
    pub fn document_caches(&self) -> Vec<DocumentCache> {
        self.documents
            .iter()
            .map(|open| DocumentCache {
                id: open.id.clone(),
                document: open.document.clone(),
                can_undo: open.can_undo,
                can_redo: open.can_redo,
                external_change: open.external_change,
                reused: true,
                owner: open.owner.clone(),
                is_owner: open.is_owner,
            })
            .collect()
    }

    /// 復旧情報の保存完了を終了barrierとして確認する。
    pub fn persist_documents(&self) -> Result<(), WorkspaceError> {
        self.persist()
    }

    pub fn document_connection(&self) -> Arc<dyn DocumentConnection> {
        self.document_connection.clone()
    }

    pub fn file_dialog(&self) -> Arc<dyn WorkspaceDialog> {
        self.file_dialog.clone()
    }

    pub fn state_repository(&self) -> Arc<dyn WorkspaceStateRepository> {
        self.state_repository.clone()
    }

    pub fn new_folder(&mut self) -> Result<(), WorkspaceError> {
        let root = self
            .workspace_root()
            .ok_or_else(|| WorkspaceError::new("Workspace を開いてください"))?;
        let timestamp = unix_time_ms();
        self.repository
            .create_directory(root, &format!("new-folder-{timestamp}"))?;
        self.refresh_loaded_directories()
    }

    /// root と、読み込み済みまたは展開中の directory だけを取り直す。
    /// 取得に失敗した directory は旧い子孫を残す。削除された子は、親の
    /// 取り直しで file_tree から刈られる。
    pub fn refresh_loaded_directories(&mut self) -> Result<(), WorkspaceError> {
        let Some(root) = self.workspace_root.as_deref() else {
            return Ok(());
        };
        // 読み込み済み・展開中の directory を pre-order（浅い順）に集める。
        let mut loaded = Vec::new();
        for (index, entry) in self.file_tree.iter().enumerate() {
            if entry.kind != FileEntryKind::Directory {
                continue;
            }
            let has_children = self
                .file_tree
                .get(index + 1..)
                .is_some_and(|rest| rest.first().is_some_and(|next| next.depth > entry.depth));
            if has_children || self.expanded_directories.contains(&entry.relative_path) {
                loaded.push(entry.relative_path.clone());
            }
        }
        let root_children = self.repository.list_child_entries(root, None)?;
        merge_root_children(&mut self.file_tree, root_children);
        for directory in loaded {
            // root の置き換えで消えた directory はマージが何もしない。
            if let Ok(children) = self.repository.list_child_entries(root, Some(&directory)) {
                merge_tree_children(&mut self.file_tree, &directory, children);
            }
        }
        Ok(())
    }

    /// ディレクトリの展開／折りたたみを切り替える。展開時は、子が未取得なら
    /// 取得して file_tree へマージする。`dir` は Workspace root からの相対パス。
    pub fn toggle_directory(&mut self, dir: &Path) -> Result<(), WorkspaceError> {
        if self.expanded_directories.remove(dir) {
            return Ok(());
        }
        let Some(root) = self.workspace_root.as_deref() else {
            return Ok(());
        };
        self.expanded_directories.insert(dir.to_owned());
        let loaded = self.file_tree.iter().any(|entry| {
            entry
                .relative_path
                .parent()
                .unwrap_or_else(|| Path::new(""))
                == dir
        });
        if loaded {
            return Ok(());
        }
        let children = self.repository.list_child_entries(root, Some(dir))?;
        merge_tree_children(&mut self.file_tree, dir, children);
        Ok(())
    }

    /// snapshot へ渡す表示行。展開状態はこのセッションが所有し、View は
    /// 受け取った行を描画するだけにする。
    pub fn visible_file_rows(&self) -> Vec<FileRow> {
        self.file_tree
            .iter()
            .filter(|entry| self.entry_visible(entry))
            .map(|entry| FileRow {
                entry: entry.clone(),
                expanded: self.expanded_directories.contains(&entry.relative_path),
            })
            .collect()
    }

    fn entry_visible(&self, entry: &FileEntry) -> bool {
        if entry.depth == 0 {
            return true;
        }
        let mut relative = entry.relative_path.clone();
        for _ in 0..entry.depth {
            let Some(parent) = relative.parent() else {
                return false;
            };
            if !self.expanded_directories.contains(parent) {
                return false;
            }
            relative = parent.to_owned();
        }
        true
    }

    /// 接続先が保持するツリーが変わっていれば file_tree へ取り込む。
    /// 変わらない接続先（Desktop など）では何もしない。
    pub fn sync_file_tree(&mut self) -> Result<(), WorkspaceError> {
        let Some(root) = self.workspace_root.as_deref() else {
            return Ok(());
        };
        if let Some(tree) = self.repository.changed_tree(root, &self.file_tree)? {
            self.file_tree = tree;
        }
        Ok(())
    }
}
