/// Wasm UI の依存が収まるディレクトリ。ここにある `.rs` を監視する。
pub(crate) const WATCHED_DIRECTORIES: [&str; 10] = [
    "crates/sf-app-workbench/src/view",
    "crates/sf-app-core/src",
    "crates/sf-app-shell/src/view/runtime",
    "crates/sf-editor/src",
    "crates/sf-files/src",
    "crates/sf-terminal/src",
    "crates/sf-ui-kit/src",
    "crates/sf-protocol/src",
    "web/src",
    "crates/sf-app-web-wasm/src",
];
/// ページ本体。`.ts` や CSS の変更も再ビルドの対象にする。
pub(crate) const WATCHED_FILES: [&str; 1] = ["web/index.html"];

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::{WATCHED_DIRECTORIES, WATCHED_FILES};

    /// 監視先は存在しなければ黙って飛ばされるため、移設で古くなった path をここで検出する。
    #[test]
    fn watched_paths_exist() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        for directory in WATCHED_DIRECTORIES {
            assert!(root.join(directory).is_dir(), "{directory} がない");
        }
        for file in WATCHED_FILES {
            assert!(root.join(file).is_file(), "{file} がない");
        }
    }
}
