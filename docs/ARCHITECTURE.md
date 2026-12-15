# Architecture

この文書は Snowfairy 全体に関わる **設計の理由と守るべき意味** を扱います。現在の crate
配置やディレクトリ一覧はソースコードが正本です。プロトタイプの再構築を禁止しません。

## workspace の形

コードは `crates/sf-*` のフラットな workspace に集約します。領域ごとに中間フォルダを
作らず、1 crate = 1 ディレクトリです。役割は次の層で捉えます。

- **基盤**: `sf-protocol`（wire・イベント・共通 DTO）と `sf-extension-api`（外部拡張の ABI / WIT）。
- **状態と UI**: `sf-app-shell`（layout・runtime）、`sf-ui-kit`（表示部品・theme・文言）、
  `sf-app-core`（Client 共通の通信と GPUI 非依存の Client 状態）。
- **機能**: `sf-editor` / `sf-files` / `sf-terminal`。機能同士は直接依存せず、`sf-app-shell` か
  `sf-protocol` の型を経由します。
- **Host**: `sf-host` と `sf-host-*`（runtime・transport・OS 実装・拡張実行）。
- **クライアント**: `sf-app-workbench`（Desktop と Web が共有する画面の組み立て）。
- **エントリ**: `sf-app-desktop`（Desktop の Composition Root・永続化）、`sf-app-launcher` / `sf-app-web-wasm`。
- **拡張**: `external-extensions/*`。本体から切り離せる契約・実行コード・UI・状態を持ちます。

## Client と実行環境

Snowfairy は Rust を中心に、ネイティブの Client と、ファイル・Git・プロセス・Agent などを
扱う実行環境の分離を目指します。現時点では GPUI Desktop を主要な検証対象とします。

Client は focus、selection、scroll、画面構成、描画 cache を所有し、実行環境はファイル・
プロセス・実行状態などの正規状態を所有します。UI が直接 OS 資源を操作したり、複数の表示側が
独立に正規状態を上書きしたりしないためです。Local と Remote は接続方法が違っても、操作の
意味と所有権をできる限り共有します。

## 責務と状態

- 会話の履歴、Agent の実行、Worktree、プロセスのライフサイクルは同じ概念ではありません。
  画面やタブの寿命を実行資源の寿命に直結しません。
- 状態の所有者と更新の入口を明確にします。複数の独立した正本を作りません。
- 非同期の応答には必要に応じて世代・revision 等を使い、古い結果を新しい状態へ誤適用しません。
- 外部 CLI・SDK・OS 固有形式を、必要もなく複数領域へ広げません。
- 共通の抽象化は実際の利用者・変更理由がある場合に導入し、将来像だけの空の境界は作りません。

## 境界の検査

境界は別リポジトリ `yuki-net/sf-lints` の「ルール実装」と「理由カタログ」の 1 対 1 で維持します。

- 構文・構造・依存・行数・path で判定できる規則は `sf-lint-cli`（`stable`）が持ちます。
- rustc の解決結果（HIR）が要る規則は `sf-dylint`（`nightly`）が持ちます。
- クレートの役割と依存してよい向きは `sf-lint-spec` が持ちます。
- 例外ファイル・allowlist は持たず、`crates/sf-*` を含む全ソースを検査します。
  違反を回避するのではなく、依存方向か配置を直します。
- 本体が使う `sf-lint-cli` と `sf-dylint` は `tools/ci/sf_lints.py` の `LINT_TAG` で固定した版を使い、`sf-lint-cli` は `SHA256SUMS` で検証して取得します。版を上げるときは、その版が出す違反を同じ PR で直します。

## この文書に書かないこと

詳細な型、コマンド、フォルダ構成、ライブラリのバージョン、個別機能の内部仕様はここで管理
しません。利用者向けの操作は別リポジトリ `yuki-net/sf-web-docs`、個別の技術的制約は `docs/specs/`、実装・テストの
現在地はコードと CI を確認してください。
