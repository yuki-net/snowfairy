# protocol_no_upstream

## What it does

最下層の契約クレート `crates/sf-protocol` と `crates/sf-extension-api` が、上位の
クレート（`sf-host`, `sf-client`, `sf-mcp`, `sf-workspace`, `sf-app`, `sf-ui-kit`,
機能クレート）や `gpui` に依存していないかを、それぞれの `Cargo.toml` で検査する。

## Why

契約クレートは、ホスト・クライアント・外部拡張の全員が読む。ここが上位に依存すると
依存ピラミッドが循環し、外部拡張のビルドに本体の UI やプロセス管理が引き込まれる。
外部拡張へ公開する型は「誰にも依存しない」ことが契約の一部。

## Bad

```toml
# crates/sf-protocol/Cargo.toml
[dependencies]
serde = { version = "1", features = ["derive"] }
sf-host = { path = "../sf-host" }   # ホストの実行型を共有してしまっている
```

## How to fix

- 共有したい型がホスト固有なら、その型を `sf-protocol` 側の抽象（ID・イベント・
  DTO）に置き換え、ホスト側で変換する。
- 外部拡張に公開する契約は `sf-extension-api` に置く。内部通信の型は `sf-protocol`。
- UI 部品が必要なら、その型は `sf-ui-kit` に置き、契約には入れない。
