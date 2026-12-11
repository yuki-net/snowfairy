# feature_no_cross_use

## What it does

ビルトイン機能クレート `sf-editor`・`sf-terminal`・`sf-files` が、互いのクレート名を
`Cargo.toml` の依存にも `use` にも書いていないかを検査する。

## Why

機能クレートは 1 機能 = 1 Bounded Context として垂直に切る。相互参照を許すと
「エディタがターミナルの状態型を知る」ような依存が生まれ、片方の変更が他方の
ビルドを壊す。機能間の連携は必ず仲介（`sf-workspace` のイベント、`sf-protocol` の
共通型）を経由させ、依存の向きを 1 方向に保つ。

## Bad

```rust
// crates/sf-editor/src/state/mod.rs
use sf_terminal::state::TerminalSession;   // ターミナルの内部状態を直接使っている
```

```toml
# crates/sf-files/Cargo.toml
[dependencies]
sf-editor = { path = "../sf-editor" }
```

## How to fix

- 機能をまたぐ操作は `sf-workspace` が仲介するコマンド・イベントにする。
- 共有したいデータ型は `sf-protocol` へ置き、各機能は自分の型へ変換する。
- 「片方の機能が他方の状態を直接読む」設計なら、状態の所有者をどちらかに寄せる。
