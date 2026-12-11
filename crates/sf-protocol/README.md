# sf-protocol

Client と Host の双方が利用する型・通信契約・画面モデルを置く crate です。通信の実装や
OS 固有の処理は置きません。

- ルート（`app_identity` / `document` / `workspace` / `workbench` / `settings` /
  `terminal` など）: 通信・画面・OS に依存しない値、ドメイン規則、抽象 Port。
  状態の所有者や実行ロジックをここに増やさない。Terminal の値と `TerminalBackend` port は
  `terminal` が正本。
- `wire/`: Request・Response・Event、Revision、Capability などの公開契約と、接続識別子・
  host 接続情報などの transport 固有 DTO。OS パスや UI 状態をそのまま公開しない。
  JSON 表現は `wire/tests` の fixture で固定する。
- `terminal_renderer/`: Host と Client が共有する画面モデル。PTY bytes を画面へ反映する
  ネイティブエンジンと、wasm でもビルドできる portable エンジンを cfg で分ける。
  vt100 / wezterm への依存はこの crate の中だけに閉じる。

`extension_ui` は拡張が公開する UI 宣言の型の正本で、GPUI の View 生成や配置の解決は
持ちません。拡張ホストと拡張が共有する native ABI と WIT の契約は独立 crate
[`sf-extension-api`](../sf-extension-api/README.md) が持ちます。

具体実装は原則 Host または Client 側で持ち、共通コードへ GPUI・外部プロセス・
ネイティブダイアログの依存を持ち込まないでください。拡張として自己完結させる機能の契約は
`external-extensions/<機能>-contract/` に置きます。

配置と依存方向は [責務と依存方向](../../docs/specs/architecture.md) を参照してください。
