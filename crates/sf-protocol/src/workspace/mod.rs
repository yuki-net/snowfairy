use std::{
    cmp::Ordering,
    error::Error,
    fmt,
    path::{Path, PathBuf},
    sync::{Arc, atomic::AtomicBool, mpsc},
};

use crate::ids::{ProjectId, WorkspaceId};

mod path;
pub use path::{InvalidWorkspacePath, WorkspaceRelativePath};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WorkspaceLocation {
    Local,
    Worktree { branch: String },
    Remote { authority: String },
    Container { name: String },
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WorkspaceCapabilities {
    pub files: bool,
    pub git: bool,
    pub terminal: bool,
    pub tasks: bool,
}

impl WorkspaceCapabilities {
    pub const fn local_files() -> Self {
        Self {
            files: true,
            git: false,
            terminal: false,
            tasks: false,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WorkspaceLifecycle {
    Open,
    Disconnected,
    Closed,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Workspace {
    pub id: WorkspaceId,
    pub project_id: ProjectId,
    pub root: PathBuf,
    pub location: WorkspaceLocation,
    pub capabilities: WorkspaceCapabilities,
    pub lifecycle: WorkspaceLifecycle,
}

/// Host が保持する Workspace の identity。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WorkspaceIdentity {
    pub id: WorkspaceId,
    pub name: String,
    /// Workspace root のディレクトリ名。name が空の場合の表示に使う。
    pub root_name: String,
}

impl WorkspaceIdentity {
    /// 表示に使う名前。Workspace 名が空なら root のディレクトリ名を使う。
    pub fn display_name(&self) -> &str {
        let name = self.name.trim();
        if name.is_empty() {
            self.root_name.trim()
        } else {
            name
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileEntryKind {
    Directory,
    File,
}

/// ファイルツリーの 1 階層の並び順。Desktop・Host・Web が同じ順序を出すため、比較はここに集約する。
/// ディレクトリを先頭にし、同種の中では名前を大文字小文字を無視して並べる。
pub fn compare_tree_entries(
    left_directory: bool,
    left_name: &str,
    right_directory: bool,
    right_name: &str,
) -> Ordering {
    right_directory
        .cmp(&left_directory)
        .then_with(|| compare_file_names(left_name, right_name))
}

/// 大文字小文字を無視して名前を比較し、差がなければ元の名前順で決めて順序を一意にする。
pub fn compare_file_names(left: &str, right: &str) -> Ordering {
    left.to_lowercase()
        .cmp(&right.to_lowercase())
        .then_with(|| left.cmp(right))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileEntry {
    pub path: PathBuf,
    pub relative_path: PathBuf,
    pub kind: FileEntryKind,
    pub depth: usize,
}

/// `directory` の直下を `children` で置き換え、pre-order を保ったままマージする。
/// 置き換えるのは `directory` に一致する要素より深い後続（既存の子孫）だけで、
/// 前後の兄弟は動かさない。`directory` が無ければ何もしない。
pub fn merge_tree_children(
    entries: &mut Vec<FileEntry>,
    directory: &Path,
    children: Vec<FileEntry>,
) {
    let Some(pos) = entries
        .iter()
        .position(|entry| entry.relative_path == directory)
    else {
        return;
    };
    let depth = entries[pos].depth;
    let end = entries[pos + 1..]
        .iter()
        .position(|entry| entry.depth <= depth)
        .map(|offset| pos + 1 + offset)
        .unwrap_or(entries.len());
    entries.splice(pos + 1..end, children);
}

/// root 直下を `children` で置き換える。Host が返した順序に従い、既存の同名ノードは
/// 子孫を引き継いで置き換え、無くなったノードは子孫ごと捨て、新しいノードは挿入する。
/// ノードの種別（ファイル／ディレクトリ）が変わった場合は子孫を引き継がない。
pub fn merge_root_children(entries: &mut Vec<FileEntry>, children: Vec<FileEntry>) {
    // 既存の depth-0 ノードを「ノード＋子孫」の区間に分け、相対パスで引けるようにする。
    let mut segments: Vec<(PathBuf, Vec<FileEntry>)> = Vec::new();
    for entry in entries.drain(..) {
        if entry.depth == 0 || segments.is_empty() {
            segments.push((entry.relative_path.clone(), vec![entry]));
        } else if let Some((_, segment)) = segments.last_mut() {
            segment.push(entry);
        }
    }
    let mut rebuilt = Vec::with_capacity(entries.capacity());
    for child in children {
        let path = child.relative_path.clone();
        match segments.iter_mut().find(|(segment, _)| *segment == path) {
            Some((_, segment)) => {
                // 種別が変わっていなければ子孫を引き継ぎ、ノードだけ最新へ置き換える。
                let keep_descendants = segment[0].kind == child.kind;
                segment[0] = child;
                if keep_descendants {
                    rebuilt.append(segment);
                } else {
                    rebuilt.push(segment.remove(0));
                }
            }
            None => rebuilt.push(child),
        }
    }
    *entries = rebuilt;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SearchHit {
    pub path: PathBuf,
    pub line: usize,
    pub utf8_column: usize,
    pub preview: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
/// 検索失敗の分類。UI と送信元の接続状態を区別する。
pub enum SearchErrorKind {
    /// 検索処理そのものが失敗した。
    Failed,
    /// 接続先が検索を提供していない。
    Unsupported,
    /// Host に接続していない、または接続が切れた。
    Disconnected,
    /// ブラウザーがオフライン。
    Offline,
    /// Workspace の読み取り権限が無い。
    PermissionDenied,
    /// Client 側で検索をキャンセルした。
    Cancelled,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SearchError {
    kind: SearchErrorKind,
    message: String,
}

impl SearchError {
    pub fn new(message: impl Into<String>) -> Self {
        Self::with_kind(SearchErrorKind::Failed, message)
    }

    pub fn with_kind(kind: SearchErrorKind, message: impl Into<String>) -> Self {
        Self {
            kind,
            message: message.into(),
        }
    }

    pub fn disconnected(message: impl Into<String>) -> Self {
        Self::with_kind(SearchErrorKind::Disconnected, message)
    }

    pub fn offline(message: impl Into<String>) -> Self {
        Self::with_kind(SearchErrorKind::Offline, message)
    }

    pub fn permission_denied(message: impl Into<String>) -> Self {
        Self::with_kind(SearchErrorKind::PermissionDenied, message)
    }

    pub fn cancelled(message: impl Into<String>) -> Self {
        Self::with_kind(SearchErrorKind::Cancelled, message)
    }

    pub fn unsupported(message: impl Into<String>) -> Self {
        Self::with_kind(SearchErrorKind::Unsupported, message)
    }

    pub fn kind(&self) -> SearchErrorKind {
        self.kind
    }
}

impl fmt::Display for SearchError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.message)
    }
}

impl Error for SearchError {}

pub trait WorkspaceSearchBackend: Send + Sync {
    fn search(
        &self,
        root: &Path,
        query: &str,
        cancelled: &AtomicBool,
    ) -> Result<Vec<SearchHit>, SearchError>;

    /// 同期で Host を待てない実装が、検索を開始して結果の receiver を返す。
    ///
    /// `Some` を返した実装では `search` は UI の実行経路に使われない。`None` を
    /// 返した場合は呼び出し側が `search` を worker thread で実行する。
    fn start_search(
        self: Arc<Self>,
        _root: PathBuf,
        _query: String,
        _cancelled: Arc<AtomicBool>,
    ) -> Option<mpsc::Receiver<Result<Vec<SearchHit>, SearchError>>> {
        None
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WorkspaceError {
    message: String,
}

impl WorkspaceError {
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
        }
    }
}

impl fmt::Display for WorkspaceError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.message)
    }
}

impl Error for WorkspaceError {}

pub trait WorkspaceRepository: Send + Sync {
    fn create_directory(&self, root: &Path, name: &str) -> Result<(), WorkspaceError>;

    /// 1 階層の子だけを返す。`directory` は root からの相対パスで、None なら root 直下を返す。
    /// 返す順序は compare_tree_entries が正本。depth は directory の成分数（None なら 0）。
    /// 接続時は root のみ、以降は展開したディレクトリだけを取得するために使う。
    fn list_child_entries(
        &self,
        root: &Path,
        directory: Option<&Path>,
    ) -> Result<Vec<FileEntry>, WorkspaceError>;

    /// 保持するツリーが `current` から変わっている場合だけ、最新のツリーを返す。
    /// ツリーが変わらない接続先は `None` を返し、再取得の I/O を発生させない。
    fn changed_tree(
        &self,
        _root: &Path,
        _current: &[FileEntry],
    ) -> Result<Option<Vec<FileEntry>>, WorkspaceError> {
        Ok(None)
    }

    /// Host が保持する Workspace の identity を返す。
    ///
    /// 実装がない接続先では `None`。呼び出し側は root のディレクトリ名へ退避する。
    /// `Err` は取得失敗であり、root から名前を推測して表示してはならない。
    fn identity(&self, root: &Path) -> Result<Option<WorkspaceIdentity>, WorkspaceError> {
        let _ = root;
        Ok(None)
    }
}

#[cfg(test)]
mod tests;
