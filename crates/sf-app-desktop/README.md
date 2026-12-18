# Desktop

Rust/GPUI による Desktop Client の起動・更新・Host 接続の実装領域です。現在のファイル配置や Entity 分割はプロトタイプであり、今後の設計変更を妨げる規則ではありません。

Desktop と Web が共有する画面（Feature 画面・Tab / Panel / Layout）は [Workbench](../sf-app-workbench/README.md) が持ちます。

## 役割と理由

- 起動引数・Host 接続・状態の保存先を Composition Root に集め、共有 UI から Host や保存先を直接触らせない。
- 非同期の結果は、対象の状態や世代を確かめてから適用する。古い結果による画面の巻き戻りを防ぐためです。
- GPUI固有の型やEventをバックエンドの共通契約へ漏らさない。

必要な境界は状態の所有者やライフサイクルで判断し、行数のためだけのEntity・ファイル分割をしません。

## ディレクトリの責務

- `crates/sf-app-desktop/`（crate `sf-app-desktop`）は Desktop の起動・終了と依存注入を行う Composition Root。Backend の具体実装を組み立てるのはここに限定します。ネイティブ window の起動 entry は `src/desktop.rs` が持ち、`sf_app_workbench::ui` の初期化 API をイベントループから呼びます。
- `../sf-app-launcher/` は起動時に staging 済みの更新を適用してから本体を起動します。manifest の取得・download・更新の同意画面は持ちません（[配布と更新の内部契約](../../docs/specs/release.md)）。
  - library として検証・staging・適用を公開し、Desktop 本体（`crates/sf-app-desktop/`）の更新処理と同じ規則を使います。manifest の取得と download は `crates/sf-app-desktop/` が行うため、launcher の実行ファイルは network をリンクしません。
- `../../crates/sf-app-core/src/state/` は Host の表示 cache・Client 操作・復元用表示状態を所有し、GPUI や具体的な OS 実装には依存しません。
- `src/persistence/` は Desktop の Conversation・Window 表示状態・設定を保存します。Backend の実行資源を復元・再起動する責務は持ちません。
- `src/window_platform.rs` は Desktop のネイティブ window 操作（画面座標・ウィンドウ配置・drag preview）を実装し、共通 shell の `platform::NativeWindowAdapter` として起動時に登録します。共通 Shell は製品の window 操作で OS API を直接参照しません（debug の Inspector / native smoke は `sf-app-workbench` の cfg 付き module に残ります）。
- Local Host は Web 等の端末 credential と失効状態を Host の状態ディレクトリに保存します。Desktop bootstrap 用の credential は起動ごとに生成し、端末用の保存対象から除きます。
- `../../crates/sf-app-shell/` は Window・Panel・Tab・Layout、`../../crates/sf-app-workbench/src/view/features/` は個別機能の表示・入力・描画を担当します。
- 会話の選択・Primary/Sub・文書とPanelの復元参照はDesktopの保存状態です。既存のConversation IDを復元キーに再利用します。切替ではHostの文書・PTY・CLIを終了しません。Worktreeの作成・カスタマイズはGit操作として扱います。
- Project / Conversationの保存状態が壊れている場合はエラーを表示して書き戻しを拒否します。従来の会話はrootごとのProjectへ移行し、Project未所属の下書きはProject外の復元項目として残します。
- UI に Backend の正規状態や実行ロジックを移さず、機能横断的な `#[path]` 取り込みは禁止します。
- 依存方向の詳細は [責務と依存方向](../../docs/specs/architecture.md) を参照してください。

- 更新の適用は `../sf-app-launcher/` が行います。起動時に `staging/<version>/` の検証済み package を `versions/<version>/` へ入れ、`current.json` を進めてから本体を起動します。失敗しても起動を止めず、`current.json` の version で立ち上げます。`breaking: true` の適用（data 世代の切替）は同意を伴うためアプリ側の範囲です。
- `../sf-app-launcher/` は GPUI を読み込まず、署名検証・zip 展開・pointer の読み書きだけを持ちます。更新の検出・download・更新モードの設定を launcher に足さないでください（launcher 自身の更新は手動になるため）。
- 信頼済み公開鍵は `tools/release/trusted-keys.json` を build 時に埋め込みます。鍵の追加・失効は launcher の再配布を伴います。
- 更新の検出・download・検証・staging は `src/updater.rs` が行い、状態だけを UI へ流します。軸A は次回起動で無言適用し、軸B は同意画面を出してから新しい data 世代を並置します。失敗しても起動・編集・接続を止めません。

