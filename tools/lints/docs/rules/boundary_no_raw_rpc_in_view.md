# boundary_no_raw_rpc_in_view

## What it does

path に `/view/` を含むソースが、wire protocol の API を直接使っていないかを検査する。
解決済みの型 `RequestBody` / `ResponseBody` / `RequestEnvelope` / `ResponseEnvelope` の
使用と、`send_request` / `raw_request` / `dispatch_raw` の呼び出しを検出する。

## Why

view は「渡された値を描く」層で、通信の往復や封筒の組み立ては状態・サービス層の
責務。view が wire の型や RPC を直接持つと、描画の都合で通信の形が決まり、テストも
プロトコル全体を用意する必要になる。状態・サービス層の公開 API を経由させれば、
view は表示に必要な値だけを受け取り、通信の変更が描画へ漏れない。

## Bad

```rust
// crates/sf-files/src/view/list.rs
use sf_protocol::wire::{RequestBody, ResponseEnvelope};

pub fn render(body: RequestBody) -> ResponseEnvelope {
    // view が wire の型と RPC を直接扱っている。
    client.send_request(body)
}
```

## How to fix

- 読み込み・送信は状態・サービス層のメソッド（例: `FilesService::load`）に移す。
- view はサービスが返したドメインの値（一覧・エラー）だけを受け取る。
- wire の型はサービス層の内側に閉じ込め、view の props には出さない。
