# common_no_deep_super

## What it does

`super::super::…` のように、`super` を 2 段以上たどる import・path を検査する。
`use` 文と式・型の中の path の両方を見る。

## Why

`super` の段数はファイルの現在位置に依存する。深い `super` は「このモジュールは
親の構造を前提にしている」ことを意味し、ディレクトリを動かすと一括で壊れる。
また、読む側は 3 段上まで遡らないと参照先が分からない。

## Bad

```rust
// crates/sf-workspace/src/view/panel/dock.rs
use super::super::super::state::LayoutState;
use super::super::events::PanelEvent;
```

## How to fix

- `crate::state::LayoutState` のように crate ルートからの絶対 path にする。
- 公開する必要がある型は、境界のモジュール（`crate::panel` など）から re-export し、
  子は 1 段の `super` か絶対 path だけを使う。
- 深浅の理由が「親に依存している」なら、型の所有場所を見直す。
