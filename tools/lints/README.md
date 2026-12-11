# lints — アーキテクチャ規則と HIR 検査

アーキテクチャの境界は「ルール実装」と「理由カタログ」を 1 対 1 で持つ。
違反の出力には理由ドキュメントの path が付き、出力だけで直し方まで分かる。

```
tools/lints/
  Cargo.toml                    # arch-checker の独立 workspace（stable）
  arch-checker/
    src/rules/<rule_id>.rs      # 1 ルール 1 ファイル。file 名と ID を揃える
    migration-allowlist.txt     # 移行過渡期の暫定除外（#655 で削除する）
    tests/catalog.rs            # 実装と docs/rules の 1 対 1・allowlist の健全性
    tests/rules.rs              # ルールごとの違反・準拠 fixture
  docs/rules/<rule_id>.md       # 理由カタログ（What it does / Why / Bad / How to fix）
  dylint/                       # 独立 workspace（nightly + rustc-dev）
    src/<rule>.rs               # 1 ルール 1 ファイル。file 名がそのまま lint 名になる
    fixtures/<rule>/fail, pass/ # UI テストの入力（.rs と同名の .stderr を対で置く）
    tests/ui.rs                 # fixtures を UI テストとして走らせる
```

## どの手段で止めるか（上から順に強い）

| 手段 | 使いどころ |
| --- | --- |
| 型・境界・データ構造 | そのバグのクラス自体を消せるなら、設計で消す |
| `tools/lints/arch-checker` | 構文・構造・依存・行数・path で判定できるもの |
| `tools/lints/dylint` | 名前ではなく rustc の解決結果（HIR）で判定する必要があるもの |
| 回帰テスト | 振る舞い・並行性・状態遷移・タイムアウト |
| 人間の確認 | 検査・CI の仕組み自体の変更（`tools/checks/protected_paths.py`） |

**設計で消せるものを lint で覆わない。**

## arch-checker

```sh
cargo run --manifest-path tools/lints/Cargo.toml -p arch-checker          # リポジトリ全体
cargo run --manifest-path tools/lints/Cargo.toml -p arch-checker -- --list-rules
cargo test  --manifest-path tools/lints/Cargo.toml                        # カタログ整合と fixture
```

違反は `path:line:column: error[arch::<rule_id>]` で出る。理由は
`docs/rules/<rule_id>.md`。新しい crate 構成（`crates/sf-*`）は 1 件も除外しない。

### ルールを足す

1. `arch-checker/src/rules/<rule_id>.rs` に `Rule` 実装と `ID` を書く
2. `arch-checker/src/rules/mod.rs` の `rules()` と `rule_ids()` に足す
3. `docs/rules/<rule_id>.md` を 4 見出し（`## What it does` / `## Why` / `## Bad` /
   `## How to fix`）で書く
4. `arch-checker/tests/rules.rs` に違反ケースと準拠ケースを足す

`cargo test` が「実装だけ」「ドキュメントだけ」を落とす。違反 fixture の無いルールは
入れない。fixture が無いルールは、半年後に静かに発火しなくなる。

### 移行過渡期の allowlist

`arch-checker/migration-allowlist.txt` は旧構成（`apps/`, `client/`, `host/`, `protocol/`,
`external-extensions/`）を `crates/sf-*` へ移す間だけ許す除外。**既存の違反ファイルを 1 行ずつ**
登録し、ディレクトリ単位では除外しない（新しいファイルの違反はそのまま落ちる）。旧構成の
外（`crates/` など）を指す行は `catalog.rs` が拒否する。移設が終わったファイルの行は、
存在しない path を指して `catalog.rs` が落ちるので、そのまま残せない。Issue #655 で
file ごと削除する。

## dylint

rustc の解決結果が要る検査だけ `dylint/` に置く。

1. `dylint/src/<rule>.rs` に `declare_lint!` と lint pass を書く
2. `dylint/src/lib.rs` の `register_lints` に登録する
3. `dylint/fixtures/<rule>/fail` と `pass` に `.rs` と同名の `.stderr` を対で置き、`dylint/tests/ui.rs` にテストを足す
4. `tools/ci/routes/dylint.py` の `RULES` に足す（`tools/ci/test_routes_dylint.py` が実装との一致を検査する）

CI では `dylint` route が本体 workspace 全体に `cargo dylint --all` を掛け、違反で落ちる
（warn のままでは素通りするため、`DYLINT_RUSTFLAGS` で自作ルールだけ error に上げている）。
ローカルでは次の 2 つで検証できる。

```sh
cd tools/lints/dylint && cargo test   # UI テスト（fixture の fail/pass）
cd tools/lints/dylint && cargo dylint --all
```

CI と同じ条件で本体 workspace に当てるには `python -m tools.ci.run dylint`。
`cargo-dylint` / `dylint-link` が無ければ skip する。版と toolchain は
`tools/ci/routes/dylint.py` と `dylint/rust-toolchain.toml` が正本。

Windows で repo の path が長いと link が `LNK1104` で落ちる。その場合は
`CARGO_TARGET_DIR` に短い path を渡す。

## 保護パス

`tools/lints/`・`tools/checks/`・`tools/ci/` 自体が保護パス。ルールを弱める変更（上限の
引き上げ、fixture の削除、検査の無効化）は `Policy` が notice で通知し、
`@yuki-net/reviews` の承認が必要になる。
