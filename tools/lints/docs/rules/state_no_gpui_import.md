# state_no_gpui_import

## What it does

`crates/sf-*` 配下の `state` ディレクトリにあるファイルが、`gpui`（または
`gpui_component`）の path を使っていないかを検査する。

## Why

状態層は「何が起きたか」を保持・遷移させる層で、描画フレームワークに依存する必要が
ない。`gpui` を型・関数の引数に持ち込むと、その状態は実ウィンドウを起こさないと
テストできなくなり、`cargo test -p sf-<feature>` の単体テストが書けなくなる。
GPUI の型は view 側で受け取り、state は純粋な Rust にする。

## Bad

```rust
// crates/sf-editor/src/state/selection.rs
use gpui::{App, Context};

pub fn sync(&mut self, cx: &mut Context<Self>) { /* ... */ }
```

## How to fix

- state の操作は値を受け取って値を返す関数にする（`fn apply(&mut self, event: Event)`）。
- `cx` が必要な処理は view 側に残し、結果だけを state に渡す。
- `gpui` の型（`Entity`, `Window`, `Context`）を state の構造体に持たせない。
