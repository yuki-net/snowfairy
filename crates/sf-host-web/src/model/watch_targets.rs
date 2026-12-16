/// Wasm UI の依存が収まるディレクトリ。ここにある `.rs` を監視する。
pub(crate) const WATCHED_DIRECTORIES: [&str; 10] = [
    "crates/sf-app-workbench/src/view",
    "crates/sf-app-core/src/client_state",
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