## 開発コマンド

起動手順・ポート・保存先・Hot Reload の起動方法は [開発時の起動](../../docs/dev.md) を参照してください。

Desktop と Web の Terminal は本体機能で、Host の `TerminalService` と `sf-app-workbench` の Terminal 画面を
そのまま使う。外部拡張ではないため、導入も有効化も要らない。表示宣言（View ID・content type・
見出し）は `crates/sf-app-workbench/src/view/features/terminal` が持ち、アプリはその定数を参照する。

`.run` の入口は `Run Host`（Host）・`Run Desktop`（Desktop）・`Run Web`（ページ配信）の3つです。`Run Desktop (Hot Reload)` は `Run Desktop` の起動方法だけを変えたものです。Desktop と Web は同じ Host に同時に繋げます。`Run Desktop` は Host を起動しないため、「1つだけ起動して Local Host も自動」の経路は `cargo dev` です。`cargo dev` も `Run Desktop` も Desktop と Host の両方をビルドするため、2段階ビルドはありません。Snowfairy 内で作成した worktree の Terminal からも、その worktree ルートで同じコマンドを実行できます。単体の回帰テストは `cargo test -p <package> <filter>` で実行します。

WindowsのRustRoverでは `Run Host` と `Run Desktop`、`Run Desktop (Hot Reload)` のRun Configurationを使用できます。Run用のビルド先は `target/dev-build/` に分け、実行中の通常開発用binaryと競合しないようにします。Runごとに `target/dev-sessions/` に状態とbinaryを分け、WindowsのJob ObjectでそのRunが起動したprocessを管理します。StopはそのRunが起動したprocessを終了し、既存Hostへの接続や別Runには影響しません。`Run Host` は自分で Host を止めるまで動き続けます。Desktop の設定は `--state-directory target/dev-desktop/state` を共有するため Run を跨いで残り、同じ state を同時に使うと設定とレイアウトは後勝ち、会話は保存時に競合を検出します。残ったsessionのLocal Hostは、Desktopを終了後、ログの `Desktop session:` に表示された名前を指定して `powershell -NoProfile -File tools/stop_dev_host.ps1 -Session <session名>` で停止できます。`--local-host-directory <directory>` を指定してそのRunがHostを起動した場合は、同じdirectoryを `-Session <session名> -LocalHostDirectory <directory>` に指定します。Hostを停止するとDocument・Terminalの実行状態は失われます。

Web をブラウザーから使う手順は [開発時の起動](../../docs/dev.md) を参照してください。

Web ページは Host とは別プロセスの `snowfairy-web` が配信します。開発ランチャーはページサーバーを Host の session には配置せず、`Run Web`（`snowfairy-web --listen 127.0.0.1:4747 --dist web/dist`）で単独起動します。Desktop の設定の「この Host 接続」では接続先を選んで招待リンクのコピーと端末の失効を行います。ページ URL は設定値としても発行する URL にも持たず、Host も知りません。Web の利用前に `web` で `npm run build` が必要です。

`cargo dev` は `target/debug/` のbinaryを使い、開発用の設定・会話・復元状態・Host接続情報を `target/dev-state/` に保存します。他のworktreeや通常起動の保存先とは共有しません。アプリとHostの処理は通常版と同じで、起動引数だけが異なります。明示的に同じファイルやRemote Hostを開いた場合、その実体の共有まで防ぐ仕組みではありません。新しい保存先に既存の個人設定を自動コピーしません。

生成物と開発用状態はGit管理外の `target/` 内に置くため、worktreeのディレクトリ削除と一緒に消えます。`cargo clean`でも開発用状態ごと削除されるため、残したいファイルは先に保存してください。worktree削除前に起動中のプロセスを終了し、復元用の下書きも必要なら保存します。以前の `target/run/` は自動移動・削除しません。不要なら停止後に削除できます。Cargoのダウンロードキャッシュはユーザー共通で再利用します。

