# ui_no_notify_in_render

## What it does

`Render` / `RenderOnce` / `Element` の実装にあるメソッド内で `notify`（`cx.notify()`）を
呼んでいないかを検査する。メソッド名が `notify` の呼び出しを、HIR の解決結果ではなく
呼び出し式の名前で検出する。

## Why

描画中に `notify` すると、GPUI は次のフレームを予約する。描画のたびに自分自身を
再スケジュールするため、状態が変わらなくても描画がループし、CPU を焼き続ける。
状態の更新と再描画の要求は描画の外（イベントハンドラや非同期処理）で行い、描画は
渡された値を読むだけにする。

## Bad

```rust
impl Render for Preview {
    fn render(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        // 描画中に notify すると次のフレームを予約し、描画がループする。
        cx.notify();
        div().child(self.value)
    }
}
```

## How to fix

- 状態を変えた時点（イベント・非同期結果）で `notify` を呼び、`render` では呼ばない。
- 描画中に導出が必要な値は、事前に計算してフィールドか props に持たせる。
- どうしても描画中に状態を変えたい場合は、`cx.defer` など次のフレームへ処理を送る。
