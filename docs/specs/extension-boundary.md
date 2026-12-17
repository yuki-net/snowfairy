# 拡張・Terminal・パネル UI の境界

拡張基盤・個別機能（Git / Terminal）・本体アプリの間で、新しい依存を足してよいかを判断するための正本。拡張の追加、Git と Terminal の扱い、パネル UI の契約を触る開発者が、依存の向きと持ち場を決めるために読む。

層と状態所有の正本は [責務と依存方向](architecture.md)、依存の向きの正本は sf-lints のルール。この文書はその上で拡張とパネル UI の境界だけを扱う。

## 拡張の 3 形態

| 形態 | 例 | 契約の正本 | 実行 | 宣言の置き場 | Client 実装 | 取り外し |
| --- | --- | --- | --- | --- | --- | --- |
| 本体機能（core） | Editor / Files / Search / Resource Manager | 各 module の型 | 本体 crate に直結 | `crates/sf-app-shell/src/model/chrome` の表（binary に埋め込む） | `crates/sf-app-workbench/src/view/features/*` | 不可 |
| バンドル拡張（bundled） | 現在なし | Extension API の宣言スキーマ | 宣言だけ（実行は本体 crate） | `crates/sf-host/bundled/<name>/`（現在は空） | なし | 不可（版更新のみ） |
| 切り離し可能な拡張（external） | Git（package id `snowfairy.git`） | Extension API v2（`sf-ext-sdk`） | `yuki-net/sf-ext-git`（別プロセス、JSON-RPC） | 拡張の `sf.ui.describe` | なし（本体の共通描画器） | 可 |

3 形態は「宣言の運び方」だけが違う。宣言スキーマ・検証・描画器は共有する（[パネル外](chrome.md)・[パネル内](panel-ui.md)）。違ってよいのは実行場所と取り外し可否だけである。

## 依存ルール

R1〜R10 を、外部拡張を足すときに守る規則とする。

- R1 `crates/sf-protocol` は本体の他領域（`crates/sf-*`）へ依存しない（`boundary_layer_dependency`）。
- R2 `crates/sf-host*` は UI 側へ依存しない（`boundary_layer_dependency`）。
- R3 `client` の共通 crate（`sf-app-core` / `sf-app-shell` / `sf-ui-kit`）は外部拡張の crate へ依存しない。
- R4 `sf-app-workbench` は機能の組み立て（Feature の登録、content renderer の登録、拡張 ID の解決）を持たない。組み立ては `crates/sf-app-desktop` / `crates/sf-app-web-wasm` の Composition Root が行う。
- R5 外部拡張の実装は `crates/sf-protocol` と自分の contract crate にだけ依存する。UI 側 の型を直接使わず、公開描画器の API と宣言型だけを使う。
- R6 Host は切り離し可能な拡張の操作名・DTO 形状・拡張 ID を持たない。知るのは capability の割り当てまでとする。割り当ては package の manifest `dispatch` 宣言（`operations` / `payload_capabilities` / `resource_fields` / `default`）から読み、path の解決は `snowfairy.extension.paths` 契約だけを使う。
- R7 PKCE・credential・接続世代のような Host と Client の両方が使う値は、`client-` を冠さない共有 crate に置く。
- R8 パネル外の宣言語彙は内部機能と外部拡張で同一型にする。`StaticChrome` を提供元ごとに割らない。
- R9 `sf-app-shell` は機能固有 crate へ依存しない。機能固有の保存値は `PersistedResource`（`kind` + `payload`）で受け、意味は所有機能が決める。
- R10 パネル内の描画は `sf-ui-kit::components::panel_ui` の 1 実装を通す。独自のノード組み立てを増やさない。

### 検査が強制している範囲

R1・R2 は `boundary_layer_dependency`（種別の許可表）が検査する。R3〜R10 は種別の許可表では表せないので、依存を足す前にここで判断する。例外ファイルは持たない。

## Terminal の役割分担

Terminal には独立した 2 経路があり、所有する状態と寿命が違う。

| 経路 | 契約の正本 | Host 実装 | 所有者・寿命 | 現在の利用者 |
| --- | --- | --- | --- | --- |
| 本体直結（Terminal 機能） | `crates/sf-protocol` の `RequestBody::Terminal` / `TerminalRequest` と `crates/sf-protocol::terminal`（`TerminalBackend`） | `crates/sf-terminal::adapter` の `TerminalService` | Host の Session と `sf-host-runtime` の実行資源 | Desktop と Web の Terminal タブ |
| 拡張向け PTY 貸出（`pty-v1`） | `crates/sf-protocol::process::pty` の `PtyService` と `crates/sf-extension-api/wit/pty-v1` | `crates/sf-host-extension-runtime/src/adapter/extension_pty.rs` の `PtyBroker` と `crates/sf-host-platform::process::pty::LocalPtyService` | 呼び出し拡張の owner と attachment | 承認済み拡張の `pty.v1.*` |

