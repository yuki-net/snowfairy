# lints — アーキテクチャ規則と HIR 検査

アーキテクチャの境界は「ルール実装」と「理由カタログ」を 1 対 1 で持つ。
違反の出力には理由ドキュメントの path が付き、出力だけで直し方まで分かる。
arch-checker のルールは `docs/rules/<id>.md` を 1 つ持つ。HIR が要る dylint のルールは別リポジトリ
`yuki-net/sf-lints` にあり、そちらも同じ形式のカタログを持つ。

```
tools/lints/
  Cargo.toml                    # arch-checker の独立 workspace（stable）
  arch-checker/
    src/rules/<rule_id>.rs      # 1 ルール 1 ファイル。file 名と ID を揃える
    tests/catalog.rs            # 実装と docs/rules の 1 対 1（arch-checker + dylint）
    tests/rules.rs              # ルールごとの違反・準拠 fixture
  docs/rules/<rule_id>.md       # 理由カタログ（What it does / Why / Bad / How to fix）
```

## どの手段で止めるか（上から順に強い）

| 手段 | 使いどころ |
| --- | --- |
| 型・境界・データ構造 | そのバグのクラス自体を消せるなら、設計で消す |
| `tools/lints/arch-checker` | 構文・構造・依存・行数・path で判定できるもの |
| `yuki-net/sf-lints`（別リポジトリ、dylint） | 名前ではなく rustc の解決結果（HIR）で判定する必要があるもの |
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
`docs/rules/<rule_id>.md`。除外リストは持たず、`crates/sf-*` を含む全ソースが対象。

### ルールを足す

1. `arch-checker/src/rules/<rule_id>.rs` に `Rule` 実装と `ID` を書く
2. `arch-checker/src/rules/mod.rs` の `rules()` と `rule_ids()` に足す
3. `docs/rules/<rule_id>.md` を 4 見出し（`## What it does` / `## Why` / `## Bad` /
   `## How to fix`）で書く
4. `arch-checker/tests/rules.rs` に違反ケースと準拠ケースを足す

`cargo test` が「実装だけ」「ドキュメントだけ」を落とす。違反 fixture の無いルールは
入れない。fixture が無いルールは、半年後に静かに発火しなくなる。

## dylint

HIR が要る検査は別リポジトリ `yuki-net/sf-lints`（公開）にある。ルールの追加・UI fixture・理由カタログはそちらで行う。
本体はその commit（後にタグ）を `tools/ci/routes/dylint.py` の `LIBRARY_REV` で固定し、`cargo dylint --git` で取り込んで本体 workspace 全体に掛ける。

```sh
git clone https://github.com/yuki-net/sf-lints && cd sf-lints
cargo test --locked                       # UI fixture とカタログ整合
```

本体で CI と同じ条件で当てるには `python -m tools.ci.run dylint`。`cargo-dylint` / `dylint-link` が無ければ skip する。
版と toolchain、取り込む commit は `tools/ci/routes/dylint.py` が正本。取り込み先を変えるときは、sf-lints 側で
`RULES` と同じ名前のルールが揃っていることを確認してから本体 PR で更新する。

Windows で repo の path が長いと link が `LNK1104` で落ちる。その場合は
`CARGO_TARGET_DIR` に短い path を渡す。
