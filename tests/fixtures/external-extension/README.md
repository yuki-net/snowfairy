# external extension fixture

Snowfairy の内部 crate に依存せず、公開 v1 WIT と `wit-bindgen` で作る最小 component。
本体の CI がビルドし、package 検証（`crates/sf-host-extensions/tests/package/external.rs`）と
`tools/extensions/smoke.py` で読み込む。独立した Cargo workspace にしているのは、外部の
repository と同じ条件でビルドできることを確かめるため。拡張の雛形は `yuki-net/sf-ext-templates` にある。

```sh
rustup target add wasm32-wasip2
cargo build --locked --manifest-path tests/fixtures/external-extension/Cargo.toml --target wasm32-wasip2 --target-dir target/external-extension
```
