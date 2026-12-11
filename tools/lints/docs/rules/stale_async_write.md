# stale_async_write

## What it does

`async fn` / async block / async closure の中で、`await` の結果を世代・通し番号で確認
せずに `self.<field>` へ書き戻していないかを検査する。ガード（`token` / `generation` /
`epoch` / `sequence` / `applies` を含む条件）が `await` の後ろに無い書き込みを検出する。

## Why

非同期処理は複数世代が並行して走る。古いリクエストの結果を、新しい状態の上へそのまま
書くと、ユーザーが見ている値が巻き戻る。結果を適用してよいかを、開始時の世代と現在の
世代の比較で判定してから書き込む。

## Bad

```rust
async fn refresh(&mut self) {
    let reply = Self::fetch(self.request).await;
    // 待っている間に別の要求が始まっていても、古い結果で上書きする。
    self.value = reply;
}
```

## How to fix

- `await` の前に世代・通し番号を控え、`await` の後に現在値と比較する。
- 変わっていたら結果を捨てて return する。
- 破棄済みリソースへの書き込みは、ガードではなく所有権（ID・ハンドル）で防ぐ。
