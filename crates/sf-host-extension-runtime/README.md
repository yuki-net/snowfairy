# 拡張ホスト実行

Wasm component のライフサイクルを隔離した拡張ホストプロセスで実行するための基盤。
`crates/sf-extension-api/wit/v1` の `activate` と `deactivate` を使う。
Host は署名と互換性を検証した component を別プロセスに渡し、終了時は一度だけ再起動する。
JSON 行の双方向 call/reply は呼出 ID と現在実行中の拡張 ID を照合し、Host の参照を渡さない。
Windows Host は承認された拡張に PTY v1 を提供する。未承認の呼び出しは拒否し、
承認の取り消し・拡張ホストの停止時にはその拡張の PTY を回収する。Windows では
通常のプロセス生成による子孫を Job で管理する。ほかの OS は PTY 能力をまだ提供しない。
承認の設定画面と、作業中のリソースを終了確認へつなぐ処理は未完成である。

native ABI の読み込みは試作段階。Windows x86_64 では、信頼済み鍵で署名され
`snowfairy.extension.native-abi` v1、ライフサイクル v1、dispatch v1 を要求する package の
`native/windows-x86_64.dll` を起動時に検証し、別プロセスへ渡す。未署名の開発用 package は
native コードを実行できない。他の OS・アーキテクチャは未対応。
この経路を使う最初の拡張は git 拡張（`external-extensions/git-native/`、id `snowfairy.git`。#446 part 3）。
Windows では検証済み bytes を一時 file に固定・再照合し、依存 DLL は system32 から探す。
これは native コードの OS 操作を制限する sandbox ではなく、実行コードの信頼判断は呼び出し側が担う。
信頼済み鍵への追加は、その鍵の native 拡張に現在のユーザー権限でのコード実行を許可する。

`python -m tools.extensions.smoke_pty` は独立 workspace の Wasm component をビルドし、
模擬 Host を使って IPC と拒否の両方を検証する。`wasm32-wasip2` target が必要。

## Extension API v2（`src/v2`、#633）

v1 の拡張ホスト（Wasm component / native ABI）とは独立した経路。v2 拡張のバイナリを
直接 spawn し、stdin/stdout を **1 行 1 JSON-RPC 2.0** として話す。v1 の経路は変更しない。

- 接続時に `sf.lifecycle.init` で `protocolVersion` を交渉し、`capabilities`（機能ごとの版）と
  独自メソッドの宣言を受け取る。宣言された独自メソッドが予約プレフィックス `sf.*` を
  名乗る場合、起動前に確定した ID と違う ID を返した場合は接続しない。
- Host → 拡張は `sf.*`（標準契約の実装）と `<拡張Id>.*`（独自メソッド）へ送れる。
  拡張 → Host は `sf.*` にだけ応答する（拡張が自分のメソッドを Host 経由で呼び直す
  経路は作らない）。JSON でない行・行中の改行・未知の id への応答は契約違反として落とす。
- 呼び出しは同期で、待っている間に届いた呼び出しと通知を同じ loop で片付ける。通知は
  接続ごとに `MAX_PENDING_NOTIFICATIONS` 件まで保持し、超えた分は古いものから捨てる。

### 配置とマニフェスト

package 形式は v1 と同じ `.snowfairy`（`manifest.json` + `files`）を再利用する。拡張の
実行バイナリは `files` に宣言し、署名・互換性・配置の検証は `crates/sf-host-extensions-entry` の
既存経路が担う。v2 ランタイムは「検証済み image の絶対 path」と拡張 ID だけを受け取り、
目録や配置を自分で持たない（マニフェスト形式を二重に作らない）。

### 子孫の回収

`crates/sf-host-local-process` は Host 全体の resource 表示用レジストリで、root の登録・sysinfo に
よるサンプリング・履歴保持を伴う。v2 拡張は spawn 直後に確実に回収したいので登録せず、
OS のまとめ役に任せる。Windows は Job Object（`KILL_ON_JOB_CLOSE`）、それ以外は
`process_group(0)` で作ったプロセスグループを `killpg` で落とす。「PID を再解決せず、
登録時に取得した OS の対象へ終了をかける」という原則は `crates/sf-host-local-process` と同じ。
Job Object への割り当ては spawn 直後に行うため、割り当て前に拡張が作った子孫は job の外に
出る（`std::process::Command` が作成を停止状態にできない制約）。また Host 自身が入れ子を
許さない job に属する環境では割り当てに失敗するため、その場合は直接の子だけを終了する。

`tests/v2.rs` はダミー拡張（`src/bin/v2-echo-extension/main.rs`）を実プロセスで起動し、
交渉・双方向呼び出し・通知・異常終了・子孫回収を検証する。

