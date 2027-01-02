# CI の検証

CI で走る検証は、ローカルでも同じものが同じコマンドで走ります。GitHub Actions は最後の確認として使う。
検証の正本は `tools/ci/` に置き、`.github/workflows/ci.yml` は matrix を展開して `run.py` に委譲するだけです。

## 何が正本か

- 検証スイート（何を保証するか）: `tools/ci/routes/<route>.py`（1 route 1 ファイル）。
- crate の検証スコープ: `tools/ci/verification.py` の `SCOPE_PACKAGES`。`tools/check.py` の cargo scope と lint の backend scope もここから引く。
- workspace の crate 名・種別・path 依存: `tools/ci/workspace.py` が各 `crates/*/Cargo.toml` から読む。
- path → 検証スイート: `tools/ci/paths.py`。crate 配下の通常ファイルは workspace の依存グラフと `SCOPE_PACKAGES` から導出し、`OVERRIDE_RULES` は crate に当てはまらない path と明示的な追加だけを持つ。
- 実行プロファイル（どう実行するか）: `tools/ci/profiles.py`。検証スイートを独立に並列実行する lane として定義し、cache を共有できる lane は同じキーを読む。matrix の job 名は `<検証内容> / <OS>`。
- `tools/ci/plan.py` が選択された検証スイートを実行プロファイル × OS の matrix にし、`tools/ci/run.py` が 1 job をローカル / GitHub 共通で実行する。
- `tools/ci/routes/platforms/<route>_<os>.py` は OS 固有の追加 step を置く場所。ファイルを置くだけで効く。

## OS と実行プロファイル

- 開発機は Windows。develop 向け PR は `--prefer-os windows` で、Windows 実装がある検証スイートは Windows だけで走らせる。Linux の実行は現状 Format のみで、意図的に最小にしている（将来の Linux 対応で増やす）。
- `main` 向け PR・手動の full 実行は全 OS。`--only-os` で runner を絞れる。
- 実行プロファイルは `repository`・`format`・`lint`・`dylint`・`core`（Rust Core）・`host`・`extensions`・`desktop`・`web`。native の4スイートは独立した lane で並列に走らせ、wall time が合計にならないようにする。
- job の中の検証スイート名（Rust Core / Host / Desktop / Web / Extensions など）は従来の論理名を残す。
- `runs_on` に無い OS の job は生まれない（skip で緑にならない）。

## 参考: 検証スイート（routes）

| route | 内容 |
| --- | --- |
| `repository` | Python ツール・拡張・文書 path・CI 定義の検査 |
| `format` | rustfmt（Linux のみ） |
| `lint` | sf-lint-cli と clippy。失敗しても後続 step を実行して全診断を集める |
| `dylint` | nightly + rustc-dev の HIR ルール（Windows） |
| `rust_core` | backend workspace の architecture と test |
| `host` | sf-host の test / build |
| `extensions` | 拡張 fixture・native / PTY・smoke・packaging |
| `desktop` | GPUI Desktop と Web wasm entry の native test / build |
| `web` | wasm ビルド・Node テスト・ページサーバーのテスト（E2E は現段階で持たない） |
| `dev_commands` | 開発起動コマンドと dev-session のテスト |

## 差分の範囲（plan / watch のモード）

既定は「PR の差分＋未コミット」。

| モード | コマンド | 見る範囲 |
| --- | --- | --- |
| 既定 | （指定なし） | `base...HEAD`（three-dot）と未コミット（staged/unstaged/untracked）の和 |
| 未コミットだけ | `--worktree` | 作業ツリーの変更だけ |
| 全部 | `--full`（`--no-diff` も可） | diff を取らず全スイート |

- three-dot なのは、base 側にしか無いコミットを「削除」と誤認しないため。
- base が解決できない場合は全スイートに倒す（取りこぼすより回しすぎる方を選ぶ）。
- CI では `plan` が変更 path を `.ci/plan/changed-paths.json` に書き、artifact で各 job に配る。`run.py` はそのファイルで `Step.paths` を判定するため、job の checkout が浅くても step の絞り込みが効く。

## step 単位の skip（`Step.paths`）

route が選ばれても、その中の step が変更 path に無関係なことがある。`Step.paths` にパターンを書くと、変更 path がどれかに一致したときだけその step を実行する。判定は `paths.matches` と同じ規則。

- `paths` が空の step は常に実行する。
- 一致しなければ `skip <step> (no matching path)` を notice に出し、skipped として残す。
- base が解決できない・変更 path ファイルが null のときは全 step を実行する（安全側）。

## GitHub での起動とキャッシュ

