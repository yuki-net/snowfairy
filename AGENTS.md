# AGENTS.md — Snowfairy

リポジトリは開発中プロトタイプ。再設計や破壊的変更を躊躇しないこと。

## 基本原則
- コードとテストを実行時挙動の正本とし、内部契約・設計制約は `docs/specs/` を正本とする。未確定事項や推測を恒久仕様化しない。
- 不要な抽象化・空モジュール・重複実装は作らない（YAGNI）。
- 依頼範囲外の変更や、未コミットの差分に手を触れない。
- シークレット、資格情報、実環境固有の値をコードやリポジトリに含めない。
- コメント・ドキュメント・説明は日本語で簡潔に書く。識別子・API・技術用語は無理に日本語化しない。
- コード内コメントの統一基準: ソース・型・テストが真実。残すのは安全根拠（SAFETY 等）・lint 抑制理由・ツール制御指示のみ。他は原則削除する（言い換えの doc comment、手順説明、コメントアウト、先送りメモ・表現、履歴、文字化け）。機械検査は `sf-lints` の `common_no_prohibited_comment` が担う。

## Git・ブランチ運用
- **ブランチ作成**: `git fetch origin develop` で最新化し、`origin/develop` から作業ブランチを分岐する。
  - **Stacked PR**: 依存元ブランチから分岐し、PR作成時も `--base <依存元ブランチ>` を指定してGitHubのネイティブStack機能に連動させる。
- **ブランチ命名**: `<type>/<概要>` または `<type>/<issue番号>-<概要>`
  - `type` はGitHubラベルや一般的な区分（`feat`, `fix`, `refactor`, `docs`, `chore` 等）に準拠。
  - 例: `feat/issue-123-terminal`, `fix/remote-reconnect`, `refactor/desktop-state`
- **PR・Issue作成・更新**:
  - 指示を受けて新規作成する場合は差分確認のため原則 **Draft PR** とする（テンプレート準拠、ラベル付与、`@me` アサイン）。
  - 実装・検証が完了したら **Open（Ready for review）** にし、以降の追加修正やレビュー対応で勝手に Draft へ戻さない。
- **PR・Issue・コミット参照表記**:
  - フルURLは使用せず、リポジトリ内は `PR #<番号>`、`Issue #<番号>`、コミットは 7桁SHA（例: `bffb2ab`）で統一する（GitHubの自動リンクを活用）。
  - 外部リポジトリは `owner/repo#<番号>` を用いる（Issue解決の `Fixes #123` 等を除く）。

## 実装・技術制約
- **Desktop (GPUI)**: 描画処理・UIスレッド中にブロッキングI/Oを行わない。
- **非同期・状態**: 古い非同期結果による状態の上書きや、破棄済みリソースへのアクセスを防ぐ。
- **Remote / Local**: 接続切断だけでプロセス終了と誤認しない。環境差異で共通操作の意味を変えない。
- **状態の所有**: 状態やリソースの所有者を明確にし、不要な責務の重複を作らない。

## ドキュメント参照・管理
- ドキュメントの一括読み込みは禁止（コンテキスト圧迫と過去仕様への誤認防止）。
- 仕様参照は「作業対象の領域（各ディレクトリ直下）の `README.md`」および必要な仕様書のみピンポイントで読む。タスク種別ごとの「まず読む文書」は [docs/specs/README.md の索引](docs/specs/README.md) を見る。
- 全体文書の分類基準は [docs/README.md](docs/README.md) を正とする。
- コードやテストで十分なら新規文書は作らない。新設時は「誰が何を判断するための文書か」を明記する。
- 仕様変更時は、正本となる関連文書の更新・不要記述の削除を行う。

## 検証・品質
- 変更関連のテスト・CIを必ず通す。テスト条件の緩和によるパスは禁止。
- 不具合修正には回帰テストを追加する。
- UI変更は可能なら実画面で確認する。未確認箇所がある場合は再現手順と残存リスクを報告する。
- レビューでは不具合、データ損失、セキュリティ、並行性、リーク、テスト不足を最優先とする。
- **レビュー指摘への対応**:
  - 指摘に対する反射的なオウム返しや、場当たり的な局所パッチ（ワークアラウンド）の追加を禁止する。
  - 指摘が「局所的な実装漏れ」か「設計・状態の所有境界の歪み」かを判断し、根本的な見直しが必要な場合はコードを継ぎ接ぎせず人間に相談する。
  - 修正コミット後は、PR（または該当スレッド）に以下を明記して返信・報告する：
    - **対応内容**: 変更箇所の概要（簡潔に）
    - **判断・理由**: なぜその修正としたか（局所修正の妥当性など）
    - **コミット**: 7桁SHA（例: `bffb2ab`）

## 保護パス（改変検知）
- 次の path は **保護パス**。変更すると `Policy` が notice で通知する：`**/AGENTS.md`、`Cargo.toml`、`.github/workflows/`、`.github/CODEOWNERS`、`tools/check*.py`、`tools/ci/`、`tools/release/`
- 現在は通知だけで、レビュー承認はマージ条件にしない。`develop` と `main` では CI の `Gate` が必須で、削除と非 fast-forward は禁止する。
- 強制マージ用の bypass はラベルやコメントではなく GitHub rulesets で管理する。保護範囲を変えるときは `tools/ci/protected_paths.py` と `.github/CODEOWNERS` を同期し、レビュー必須に戻すときは rulesets も同時に更新する。
- 一度直した指摘をルールにするときは、別リポジトリ `yuki-net/sf-lints` に足す（置き場所は `yuki-net/sf-lints/.agents/skills/add-lint-rule/SKILL.md` で決める）。本体の `sf-lint-cli` は `tools/ci/sf_lints.py` の `LINT_TAG` で固定した版を `SHA256SUMS` で検証して取り込む。sf-lints の版を上げるときは、その版が出す違反を同じ PR で直す。

## アーキテクチャ
- workspace は `crates/sf-*` のフラット構成。基盤（`sf-protocol`, `sf-mcp`）、拡張（`sf-extension-*`, `sf-host-extensions`）、Host（`sf-host*`）、クライアント（`sf-app-*`）、機能（`sf-terminal`, `sf-editor`, `sf-files`）。命名規則は `docs/specs/architecture.md` の『クレート配置と命名』を正本とする。拡張は別リポジトリに置く。
- 依存方向とモジュールの向きは sf-lints のルール（`yuki-net/sf-lints/crates/sf-lint-cli/docs/rules/`）を正本とする。状態の所有と配置は `docs/specs/architecture.md`、領域固有の判断はその `README.md` を参照する。
- 変更時は `python tools/check.py repository architecture` を実行する。例外・allowlist は持たない。
- コード・構成の検査規則は `yuki-net/sf-lints` が持つ（`stable` の `sf-lint-cli` と `nightly` の `sf-dylint`）。`sf-lint-cli` と `sf-dylint` は `tools/ci/sf_lints.py` の `LINT_TAG` で固定した版を使う。規則のテストは sf-lints の `cargo test` で行う。

DesktopのLayoutを変更するときは、Panel/Featureごとの独自Tab管理を追加せず、`crates/sf-app-shell/src/model/layout` の共通Layout APIと、[Workbench の README](crates/sf-app-workbench/README.md) および `docs/specs/architecture.md` の責務分離を先に確認する。
