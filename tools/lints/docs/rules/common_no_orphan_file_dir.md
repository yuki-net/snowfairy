# common_no_orphan_file_dir

## What it does

同じディレクトリに `foo.rs` と `foo/` が並んでいる構造を検査する。Rust は
`foo.rs` と `foo/mod.rs` のどちらでもモジュールを宣言できるが、両方を同時に置くと
「どちらが本体か」が path から読めなくなる。

## Why

同名ファイル＋ディレクトリの二重構造は、モジュールの実体があちこちに散る原因になる。
`foo.rs`（宣言と小さい定義）と `foo/`（子モジュール）という 2 つの流儀が混ざると、
AI も人間も「次にどこへ足すか」を誤る。1 モジュール 1 表現に固定する。

## Bad

```text
crates/sf-workspace/src/
  state.rs        # モジュール宣言と一部の型
  state/          # 残りの型
    panel.rs
    dock.rs
```

## How to fix

- `foo.rs` を `foo/mod.rs` へ移し、子モジュールをその下に置く。
- または `foo/` 側を `foo_panel/` のような別名へ分け、`foo.rs` を唯一の入口にする。
- どちらに寄せても良いが、同じ階層に両方を残さない。
