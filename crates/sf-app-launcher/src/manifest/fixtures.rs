use std::path::PathBuf;

/// 配布物の fixture。`tools.release` が実際に生成・署名したものを使う。
pub(crate) fn directory(name: &str) -> PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join(name)
}

pub(crate) fn keys() -> super::TrustedKeys {
    let raw = std::fs::read(directory("keys.json")).expect("fixture keys");
    super::TrustedKeys::parse(&raw).expect("fixture keys parse")
}

/// `directory` の内容を `destination` へ複写する。各 test が fixture を書き換えないため。
pub(crate) fn copy(name: &str, destination: &std::path::Path) {
    for entry in std::fs::read_dir(directory(name)).expect("fixture directory") {
        let entry = entry.expect("entry");
        std::fs::copy(entry.path(), destination.join(entry.file_name())).expect("copy");
    }
}
