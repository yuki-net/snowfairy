# sf-host-extension-runtime（拡張の実行）

導入済み拡張を worker・実行ターゲット・PTY へつなぎ、Host の操作へ振り分ける crate。
目録・package・署名は [`sf-host-extensions`](../sf-host-extensions/README.md) が持ち、
この crate はそれを使って拡張を動かす。使うのは `sf-host` だけ。

## 構成

- `extensions/`：`HostExtensions`。目録と package を Host の公開操作と起動時の読み込みへ接続する。
- `dispatch_policy.rs`：manifest の宣言に基づく dispatch の能力判定と path 検査。
- `extension_events.rs`：`ExtensionEventHub` / `ExtensionHostCalls`。拡張プロセスからの broker 呼び出しを受ける。
- `extension_panels/`：v2 拡張の宣言 UI の検証とアクション実行。
- `extension_paths.rs`：path 解決の契約を宣言した package の抽出。
- `extension_pty.rs`：`PtyBroker`。承認済み拡張への PTY 貸出（Windows）。
- `extension_targets/`：実行ターゲットの台帳・選択・振り分け。
- `extension_v2/`：v2 拡張の起動指定の検証と接続。

## 検証

- `cargo test -p sf-host-extension-runtime`：起動時の読み込み、能力判定、ターゲットの振り分け、v2 接続。
