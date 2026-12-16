# Workbench

Desktop と Web が共有する画面（Rust/GPUI）の実装領域です。現在のファイル配置や Entity 分割はプロトタイプであり、今後の設計変更を妨げる規則ではありません。

Desktop の起動・更新・Host 接続は [Desktop](../sf-app-desktop/README.md) が持ちます。

## 役割と理由

- Window、Panel、focus、layoutを扱うShellと、個別の機能の状態を混同しない。全機能の可変状態を巨大なShellへ集約しないためです。
- 描画は現在の状態からUI要素を作ることに集中し、Render中の外部I/OやUIスレッドのblockingを避ける。描画の応答性を守るためです。
- Editorの入力や選択など即時性が必要な表示状態を、不必要な外部応答待ちにしない。
- 非同期の結果は、対象の状態や世代を確かめてから適用する。古い結果による画面の巻き戻りを防ぐためです。
- GPUI固有の型やEventをバックエンドの共通契約へ漏らさない。

必要な境界は状態の所有者やライフサイクルで判断し、行数のためだけのEntity・ファイル分割をしません。

## Command と Keymap

Command ID は操作を識別し、Keymap は Desktop 上のキーから既存の GPUI Action への割り当てを解決する。Editor と Quick Search の内部入力は Command と分ける。各 Command の複数 Binding を既定値、選択 Preset、User Override の順に解決する。Preset と Override は未指定なら継承し、明示解除または Binding 一覧の置換もできる。先頭の Binding を表示用とする。実行時の再適用は内部入力も含めて再登録し、他の登録元による GPUI Binding の変更を検知した場合は再適用を拒否する。

Preset 登録と portable な設定値は Desktop UI が持ち、Host に Keymap を送らない。設定の保存先への接続、外部 Extension のロード、Keymap の設定 UI は未実装。

UIの共通の意図は [Design](../../docs/DESIGN.md)、手動検証の扱いは [AGENTS.md](../../AGENTS.md) を参照してください。

## ディレクトリの責務

- `src/view/` は個別機能の表示・入力・描画と、Panel・Tab・Layout の組み立てを持ちます。Desktop と Web の両方から同じ API を使います。
- `src/wiring/` は Desktop の起動時に一度だけ行う初期化（診断ログ・App Global・hot reload）を持ちます。
- `src/assets/` は共有 UI の同梱フォントを持ちます。Web も同じアセットを読みます。
- 左のProject / Conversationで既存フォルダをProjectへ登録し、登録先からPrimaryを一つ、Subを任意で一つ選んで会話を作成します。Git管理されていない既存ソースフォルダも選べます。
- 会話の選択・Primary/Sub・文書とPanelの復元参照はDesktopの保存状態です。既存のConversation IDを復元キーに再利用します。切替ではHostの文書・PTY・CLIを終了しません。Worktreeの作成・カスタマイズはGit操作として扱います。
- Project / Conversationの保存状態が壊れている場合はエラーを表示して書き戻しを拒否します。従来の会話はrootごとのProjectへ移行し、Project未所属の下書きはProject外の復元項目として残します。
- UI に Backend の正規状態や実行ロジックを移さず、機能横断的な `#[path]` 取り込みは禁止します。
- 依存方向の詳細は [責務と依存方向](../../docs/specs/architecture.md) を参照してください。

## Terminal

Terminal の描画は `snowfairy_terminal::TerminalScreen` を直接読む。Desktop UI は
VT/ANSI parser や PTY bytes を持たず、Host が配信した Model の rows、cell attributes、
cursor、mode を GPUI へ変換する。入力も `TerminalInput` の semantic event として
Client から Host へ渡し、key encoding は Host 側が現在の Terminal mode に基づいて行う。

Terminalはターミナルタブを開くと、設定で選んだ既定プロファイルでセッションが自動で始まります。プロファイルの選択は右クリックメニューの例外操作で、標準の流れには出しません。パネル内にセッションのタブ列は持たず、通常は1セッションだけを表示します。複数セッションがあるときはヘッダーの「N セッション」から一覧を開いて切り替えます。右クリックメニューからは、シェルを開く、貼り付け、画面のコピー、Host上の既存端末への接続、終了も行えます。入力・Ctrl+C・矢印は端末に直接送れます。列数と行数はパネルの大きさとフォントから自動で決まり、固定サイズの指定はありません。サイズは共有端末全体へ反映され、終了は確認後に全Clientへ反映されます。ターミナルタブを閉じるか、右クリックメニューの「終了」を選ぶと、そのセッションは終了し、PTYも停止します。会話切替・画面終了、パネルやZoneを閉じる操作はWorkspaceのdetachとして扱い、processを終了しません。前回保存したTerminal IDはworkerから再アタッチし、shellを再実行しません。

既定セルの背景は透明で、テーマの背景が見えます。フォントとサイズは設定の「ターミナル」から変更できます。シェルは Windows では PowerShell / cmd、macOS / Linux では bash / zsh / fish から設定の「新しいターミナル」で既定プロファイルとして選べます。

Terminal Session の所有者は Host であり、Client の切断・パネルの close・Zone の close では終了しない。
PTY を停止するのは、ターミナルタブを閉じる操作と、右クリックメニューの明示的な「終了」の2つで、
どちらも確認後に共有端末全体へ反映する。
表示だけでは resize せず、明示的な resize 操作の結果を全 Client へ反映する。
Scrollback は Host の Model に含まれる履歴を画面の前に描画し、Client 側で VT/ANSI
を再解釈しない。履歴の上限と再同期は Protocol の Snapshot / Delta 契約に従う。

## 共通Tab操作