`snowfairy.exe`（Desktop）と `snowfairy-host.exe`（Host）は明確に分離されています。Local Workspaceを開くと `snowfairy-host.exe` がlazy startされ、loopback QUICで接続します。Remote接続のみではLocal Hostは起動しません。Desktopを終了してもLocal Hostは製品仕様どおり存続し、Host上の未保存Document・Terminalは残ります。IDEの強制停止では未保存状態の確定を保証しないため、編集がある場合は先に保存して画面を閉じてください。Windowsで残ったHostを明示停止する場合は、画面と作業プロセスを終了してから、`cargo dev` のHostには引数なしの `powershell -NoProfile -File tools/stop_dev_host.ps1`、それ以外で残ったHostには上記の `-Session <session名>` 付きコマンドを使います。`Run Host` はRustRoverのStopまたはコンソールの `quit` で停止します。この操作でHost上の実行状態は失われますが、他のworktreeのexeは停止しません。

コミット時のhookはRustのfmtとworkspace全体の`cargo check`で、変更関連のテストは手元で実行します。全体の合否は `.github/workflows/ci.yml` のCIで確認します。Rustの検証内容は `tools/check.py` をCIとローカルで共有し、既存の対象・警告の扱いを維持しています。実画面の確認はCIとは別に行います。

## Hot Reload（Windows 開発用）

起動方法・制約は [開発時の起動](../../docs/dev.md) を参照してください。共有 UI 側の実装境界は [Workbench](../sf-app-workbench/README.md#hot-reload-の実装境界) を参照してください。

## Host接続

通常起動は独立したLocal HostへQUICで接続します。「ファイル → Hostに接続…」は保存済みprofileを選び、新しい接続画面を開きます。既存画面の未保存編集は保持します。起動時は招待リンクを受け取る `--open-invite <url>` と、保存済みprofileを開く `--host <file>`、検証用に状態を分離する `--state-directory <directory>` を使用できます。`--host` は環境変数 `SNOWFAIRY_HOST_FILE` でも指定でき、`--host` を優先します。どれも無ければ独立した Local Host を自動起動します。

既定の保存先を変更した環境でも、旧保存先にだけdraft・会話・設定がある場合は元の場所を継続使用します。新旧両方に状態がある場合は新しい保存先を使用し、旧保存先を標準エラーへ通知します。自動で混合・上書きせず、必要な保存先は `--state-directory` で選択できます。

Remoteのファイル操作はHostのWorkspaceを使用し、Client上に同じsource folderを必要としません。接続先ごとに画面状態を保存します。Remote向けの検索は未接続です。招待の発行・期限・保護方法は [Host](../../crates/sf-host/README.md) を参照してください。

Remoteの「Open」「Save As」と未保存文書の保存は、Workspaceからの相対pathを入力します。保存先が競合すると変更を保持したまま拒否します。ファイルの通常保存はCtrl+S、名前を付けて保存はCtrl+Shift+Sです。

## Window の所有と検証

Root ごとに WindowGroup を作り、Detached は元の Client worker と Document を共有する。Shell の共通描画を使い、Focus・Active Tab・scroll は Window ごとに持つ。Tool の実行資源を複製して移動することはない。終了・移動の契約は `crates/sf-app-shell` の WindowGroup 実装とテストを正本とする。

Windows では `cargo build -p sf-app-desktop` 後に `./tools/test_window_host.ps1` で隔離した Native Window のスモーク検証を実行できる。Release は `-Binary <target/release/snowfairy.exe>` を指定する。テストは一時 Workspace のみを編集し、利用者の設定は使用しない。

Debug の独立Inspectorは既存のHelpメニュー/コマンドから開く。実装は [Workbench の Inspector / 診断 UI](../sf-app-workbench/README.md#inspector--診断-ui) を参照してください。

`./tools/test_inspector.ps1 -Binary <target/debug/snowfairy.exe>`で隔離したNative Windowの開閉・再開、
Tree選択・Hover・Detailsと通常時/表示時/Pick中のCPU・メモリ・CPU描画時間を採取する。
短時間の環境依存サンプルであり、GPU時間・複数モニターの実操作・継続性能は別途確認する。

Document タブは ↗ / ↩ ボタンで取り外し・Root へ再ドックできる。Windows ではタブを Window 外で離すと取り外し、同じグループの別 Window の Panel 上で離すと再ドックする。Escape で取り消す。移動で空になった子 Window は手動で閉じる。Tool の Window 間移動と、再起動後の Window 配置復元は未対応。
