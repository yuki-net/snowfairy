# ui_thread_blocking_io

## What it does

`Render` / `RenderOnce` / `Element` の実装にあるメソッド内で、描画中にブロッキング I/O を
呼んでいないかを検査する。`std::fs` / `std::process::Command` / `std::io::stdio` /
`std::thread::sleep` / `std::net::TcpStream::connect` / `block_on` など、描画を止める
呼び出しを解決済みの path で検出する。

## Why

描画は UI thread で走る。ここで同期的な I/O や待機を呼ぶと、フレームが終わるまで入力も
再描画も止まる。I/O は描画の外（非同期タスクやサービス層）で行い、結果だけを状態に
入れてから描画する。

## Bad

```rust
impl Render for Preview {
    fn render(&mut self) -> impl IntoElement {
        // 描画中にファイルを読むと UI thread が止まる。
        let icon = std::fs::read("assets/icon.png").unwrap_or_default();
        img(icon)
    }
}
```

## How to fix

- I/O は起動時・イベント時・非同期タスクへ移し、結果を状態に持たせる。
- 描画中は、既にメモリ上にある値だけを読む。
- どうしても重い処理が要る場合は、別スレッドへ渡し、完了後に状態を更新して `notify` する。
