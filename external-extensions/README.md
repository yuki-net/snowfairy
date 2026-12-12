# External extensions

製品本体のコードと分離した**外部拡張**の実装・サンプルを置く領域です。Host / sf-protocol の本体はこの領域へ依存せず、拡張の内部実装を所有しません。Desktop / Web の Composition Root は、導入する拡張の Client 実装（Git の `ui/` / `state/`）を組み立てるために参照する場合があります。トップレベルで本体（`crates/sf-*`、`crates/sf-*`、`crates/sf-*`、`crates/sf-protocol`）と外部拡張の境界が分かるようにするため、`external-extensions/` という名前で独立させています（#500）。

## 何を置くか

外部拡張もクレート配置の規則（1 ディレクトリ = 1 クレート、領域の直下 1 階層）に合わせ、`external-extensions/<拡張名>-<役割>/` のフラットなディレクトリに置きます。拡張単位で `git/` のような中間フォルダを作らないため、workspace のメンバーも 1 階層の path で解決できます。

- `git-contract/`（crate `ext-git-contract`）: Git 固有の値・操作・状態 DTO と port。
- `git-adapter/`（crate `ext-git-adapter`）: git CLI 実装とリポジトリ監視。
- `git-native/`（crate `ext-git-native`）: native ABI v1 の実行コードと package 宣言（package id `snowfairy.git`）。
- `git-ui/`（crate `ext-git-ui`）・`git-state/`（crate `ext-git-state`）: Git の Client 実装。
- 日本語言語パック: 別リポジトリ `yuki-net/sf-ext-language-ja`（private）へ移設した（#664）。release workflow が pinned tag を取得して同梱する。
- `examples/`: 外部拡張のサンプル（`external-extension/`、`native-extension/`、`pty-extension/`）。それぞれ独立した Cargo workspace であり、本体の workspace メンバーではない。`native-extension/` だけは公開 native ABI の crate `crates/sf-extension-api` を参照し、他の本体 crate には依存しない。

`crates/sf-host/bundled/` は Host と一緒にコンパイルされる bundled 拡張の宣言であり、この領域の切り離し可能な拡張とは区別します。

## 公開契約の置き場所

拡張ホストと拡張が共有する公開契約は、この領域ではなく `crates/sf-protocol` に置きます。

- WIT と native ABI v1: `crates/sf-extension-api/`
- UI 宣言契約: `crates/sf-protocol/src/extension_ui/`

本体の Host / Client が契約を参照するため、契約を `external-extensions/` の下へ移すと本体から外部拡張領域への依存が生まれ、境界が逆転します。契約は 1 箇所を正本とし、拡張のサンプルは `wit/deps/` に写したコピーが現在の公開契約と一致することを test で確認します。

## package の検証

外部拡張の package 検証は `tools/extensions/` が行います。宣言の source 根は `external-extensions/` と `crates/sf-host/bundled/` です。

```sh
python -m tools.extensions.check
python -m tools.extensions.stage external-extensions crates/sf-host/bundled <output>
```

## 検証

- `cargo test -p ext-git-ui -p ext-git-state -p ext-git-native -p ext-git-adapter`
- `cargo check -p sf-app-web-wasm --target wasm32-unknown-unknown`
- `python -m tools.checks.architecture`
- native / PTY の基盤（ABI・署名・ロック・PTY）は CI の `extensions` route がダミー fixture で検証する。実 git を使う Git 拡張の検証は `git_extensions` route が持つ。
