//! UI検証用のメモリーWorkspace。OS・外部プロセスには接続しない。

use std::{
    collections::{BTreeMap, HashMap},
    ops::Range,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};

use sf_app_core::state::{
    ConversationRecord, ConversationRepository, ConversationState, WorkspaceDialog,
    WorkspaceStateRepository, WorkspaceViewState,
};
use sf_protocol::document::{
    Document, DocumentCache, DocumentConnection, DocumentError, FileData, FileFingerprint, Revision,
};
use sf_protocol::ids::{ConversationId, DocumentId, WorkspaceId};
use sf_protocol::settings::{SettingsDocument, SettingsError, SettingsRepository, SettingsScope};
use sf_protocol::terminal::{TerminalBackend, TerminalError, TerminalEvent, TerminalId};
use sf_protocol::workspace::{
    FileEntry, FileEntryKind, WorkspaceError, WorkspaceRepository, compare_tree_entries,
};

/// プロトタイプ Workspace のルート。表示名は Web の定義から取る。
pub(crate) fn workspace_root() -> PathBuf {
    Path::new("/").join(sf_protocol::app_identity::WEB.display_name)
}
const UNAVAILABLE: &str = "Webではこの機能に接続していません";
const POISONED: &str = "プロトタイプの状態へのアクセスに失敗しました";

/// poison された Mutex では panic せず、呼び出し側のエラー型へ変換する。
fn lock<T>(mutex: &Mutex<T>) -> Result<std::sync::MutexGuard<'_, T>, String> {
    mutex.lock().map_err(|_| POISONED.to_string())
}

#[derive(Clone)]
pub(crate) struct PrototypeBackend {
    files: Arc<Mutex<BTreeMap<PathBuf, Vec<u8>>>>,
    documents: Arc<Mutex<HashMap<DocumentId, Document>>>,
    snapshot: Arc<Mutex<Option<WorkspaceViewState>>>,
    settings: Arc<Mutex<SettingsDocument>>,
    conversations: Arc<Mutex<ConversationState>>,
    next_document: Arc<Mutex<u64>>,
}

impl PrototypeBackend {
    pub(crate) fn new() -> Self {
        let mut files = BTreeMap::new();
        for (name, content) in [
            (
                "README.md",
                format!(
                    "# {}\n\nDesktopと同じRust/GPUIの画面をブラウザーで動かしています。\n\n## 試せること\n\n- テキスト編集、選択、Undo/Redo\n- ファイルツリーから文書を開く、タブ切替\n- Ctrl+Shift+K: コマンドパレット\n- Ctrl+F: エディター内検索\n- Ctrl+J: 下部パネルの切替\n- タブの並べ替えとテーマ変更\n- パネルとウィンドウのリサイズ\n\n## 開発\n\n```bash\nnpm install\nnpm run dev\n```\n\n## 設定\n\n| 変数 | 説明 | デフォルト |\n| --- | --- | --- |\n| `PORT` | 開発サーバーのポート | `5174` |\n| `THEME` | 画面のテーマ | `dark` |\n\n## 範囲\n\nファイルと設定はメモリー上だけにあります。ページを再読み込みすると元に戻ります。\nこのデモは Host に接続しないため、Terminal・Git・外部runnerは利用できません。\n",
                    sf_protocol::app_identity::WEB.display_name,
                ),
            ),
            (
                "src/main.rs",
                concat!(
                    "// ブラウザーで動くDesktopエディター。\n",
                    "// このサンプルを編集してみてください。変更はメモリー上に残ります。\n",
                    "\n",
                    "use std::collections::BTreeMap;\n",
                    "\n",
                    "struct Platform {\n",
                    "    name: String,\n",
                    "    windows: u32,\n",
                    "}\n",
                    "\n",
                    "impl Platform {\n",
                    "    fn new(name: &str) -> Self {\n",
                    "        Self {\n",
                    "            name: name.to_string(),\n",
                    "            windows: 1,\n",
                    "        }\n",
                    "    }\n",
                    "\n",
                    "    fn describe(&self) -> String {\n",
                    "        match self.windows {\n",
                    "            0 => \"no windows\".to_string(),\n",
                    "            1 => format!(\"{} with 1 window\", self.name),\n",
                    "            n => format!(\"{} with {} windows\", self.name, n),\n",
                    "        }\n",
                    "    }\n",
                    "}\n",
                    "\n",
                    "fn main() {\n",
                    "    let platform = Platform::new(\"GPUI Web\");\n",
                    "    println!(\"Hello from {}!\", platform.name);\n",
                    "\n",
                    "    let mut counts: BTreeMap<&str, u32> = BTreeMap::new();\n",
                    "    for name in [\"workspace\", \"editor\", \"editor\"] {\n",
                    "        *counts.entry(name).or_insert(0) += 1;\n",
                    "    }\n",
                    "    println!(\"{}\", platform.describe());\n",
                    "    println!(\"{counts:?}\");\n",
                    "}\n",
                )
                .to_string(),
            ),
            (
                "notes.md",
                "# Notes\n\nタブとテーマ変更の確認用です。\n\n- [ ] キーボード入力を試す\n- [ ] パネルのリサイズを試す\n- [ ] テーマを変えてみる\n".to_string(),
            ),
        ] {
            files.insert(workspace_root().join(name), content.as_bytes().to_vec());
        }
        Self {
            files: Arc::new(Mutex::new(files)),
            documents: Arc::new(Mutex::new(HashMap::new())),
            snapshot: Arc::new(Mutex::new(None)),
            settings: Arc::new(Mutex::new(SettingsDocument::empty(SettingsScope::User))),
            conversations: Arc::new(Mutex::new(ConversationState::default())),
            next_document: Arc::new(Mutex::new(1)),
        }
    }

