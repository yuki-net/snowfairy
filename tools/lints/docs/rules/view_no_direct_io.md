# view_no_direct_io

## What it does

`crates/sf-*` 配下の `view` ディレクトリ、および `crates/sf-ui-kit` 全体が、
ファイル・プロセス・ネットワーク（`std::fs`, `std::io`, `std::net`,
`std::process`, `tokio::*` の対応するもの）を直接触っていないかを検査する。

## Why

描画処理は UI スレッドで走る。ここで同期的な I/O を呼ぶとフレームが止まり、
入力も描画も固まる。また、view が I/O を持つと「表示するだけの層」ではなくなり、
同じデータを 2 箇所（state と view）で読むことになる。I/O は state・サービス層に
閉じ込め、view は渡された値だけを描く。

## Bad

```rust
// crates/sf-files/src/view/list.rs
use std::fs;

pub fn entries(path: &str) -> Vec<String> {
    fs::read_dir(path).unwrap().flatten().map(|e| e.path().display().to_string()).collect()
}
```

## How to fix

- 一覧・読み込みは state 側の非同期処理（`tokio` / サービス層）に移し、結果を
  view の props・イベントで受け取る。
- view に必要な変換は、既にメモリ上にある値だけを使う。
- `sf-ui-kit` はドメイン状態も I/O も持たない表示部品だけにする。