整理方針は次の 3 点。

- PTY の実装は `crates/sf-host-platform::process::pty` の 1 つだけにする。`crates/sf-terminal/src/adapter/` も `LocalPtyService` を使う。どの経路にも 2 つ目の PTY 実装を足さない。
- Terminal 機能と拡張向け PTY 貸出は別の port のまま保つ。`TerminalBackend` は画面モデル・profile・セッション復元を伴い、`PtyService` は byte 列と owner / attachment だけを持つ。統合すると Terminal の内部型が拡張へ漏れ、寿命（タブと実行資源）も一致しなくなる。
- 組み込み宣言は宣言だけを持ち、実行コードを宣言へ移さない。`extension.json` の `bundled: true` と `InstallPolicy::BundledUpgrade` が取り外し不可を表す。外部拡張と同じスキーマ・同じ登録経路を維持し、提供元ごとに分岐させない。

## パネル UI の境界

### パネル外（採用済み。維持する）

内部機能も外部拡張も `StaticChrome` を通る。内部機能は `crates/sf-app-shell/src/model/chrome` の表を起動時に `builtin_chrome() -> StaticChrome` へ変換し、`ChromeRegistry::new()` が `StaticChrome::validate("snowfairy.core")` を通す。外部拡張は package の `chrome.json` を Host が読み、`StaticChrome::validate(owner)` を通す。メニュー・バー・Keymap・Command Palette は同じ `StaticChrome` を読む（[パネル外 UI の宣言と配置](chrome.md)）。

したがって `CommandDeclaration` / `MenuItemDeclaration` / `ChromeItemDeclaration` と `ChromeSurface` / `ChromeRegion` / `ChromeSlotSource` / `ChromeWidget` は、「内部専用」「拡張専用」に割らない。R8 の対象である。

### パネル内

描画器は `crates/sf-ui-kit/src/view/components/panel_ui` の 1 つで、公開 API は `panel_ui(tree, state, on_action, cx)`。内部機能は構築 API、外部拡張は JSON を使い、どちらも `validate(owner)` と上限（1024 node、深さ 32、1 list / tree 256 行）を通る（[パネル内 UI ツリーの宣言と描画](panel-ui.md)）。現在の内部利用は Resource Manager（`crates/sf-files/src/view/resource_manager/panel_ui/`）と Terminal のパネルメニュー・終了確認で、外部拡張からのパネルツリー配信はまだ無い。

境界の規則は 2 つだけ置く。パネル内の型は面・スロット・配置を持たない（それは `chrome` の語彙）。パネル外の型はノード・バインディングを持たない。

### `extension_ui` の分離案

`chrome/`（宣言語彙 `declarations.rs` と利用者配置 `layout.rs`）と `panel/` は分離済み。残りは package から読む入力契約（`static_chrome.rs` / `static_views.rs` / `static_contributions.rs`）が、共有の型と同じ階層に並んでいる点である。

分離案は次のモジュール構成とする。

```
extension_ui/
  mod.rs             再輸出のみ
  ids.rs             共有 ID
  activation.rs      共有: 有効化条件
  contribution.rs    共有: UiContribution / UiSlot / ZonePosition / TabReference
  feature.rs         共有: FeatureDescriptor / FeatureKind
  persistence.rs     共有: PersistedResource
  chrome/
    mod.rs           パネル外の宣言語彙（Command / Menu / Item / Widget / Surface / Region / Slot）
    layout.rs        ChromeLayout / TabDisplay / SidebarColumns / CustomShortcut
  package/           外部拡張 package の入力契約（Host が読む JSON）
    chrome.rs        StaticChrome
    views.rs         StaticViews
    contributions.rs StaticContributions
  panel/             パネル内 UI 契約（mod / validate / menu / dialog）
```

分離に伴う規則は 3 つ。

- `chrome/layout.rs` は拡張 package から読まない。永続化の所有者は `crates/sf-app-core/src/state/declaration_cache.rs` と `crates/sf-app-desktop/src/adapter/persistence` のままとし、`package/*` の型に `ChromeLayout` を含めない。
- `package/*` は serde の入力型だけを置く。内部機能専用の語彙をここへ足さない。`StaticChrome` は内部機能の `builtin_chrome()` も作るため、内部用と拡張用に型を割らない（R8）。
- `panel/` は `chrome` の語彙を参照してよいが、`chrome` は `panel` を参照しない。唯一の例外は `UiContribution.panel_ui: Option<PanelUiId>` で、パネル内ツリーを指す単一の入口として維持する。

## 決定事項

- パネルの中は、内部機能が宣言を組み立てる API を直接使い、外部拡張は Host 経由で同じ型を配る。描画器と検証は 1 つのまま。
- Git は外部拡張に徹する（`yuki-net/sf-ext-git`）。Host は capability の対応を package の宣言から読み、拡張固有の ID・操作名・応答形状を持たない（R6）。
