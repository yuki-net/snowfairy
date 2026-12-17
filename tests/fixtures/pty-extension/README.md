# pty extension fixture

PTY の WIT と、拡張ワーカーとの双方向 IPC を検証する最小 component。本体の CI がビルドし、
`tools/extensions/smoke_pty.py` と `crates/sf-host-extension-runtime` のテストで読み込む。
`expect-denied` feature を付けると、PTY の権限が拒否される側を検証する。

```sh
cargo build --locked --manifest-path tests/fixtures/pty-extension/Cargo.toml --target wasm32-wasip2 --target-dir target/pty-extension
```