    fn cache(&self, id: &DocumentId, document: &Document) -> Result<DocumentCache, DocumentError> {
        let actual = {
            let files = lock(&self.files).map_err(DocumentError::io)?;
            document
                .path()
                .and_then(|path| files.get(path).map(|bytes| fingerprint(bytes)))
        };
        Ok(DocumentCache {
            reused: true,
            id: id.clone(),
            document: document.clone(),
            can_undo: document.can_undo(),
            can_redo: document.can_redo(),
            external_change: document.external_change(actual.as_ref()),
            owner: None,
            is_owner: false,
        })
    }

    fn mutate(
        &self,
        id: &DocumentId,
        revision: Revision,
        operation: impl FnOnce(&mut Document) -> Result<(), DocumentError>,
    ) -> Result<DocumentCache, DocumentError> {
        let mut documents = lock(&self.documents).map_err(DocumentError::io)?;
        let document = documents
            .get_mut(id)
            .ok_or_else(|| DocumentError::io("Documentが見つかりません"))?;
        if document.revision() != revision {
            return Err(DocumentError::conflict(
                "Documentのrevisionが競合しています",
            ));
        }
        operation(document)?;
        self.cache(id, document)
    }
}

fn fingerprint(bytes: &[u8]) -> FileFingerprint {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    bytes.hash(&mut hasher);
    FileFingerprint::new(bytes.len() as u64, None, hasher.finish())
}

impl WorkspaceRepository for PrototypeBackend {
    fn create_directory(&self, root: &Path, name: &str) -> Result<(), WorkspaceError> {
        if root != workspace_root().as_path() {
            return Err(WorkspaceError::new("サンプルWorkspaceを開いてください"));
        }
        let directory = root.join(name);
        lock(&self.files)
            .map_err(WorkspaceError::new)?
            .insert(directory, Vec::new());
        Ok(())
    }