- `pull_request`、`push`（`develop` / `main`）、`workflow_dispatch`（`full` 入力）で起動する。
- 保護パス `**/AGENTS.md`・`Cargo.toml`・`.github/workflows/`・`.github/CODEOWNERS`・`tools/check*.py`・`tools/ci/`・`tools/release/` の変更は `Policy` が notice で通知する。マージには CI の `Gate` が必須で、強制マージ用の bypass は GitHub rulesets で管理する。
- Rust キャッシュは `Swatinem/rust-cache@v2`。キーは `rust-<os><cache_key>`（profile ごと）で、追加キーは `Cargo.lock` のハッシュ、環境ハッシュは無効にする。`Cargo.toml` / `.cargo/config.toml` の小さな変更で全依存キャッシュを捨てないため。
- 保存者は 1 キーにつき 1 profile。`core` は Windows / Linux の `-core` を保存し、`host` / `extensions` / `lint` はそれを読むだけ、`dylint` は `-dylint`、`desktop` は `-desktop`、`web` は `-web` を保存する。保存は push（develop / main）のときだけで、PR と workflow_dispatch では保存しない。
- `core` と `desktop` は workspace crate キャッシュを試す（`cache-workspace-crates: true`）。効果と容量は `.ci` の計測と Actions の cache 容量で確認しながら調整する（リポジトリ上限は 10 GiB）。
- 独立 lane を並列に走らせるので、native の wall time は各 lane の最大値になる。1 job に直列化すると合計時間になり開発速度を落とすため、重いスイートは並列を保つ。

## 保護パス（policy）とマージゲート

`protected_paths.py` が保護パス（`**/AGENTS.md`・`Cargo.toml`・`.github/workflows/`・`.github/CODEOWNERS`・`tools/check*.py`・`tools/ci/`・`tools/release/`）を定義し、`tools/ci/policy.py` が **notice と job summary で通知**する。
このチェックは失敗せず、現在はレビュー承認をマージ条件にしない。`develop` と `main` では CI の `Gate`（`plan` と `ci` の結果を検証する必須チェック）が必須で、強制マージ用の bypass は GitHub rulesets で管理する。ローカルでは `python -m tools.ci.policy --base origin/develop` で確認できる（notice を出しても終了コードは 0）。

## ローカルで回す（入口）

```powershell
python -m tools.ci.run --list                  # route / runs_on / 前提を確認
python -m tools.ci.run <route>                # 1 検証スイート（--step / --os / --json / --base も使える）
python -m tools.ci.run --job <profile> --checks <a,b>  # 実行プロファイルの job を 1 つ実行
python -m tools.ci.watch                      # PR の差分 + 未コミットを CI と同じ job 単位で並列に
python -m tools.ci.plan --selected --reason    # 選択 route と理由だけ表示
python -m tools.ci.measure <route>             # step 別の所要時間
python -m tools.ci.lint --fast                 # コミット時向けの静的 lint（sf-lint-cli + CI 不変条件）
python -m tools.ci.lint                        # full lint（clippy / dylint も含め全結果を集約）
python tools/check.py <surface> [stage]        # repository / rust_core / host / desktop の検証
```

- 成功した step の出力は捨て、失敗した step だけ末尾 40 行を表示する。全文は `.ci/logs/<route>/<step>.log`、状態は `.ci/state/<job>.json` に残る。
- 前提（cargo / node / wasm-bindgen / cargo-dylint）が無い route は既定で失敗する（`--no-strict` で skip に戻せるが、検証済みではない）。
- `{npm}` / `{runner_temp}` は対象 OS のコマンド名・一時ディレクトリに展開する。step の上限は `Step.timeout_minutes`（無指定なら `Route.timeout_minutes` − 10 分）。

## 検証を追加するとき

1. crate の検証対象を変えるなら `tools/ci/verification.py` の `SCOPE_PACKAGES` を直す（`tools/check.py` と lint scope も自動で追随する）。
2. step を足すなら `tools/ci/routes/<route>.py` の `Route.steps` に `Step` を足す（argv で書く）。
3. 新しい実行プロファイルが必要なら `tools/ci/profiles.py` に `Profile` を足す。既存の profile に入るなら足さない。
4. 例外 path があるなら `tools/ci/paths.py` の `OVERRIDE_RULES` に最小限で足す（通常は crate 名と依存グラフから導出される）。
5. `python -m tools.ci.run <route> --step <新しい step 名>` でローカル確認する。

`sf-lints` の `sf-lint-cli` / `sf-dylint` は別リポジトリ。版は `tools/ci/sf_lints.py` の `LINT_TAG` で固定し、`SHA256SUMS` で検証して取得する。版を上げるときは、その版が出す違反を同じ PR で直す。
