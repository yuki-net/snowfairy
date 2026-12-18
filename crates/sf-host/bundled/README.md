# Bundled packages

Host と一緒に配る同梱 package（バンドル拡張）の宣言を置く領域です。`<name>/extension.toml` に
`bundled = true` を持つ manifest と、`extension.json` / `views.json` / `contributions.json` などの
宣言を置きます（#462）。宣言スキーマと登録経路は切り離し可能な拡張と同じで、違うのは実行場所と
取り外しができない点だけです（[拡張・Git・Terminal・パネル UI の境界](../../../docs/specs/extension-boundary.md)）。

現在この領域に置かれた同梱 package はありません。Terminal は本体機能であり、表示宣言も
`crates/sf-app-workbench/src/view/features/terminal` が持つためです（#720）。