    fn list_child_entries(
        &self,
        root: &Path,
        directory: Option<&Path>,
    ) -> Result<Vec<FileEntry>, WorkspaceError> {
        if root != workspace_root().as_path() {
            return Err(WorkspaceError::new("サンプルWorkspaceを開いてください"));
        }
        let prefix = directory.unwrap_or_else(|| Path::new(""));
        let depth = prefix.components().count();
        let files = lock(&self.files).map_err(WorkspaceError::new)?;
        let mut entries = BTreeMap::new();
        for path in files.keys() {
            let relative = path
                .strip_prefix(root)
                .map_err(|error| WorkspaceError::new(error.to_string()))?;
            // この階層の直下にあるファイル。
            if relative.parent().unwrap_or_else(|| Path::new("")) == prefix {
                entries.insert(
                    relative.to_owned(),
                    FileEntry {
                        path: path.clone(),
                        depth,
                        relative_path: relative.to_owned(),
                        kind: FileEntryKind::File,
                    },
                );
            }
            // この階層の直下にあるディレクトリ（孫以上のパスの中間目录）。
            let mut parent = relative.parent();
            while let Some(dir) = parent.filter(|path| !path.as_os_str().is_empty()) {
                if dir != prefix && dir.parent().unwrap_or_else(|| Path::new("")) == prefix {
                    entries.insert(
                        dir.to_owned(),
                        FileEntry {
                            path: root.join(dir),
                            depth,
                            relative_path: dir.to_owned(),
                            kind: FileEntryKind::Directory,
                        },
                    );
                }
                parent = dir.parent();
            }
        }
        let mut entries = entries.into_values().collect::<Vec<_>>();
        // デモのサンプルはモックと同じ並び（README.md・notes.md・src）を見せる。
        let rank = |entry: &FileEntry| match entry.relative_path.to_string_lossy().as_ref() {
            "README.md" => 0,
            "notes.md" => 1,
            "src" => 2,
            _ => 3,
        };
        entries.sort_by(|left, right| {
            rank(left).cmp(&rank(right)).then_with(|| {
                compare_tree_entries(
                    left.kind == FileEntryKind::Directory,
                    &left.relative_path.to_string_lossy(),
                    right.kind == FileEntryKind::Directory,
                    &right.relative_path.to_string_lossy(),
                )
            })
        });
        Ok(entries)
    }
}

impl WorkspaceDialog for PrototypeBackend {
    fn choose_workspace_path(&self) -> Option<PathBuf> {
        Some(workspace_root())
    }
    fn choose_file_path(&self) -> Option<PathBuf> {
        Some(workspace_root().join("README.md"))
    }
    fn choose_save_path(&self, suggested_name: &str) -> Option<PathBuf> {
        Some(workspace_root().join(suggested_name))
    }
}

impl WorkspaceStateRepository for PrototypeBackend {
    fn load(&self) -> Result<Option<WorkspaceViewState>, WorkspaceError> {
        Ok(lock(&self.snapshot).map_err(WorkspaceError::new)?.clone())
    }
    fn save(&self, snapshot: &WorkspaceViewState) -> Result<(), WorkspaceError> {
        *lock(&self.snapshot).map_err(WorkspaceError::new)? = Some(snapshot.clone());
        Ok(())
    }
}

impl SettingsRepository for PrototypeBackend {
    fn load(&self) -> Result<SettingsDocument, SettingsError> {
        Ok(lock(&self.settings).map_err(SettingsError::new)?.clone())
    }
    fn save(&self, settings: &SettingsDocument) -> Result<(), SettingsError> {
        *lock(&self.settings).map_err(SettingsError::new)? = settings.clone();
        Ok(())
    }
}

impl ConversationRepository for PrototypeBackend {
    fn load(&self) -> Result<ConversationState, WorkspaceError> {
        Ok(lock(&self.conversations)
            .map_err(WorkspaceError::new)?
            .clone())
    }
    fn save(
        &self,
        _: &ConversationState,
        projects: &[sf_app_core::state::Project],
        records: &[ConversationRecord],
        active: &ConversationId,
    ) -> Result<(), WorkspaceError> {
        *lock(&self.conversations).map_err(WorkspaceError::new)? =
            (projects.to_vec(), records.to_vec(), Some(active.clone()));
        Ok(())
    }
}

impl TerminalBackend for PrototypeBackend {
    fn start(&self, _: &Path, _: u16, _: u16) -> Result<TerminalId, TerminalError> {
        Err(TerminalError::new(UNAVAILABLE))
    }
    fn input(
        &self,
        _: &TerminalId,
        _: &sf_protocol::terminal::TerminalInput,
    ) -> Result<(), TerminalError> {
        Err(TerminalError::new(UNAVAILABLE))
    }
    fn resize(&self, _: &TerminalId, _: u16, _: u16) -> Result<(), TerminalError> {
        Err(TerminalError::new(UNAVAILABLE))
    }
    fn drain(&self, _: &TerminalId) -> Result<Vec<TerminalEvent>, TerminalError> {
        Err(TerminalError::new(UNAVAILABLE))
    }
    fn terminate(&self, _: &TerminalId) -> Result<(), TerminalError> {
        Err(TerminalError::new(UNAVAILABLE))
    }
}

mod document;
#[cfg(test)]
mod tests;
