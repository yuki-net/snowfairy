# 拡張公開契約

`src/`（crate `sf-extension-api`）は同じ target の拡張ホストとネイティブ拡張が共有する ABI v1 の試作。
`snowfairy_extension_v1` の関数表と `abi_version` / `struct_size` を照合し、操作とHost 能力の引数・応答は UTF-8 の JSON とする。入力領域は呼び出し中だけ有効で、
応答領域は確保した側の `release` で解放する。Host の context は不透明な値であり、
拡張は参照しない。互換性を壊す版は別の entry symbol と型を追加する。
package の署名照合・互換性検証は Host が行い、検証済み image だけを独立した拡張ホストへ
渡す。ネイティブコードは ABI だけでは OS アクセスを制限できず、既存の Wasm 実行とは
隔離の性質が異なる。通常導入では署名を必須とし、明示的な開発モードだけ未署名 package を
許可する。

拡張開発者と拡張ホストが共通に使う WIT の正本。`wit/v1` はライフサイクル、
`wit/pty-v1` は汎用 PTY セッションの契約である。PTY を使う package は `requires` に
`snowfairy.process.pty` 1.0.0 を、`capabilities` に `process.pty` 1.0.0 を宣言する。
能力は承認が必要で、現在は Windows Host だけが提供する。拡張固有の Rust 型や Host の
内部参照は境界を越えない。互換性を壊す変更は既存の v1 を書き換えず、別の版を追加する。
PTY の作業ディレクトリは認証済み Workspace からの相対パスとし、Host が実パスへ解決する。
Workspace 外へ出るパスは拒否し、接続情報のないライフサイクル呼び出しでは起動できない。

`wit/process-info-v1` は Host の PTY 種別と既定シェルを返す汎用プロセス契約。
利用には `snowfairy.process.info` 1.0.0 と `process.pty` 能力の宣言・承認が必要。
拡張が管理するユーザーの shell profile はこの契約に含めない。

`wit/dispatch-v1` は拡張への汎用操作の契約で、操作名とデータの意味は個別の契約が定める。
Session と Workspace は Host が認証済み接続から付与し、要求 payload の値は信用しない。
`snowfairy.system.` は Host 専用の操作名であり、クライアントからは呼び出せない。
接続の終了時は `snowfairy.system.session-detached` を通知する。拡張は同じ Session が
保有する入力権限などを解放し、プロセスや永続状態を終了しない。通知の過負荷時は
`snowfairy.system.release-claims` に集約され、全 Session の一時的な所有権を解放する。
どちらも payload は空の JSON オブジェクトで、未対応の拡張は無視してよい。
実行中の署名済み manifest が `snowfairy.extension.dispatch` 1.0.0 を要求する場合に使える。
Workspace 間の拡張状態はまだ分離されていないため、Host 全体の拡張を操作する
`extensions.execute` 権限、または Host 管理権限が必要。Workspace 限定の読み取り権限では呼び出せない。

`snowfairy.extension.views` 1.0.0 は `views.json` による表示宣言であり、設定・翻訳の
`snowfairy.extension.contributions` とは独立して版を持つ。型の正本は
`crates/sf-protocol` の `StaticViews`。ID と command は提供元の名前空間に
属し、title は同じ package の既定言語に存在しなければならない。Host は検証した宣言を
Client に再配布する。Desktop と Web は `content_type` をネイティブ描画器へ接続する。
アイコン配布はまだ実装されていない。

package の `manifest.json` には省略可能な `"bundled": true` がある（#458）。省略時は
`false` で、署名対象に含まれる。Host 同梱の拡張だけがこの宣言を持ち、Host は同梱経路での
導入時に目録へ `bundled` として記録し、`host.extensions.list` の各拡張に `bundled: bool`
（旧 Host は書かないため `false` として読む）として再配布する。Client はストア一覧で
同梱拡張をバッジ表示し、取り外し操作を出さない（取り外し拒否自体は #463）。
field 一覧と読み込み順の正本は `crates/sf-host-extensions-entry/README.md`。

## Extension API v2（`src/v2`）

v1 を置き換えずに並行して使う契約。同じ package が v1 と v2 の両方を宣言できる。
v2 の JSON field は camelCase とする。

**現行の適用範囲**: 既存の拡張ホスト（`crates/sf-host-extension-runtime` の supervisor）は v1 の
handshake だけを扱い、v2 のバイナリは起動しない。v2 の接続は
`crates/sf-host-extension-runtime/src/v2`（#633）が受け、package の起動経路へ接続するのは
段階移行とする。この節は v2 の契約を定めるもので、現行 Host が v2 拡張を起動できる
ことを意味しない。

拡張ホストは拡張プロセスの stdin/stdout を **1 行 1 JSON-RPC 2.0** として読み書きし、
行中に改行を含むメッセージと、JSON でない行は受け付けない（printf の混入を
取りこぼさない）。

- `jsonrpc`: エンベロープ。`id` は null を許さず、応答は `result` と `error` の
  どちらか一方だけを持つ。
- `lifecycle`: `sf.lifecycle.init` で `protocolVersion: "2.0"` を交渉し、応答の
  `capabilities` で `{"sf.target": "1.0"}` のように Capability ごとの版を宣言する
  （2 層の版管理）。Capability 名は本体の予約名前空間 `sf.*` に限り、版は数値の
  `major.minor`（または `major.minor.patch`）。
- `target`: `sf.target.*` の標準実行ターゲット契約。`list` / `create` / `destroy` /
  `status` / `ports` / `exec.*` / `term.*` / `fs.*` / `git.*` と、`output` / `changed` /
  `exited` の通知を持つ。`destroy` と `exec.cancel` は `destructive`。ファイルは base64、
  path は Workspace root からの相対 path とし、絶対 path を載せない。
- `method`: `sf.*` は本体専用、拡張は `<拡張ID>.*` だけを定義できる。拡張が予約
  プレフィックス `sf.` を名乗る宣言は接続時に拒否する。副作用は `read` / `write` /
  `destructive` の 3 種で、`destructive` は Client が実行前に確認を挟む。
- `openrpc`: 上記カタログから OpenRPC 1.2.6 文書を組み立てる。副作用は OpenRPC 標準に
  無いため `x-snowfairy-effect`、通知は `x-snowfairy-notifications` として載せる。
  スキーマは型の隣にリテラルで置き、サンプル payload との突き合わせテストで drift を
  検出する（スキーマ生成用の依存は足さない）。このテストが見るのは **トップレベルの
  property の有無・`required`・`type`** だけで、入れ子の object / array の中身や
  `enum` の値、`minimum` / `maximum` の範囲は見ない。範囲の変更まで検出したい場合は、
  その property を使う代表値を 1 つ足す。