- TabBar、TabItem、追加PickerはPanel固有の実装にせず、Shellの共通描画・`FeatureRegistry`の`UiContribution`を使う。Featureが独自のTab管理やPickerを持たない。
- `UiContribution`は表示名、アイコン、カテゴリ、初期配置、複数起動方針、配置能力、表示条件、タブの参照方法を宣言する。Pickerは登録情報から表示し、未登録のダミー操作を追加しない。宣言の型は `crates/sf-protocol` が正本で、`FeatureRegistry`（GPUI の実体解決）は `crates/sf-app-shell/src/view/extension_ui` に残す。
- タブの個体を所有する機能は `ViewLifecycle` を実装して `FeatureRegistry` へ登録する。Terminalはこの形で「宣言の供給者」と「個体とSessionの所有者」を兼ね、Shellにターミナル固有の分岐を持たない。`references_external_resource` を宣言したタブは、Session IDを保存値へ持ち、Resourceの開始・接続・終了を所有する機能が行う。
- Tool Pickerはクリックされた`+`の座標をアンカーにし、共通PopupのWindow端補正、外側クリック、Escape、上下キー、Enter、ShellへのFocus復帰を使う。
- HeaderのZone開閉ボタン群は表示設定で隠せるが、ViewメニューとCommand Searchから同じZone Commandを実行できる。個別Panelの非表示はタブとHost Resourceを保持する。
- Headerの左・下・右ボタンはZone全体を開閉し、個別に隠したPanelは再表示しない。Viewメニューには非表示を含む各Panelの開閉を表示し、全列を隠しても個別に復元できる。空Zoneは開閉でき、空Surfaceの共通Pickerから最初のPanelを作成する。

## Panel とTabドラッグ

- 通常のPanel面へのDropは既存PanelへTabを移動する。Tab Drag中のPanel追加先はZoneの成長方向の末端だけとし、上限到達時には候補を表示しない。
- 境界の通常Dragはサイズ変更。最後のTabが移動したPanelは閉じ、Windowの一時的な縮小だけではPanelやResourceを閉じない。
- 同じWindowGroup内のDocumentはWindowHostのDock/Undock経路へ渡す。ToolのWindow間移動は受理しない。

## Workspace の view state 共有

同じ Workspace を開いている別 Client と、開いているタブの構成とアクティブ文書を共有します。契約の正本は [Workspace の view state 共有](../../docs/specs/remote.md#workspace-の-view-state-共有) です。

- Workspace を開くと購読し、snapshot を現在の表示へ適用します。Workspace を閉じたときと終了時は購読を解除し、以後の変更を受け取りません。
- 自分のタブ開閉とアクティブ文書の変更は 150ms の debounce で Host へ送ります。適用した値と同じタブ構成は送り返しません。
- ウィンドウが再びアクティブになったとき（スリープやバックグラウンドから復帰）は snapshot を取り直して再同期します。
- 共有するのはタブ構成と文書の更新状況だけで、パネル寸法・カーソル位置・スクロールは送らず、適用もしません。未保存の文書は共有側で閉じられていてもタブとして残します。
- 既存の Workbench 同期の挙動は変わりません。

## 会話とWorkbench

- 会話はProject配下の作業単位です。左のProject / Conversation一覧から`UiCommand::SelectConversation`を入口に選択し、Command Searchなどの入口が異なっても同じAPIを使います。
- Viewの所属はShared WorkbenchとResource参照として表示上だけ管理し、`ConversationViewState.workbench.bindings`へ保存します。所属変更でHost Resourceの所有権を移動しません。Terminalの参照は接続先の会話へ保存し、再Attachや操作待ちの未確定表示で既存参照を消さない。Host ResourceやSessionの実体は保存しません。
- Agent実行エンジンの再実装はこの共通基盤の対象外である（Task 機能は #443/#444 で削除済み）。

## Layout の責務

Shell の`DockLayout`はZone・Panel・Tabの配置と表示状態を所有します。`ZonePolicy`がMainの常設Panel、Sideの最大3 Panelと成長方向を定め、`PanelLayout`はZone内部の順序と比率を管理します。`DockGeometry`がWindow・Panelの描画と操作に使う矩形を計算します。Zoneの開閉入口は共通Commandを呼びます。Layout 変更時は `crates/sf-app-shell/src/model/layout` の共通 Layout API を先に確認し、詳細な契約は `crates/sf-app-shell` の実装とテストを正本とします。

## Hot Reload の実装境界

起動方法・制約は [開発時の起動](../../docs/dev.md) を参照してください。

- GPUIの共通View dispatchにHot Reload境界を置き、各Entity / AnyViewの通常描画を対象とします。Theme / Syntaxの可変状態はApp Globalで所有します。
- Document / 未保存編集 / Tab / Panel / Terminalの状態維持を意図しています。
- 接続先はDioxus CLIが設定する環境変数から取得し、接続は起動時の1回だけです。実装は `src/wiring/hot_reload.rs` を参照してください。

## Inspector / 診断 UI

Debugの独立Inspectorは既存のHelpメニュー/コマンドから開く。検査APIとの境界は
`src/view/devtools/inspection.rs`、Treeの表示状態とOverlayは同じdevtools内が所有する。
各Root/Detachedから独立して開ける。同じTargetへのOpenは既存Inspectorを使用し、
Target終了時は対応するInspectorだけを解放する。共通Window chromeを使うがタブ配置には含めない。
Tree/Detailsは通常Panelと共通のアイランドで、Refresh/PickはDetails内のヘッダーに置く。
Treeは表示範囲だけをUI化し、Pick/選択の確定時に該当行を表示する。
