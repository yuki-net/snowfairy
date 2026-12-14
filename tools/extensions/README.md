# 拡張 package の作成

拡張の開発者が `.sfext`（中身は zip）を作成するためのコマンド。ソースは Snowfairy の workspace の外に置ける。
作者が書く `extension.toml` は入力用であり、署名済み package に入る `extension.toml` とは別である。

```toml
id = "dev.example.hello"
version = "0.1.0"
name = "Hello"

[requires]
extension = "1.0.0"
```

`requires` のキーは `snowfairy.` を省いた契約名、値は semver の版の条件（`1.0.0` は `^1.0.0`）です。
同梱する file は列挙しません。エントリポイント（`extension.wasm`）と `localizations` の `path`、
`assets` に書いた任意アセット、`native/` の下の file を package が自動で集めます。

```sh
python -m tools.extensions.package <source-directory> <output.sfext> --development
python -m tools.extensions.package <source-directory> <output.sfext> --seed-file <private-seed-file> --key-id <publisher-id>
```

開発 package は未署名で、明示的な開発モードの Host にのみ導入できる。署名には 32 byte の
Ed25519 seed を file から読む。秘密鍵を repository や package に含めない。署名済み package の
発行者公開鍵は Host 管理者が信頼鍵一覧へ明示的に追加する。読み込み時の厳密な manifest・
署名・ハッシュ・互換性の検証は Host が行う。

同梱拡張は source 根（`external-extensions/` と `crates/sf-host/bundled/`。バンドル拡張の宣言は #462 で
Host 側の `crates/sf-host/bundled/` へ集約）の `<name>/extension.toml` の存在で自動発見し、
repository check で package 作成を検証する。まだ package 化していない既存のディレクトリは対象にしない。

実行コードを持つ拡張は `<name>/component/extension.toml`（wasm component）または
`<name>/extension.toml`（native 実行コード）に定義を置き、`<name>/native-build.json`
（`{"manifest": "Cargo.toml"}`）を添えると win32/amd64 で cdylib を
`native/windows-x86_64.dll` としてビルドし、`snowfairy.extension.native-abi` 契約を
requires へ追加する。`native-build.json` を持つ拡張は native-only で、image をビルド
できない platform では staging を skip する。

リリース時は `python -m tools.extensions.bundle <staging 済み入力> <同梱先>` で発見した拡張を
リリース署名鍵で署名する。署名鍵はリリース処理と同じ `LAPIS_RELEASE_SIGNING_KEY` の
ファイルから読み、配布物には含めない。Host は通常の外部拡張と同じ検証を通して初回導入する。

`extension.toml` に `[[capabilities]]`: [{"id": "process.pty", "version": "1.0.0"}]`
を追加すると schema 2 の署名対象として記録する。能力は申請だけでは使えず、Host の
承認が必要。現在、承認操作と実行時の能力付与は未接続。

`extension.toml` に `bundled = true` を追加すると、署名対象の `manifest.json` に
`bundled = true` が記録される（#458）。値は `true` だけを受理し、省略時は `false`。
Host は同梱経路での導入時だけこの宣言を目録へ反映し、ストア一覧でバッジ表示する。
現在この経路で同梱する拡張は無い（Terminal は #720 で本体機能へ移した）。バンドル拡張を足すときは `crates/sf-host/bundled/<name>/extension.toml` に `bundled = true` を置く（#462）。
