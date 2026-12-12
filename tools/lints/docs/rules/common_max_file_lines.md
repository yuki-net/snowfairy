# common_max_file_lines

## What it does

1 つの Rust ファイルが **350 行** を超えていないかを検査する。`crates/` 配下を含む
全ソースが対象で、生成物（`target/`）・`vendor/`・別 workspace（`tools/`）は除く。

## Why

1 ファイルが肥大化すると、変更のたびにコンフリクトとレビュー負担が増え、AI が
全体を読み切れなくなる。「どのファイルに何があるか」を型・機能単位で保ち、
変更範囲を予測できる状態にするための上限。

## Bad

```rust
// crates/sf-editor/src/view/editor.rs — 900 行
impl EditorView {
    fn render(&mut self) { /* ... */ }
    fn handle_key(&mut self) { /* ... */ }
    fn render_gutter(&mut self) { /* ... */ }
    // …以下 900 行続く
}
```

## How to fix

- `#[cfg(test)] mod tests` を出すときは、先に `foo.rs` を `foo/mod.rs` へ移してから
  `foo/tests.rs` を置き、`mod.rs` に `#[cfg(test)] mod tests;` を書く
  （`foo.rs` と `foo/` を並べると `common_no_orphan_file_dir` に違反する）。
- 型ごとの `impl` を `impl_<型名>.rs` へ分ける。
- view の部品（gutter・statusbar・overlay）を子モジュールへ割る。
- 上限を上げる・除外を足すのではなく、ファイルを分ける。
