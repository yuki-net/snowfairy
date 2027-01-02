---
name: run-ci
description: Snowfairy の変更をコミット・push・PR する前に、GitHub CI と同じ検証をローカルで回す。変更に合う route の選択、失敗 step のログ確認、修正後の再実行、保護パスの確認に使う。
---

# run-ci

Snowfairy の CI は `tools/ci/` が正本。`.github/workflows/ci.yml` は実行プロファイル × OS の matrix を展開するだけで、検証の中身は `tools/ci/routes/<route>.py` が持つ。ローカルでも同じ `tools/ci` を直接実行する。

## 前提

- リポジトリルートで実行する。
- Python は CI と同じ 3.12 系を使う。
- Rust / Node を含む route は、その route が必要とする toolchain が入っている場合だけ実行できる。

## 手順

### 1. 変更と選択 route を確認する

```powershell
git status --short
python -m tools.ci.plan --selected --reason --base origin/develop
```

- 正本は `develop`。`--base` の既定も `origin/develop` で、PR 全体を `origin/develop...HEAD` と未コミット変更の和で見る。
- 作業中の未コミット分だけを見るときは `--worktree`。
- stacked PR では `--base <依存元ブランチ>` を明示する。
- `--reason` は選択理由を stderr に出す。route が想定と違うときは、まず crate の依存関係と `tools/ci/verification.py`（検証スコープ）、`tools/ci/paths.py`（例外 path）を確認する。

### 2. 選択された route を実行する

```powershell
python -m tools.ci.watch --worktree
```

- `watch` は選択された検証スイートを実行プロファイル単位の job にまとめ、GitHub と同じ並列で実行する。
- コミット済みの差分まで含めて PR 前に確認するときは、`--worktree` を外して `python -m tools.ci.watch`。
- 1 検証スイートだけ確認するときは `python -m tools.ci.run <route>`。
- Rust を含む検証スイートが選ばれると、`format`・`lint`・`dylint` は自動で追加される。
- コミット前の軽い検査は `python -m tools.ci.lint --fast`、全 lint の結果をまとめて見るときは `python -m tools.ci.lint`。
- route 一覧と必要な前提は `python -m tools.ci.run --list`。

主な route:

| route | 対象 |
| --- | --- |
| `repository` | Python の検査、アーキテクチャ検査（`sf-lint-cli`）、拡張の宣言・構成、ドキュメントや `.agents/` の変更 |
| `format` | `cargo fmt --all -- --check` |
| `lint` | workspace の clippy |
| `dev_commands` | Windows の開発用スクリプト・`.run` |
| `rust_core` | Rust 共通クレート |
| `host` | Host の build / test |
| `extensions` | 拡張実行基盤（native ABI・署名・ロック・PTY）の検証 |
| `desktop` | Desktop (GPUI) の test / build |
| `web` | Web / wasm の検証 |

### 3. 失敗した step だけを読む

成功 step の出力は捨てられている。失敗時は、まず表示された route と step 名を確認し、その step のログだけを読む。

```powershell
Get-ChildItem .ci/logs/<route>
Get-Content .ci/logs/<route>/<step>.log -Tail 80
```

- ログのファイル名は step 名の空白などを `-` に置換したもの。例: `Run repository checks` → `.ci/logs/repository/Run-repository-checks.log`。
- 状態は `.ci/state/<job>.json`。`failed_step` と `failure` に失敗理由が残る。
- 成功した step のログをまとめて読まない。原因の切り分けに必要な範囲だけ読む。
- `.ci/` は `.gitignore` 済み。コミットしない。

### 4. 修正して再実行する

```powershell
python -m tools.ci.run <route> --step "<step name>"
python -m tools.ci.watch --worktree
```

- まず失敗した route / step だけを再実行する。
- 修正が他 route に影響し得るなら、最後に選択 route 全体を `watch` で通す。
- CI 定義や path 規則を変えたときは、`--full` で全 route を確認する。通常の修正で `--full` を使って選択漏れを隠さない。

## 判断指針

- ドキュメント、`.agents/`、Python の運用ツールだけなら `repository` で足りる。
- `tools/ci/`、`tools/check.py`、`tools/test_check.py`、`.github/workflows/` の変更は、どの route が壊れたか分からないため全 route が選ばれる（OS は `--prefer-os windows` の対象）。`tools/release/` だけの変更は `repository` のみだが、`tools/release/trusted-keys.json` は launcher が build 時に埋め込むため `desktop` も選ばれる。
- アーキテクチャの構文・依存・path 規則は `python tools/check.py repository architecture`（`sf-lint-cli`）、HIR 規則は `dylint` route で確認する。規則そのもののテストは sf-lints の `cargo test` が持つ。
- 未知の path は安全側に倒して全 route が選ばれる。新しい crate は `tools/ci/verification.py` の `SCOPE_PACKAGES` に割り当てる。例外 path は `tools/ci/paths.py` の `OVERRIDE_RULES` に最小限で足す。
- 前提が無くて route が実行できない場合、`run.py` は既定で終了コード 1 を返す（`--no-strict` で従来の skip に戻せるが、これは「検証済み」ではない）。未実行の route と不足している前提を報告する。
- macOS など CI に無い OS の挙動は、ローカルで代替できない。確認していない OS を「確認済み」と書かない。

## 禁止事項

- `.github/workflows/ci.yml` に検証 step を直書きしない。検証は `tools/ci/routes/<route>.py` に足す。
- `--no-prerequisite-check` をローカルで使わない。これは CI の matrix が前提をセットアップ済みであることを前提にしたフラグで、ローカルの前提不足を隠す。同じ理由で `--no-strict` も常用しない。
- テスト条件を緩めない。assert の削除、`#[ignore]` の追加、timeout の延長、fixture の削除で緑にしない。
- skip や未実行を成功として扱わない。
- 失敗ログを読まずに再実行を繰り返さない。

## 保護パス

保護パスの正本は `tools/ci/protected_paths.py` の `PROTECTED` と `.github/CODEOWNERS`。代表例:

- `**/AGENTS.md`
- `Cargo.toml`
- `.github/workflows/`、`.github/CODEOWNERS`
- `tools/ci/`、`tools/check*.py`、`tools/release/`

これらを変更する PR は `Policy` が notice を出す。現在はレビュー承認をマージ条件にせず、CI の `Gate` が必須。強制マージ用の bypass は GitHub rulesets で管理する。`.agents/skills/` は現在 `repository` route で検証する。
