use std::{
    io,
    path::{Path, PathBuf},
};

/// path の実体を調べるファイルシステム照会。Workspace 外への脱出検査が使う。
pub trait PathProbe: Send + Sync {
    /// symlink を辿った実体の path。
    fn canonicalize(&self, path: &Path) -> io::Result<PathBuf>;

    /// symlink を辿らずに存在を調べる。無ければ `Ok(false)`。
    fn exists_no_follow(&self, path: &Path) -> io::Result<bool>;

    fn is_directory(&self, path: &Path) -> bool;
}
