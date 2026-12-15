# MCP ゲートウェイの設計

Host を外部 AI エージェント（Claude Code / Codex など）向けの MCP サーバーにするときの、登録表・公開範囲・接続方式の判断をする人が読む文書。**登録表（`crates/sf-mcp`）だけが実装済み**で、拡張の公開宣言・接続方式・core ツールは未実装の設計案である。実装するときに採用分だけを残し、不要な記述は削除する。

## 前提と範囲

- 利用者は外部エージェント。Snowfairy 内蔵のエージェント（将来の `agents` 拡張）が MCP で内部へアクセスするかは未定で、この設計は前提にしない。登録表を Host 内の 1 箇所に置くので、後から同じ表を使える。
- 登録表の 1 列に 3 種類の枠を並べる。
  - `Builtin`: 本体機能（core）を公開する枠。
  - `Extension`: v2 拡張が**明示した**メソッドだけを公開する枠。
  - `Endpoint`: 既存の MCP サーバー（stdio / HTTP）を指すだけの枠。Host が中継する。
- 旧 `sf-mcp` は in-process の `McpProvider` trait で登録する形で、別プロセスの v2 拡張は実装できなかった。データ駆動の登録表へ置き換え済み（`crates/sf-mcp`）。Host からの利用はまだない。

## 登録表

```
McpServerEntry { id, title, enabled, source }
McpSource: Builtin | Extension { extension_id } | Endpoint(Stdio | Http)
McpTool { name, title, description, input_schema, output_schema?, annotations }
```

- サーバー ID: `core`（本体）、`<拡張 ID>`（拡張）、`user.<名前>`（指すだけの枠）。拡張 ID の規則は `MethodScope::extension`（`sf-ext-sdk`）と同じで、`user.` と `sf` は拡張 ID に使えない。
- 公開名は `<server>__<tool>` を `[A-Za-z0-9_-]`・64 文字以内へ写す（`.` は `_`）。写像の衝突は登録時エラー。正規化は登録表だけが持つ。
- annotations: `read` → `readOnlyHint`、`destructive` → `destructiveHint`。外部へ繋がる枠は `openWorldHint`。
- 指すだけの枠は無効で登録し、登録後に `set_enabled` で有効にする（有効で登録するとエラー）。
- crate の形は `model`（値・規則・公開名）と `service`（登録表）。UI にも Host の実行基盤にも依存しない。

## 拡張の公開範囲

`sf-ext-sdk` の `MethodSpec` に省略可能な `mcp`（`title` / `description`）を足した（`yuki-net/sf-ext-sdk` の同名ブランチ。本体はタグ固定のため、タグを上げてから取り込む）。`mcp` を宣言したメソッドだけがツールになり、UI 用の内部メソッドは漏れない。`sf.*` には付けない。OpenRPC には `x-snowfairy-mcp` として載せる。契約の正本は `yuki-net/sf-ext-sdk` で、SDK を先に変えてタグを上げる。

## 接続方式

- 最初は stdio ブリッジ。`sf-host` のサブコマンドとして起動し、稼働中の Host へローカル認証チャネルで繋ぐ。新しい実行物は作らない。
- Snowfairy の Terminal から起動するエージェントには、Workspace に束縛された短命 token を環境変数で渡す。Session と Workspace は Host が認証済み接続から付与し、要求の値は信用しない（dispatch と同じ規則）。
- Streamable HTTP は後段。リモートへ出すなら MCP の OAuth 認可と [認証とセッション](auth.md) の対応付けが先に要る。

## 制約と懸念

1. `destructive` は annotations がヒントにすぎないため Host が強制する。確認手段（Client UI か elicitation）が無ければ拒否する。
2. 認可は dispatch と同じ権限（`extensions.execute` か Host 管理権限）を要求する。token は Terminal の子プロセス全体から見えるので、短命・Workspace 束縛・取り消し可能にする。
3. 指すだけの枠の設定は Host 管理権限の操作。保存先は `Host` / `ProjectLocal` で、`ProjectShared` には置かない（リポジトリ経由で任意コマンドが走るため）。秘密値は credential 参照で持つ。既定は無効。
4. ツール結果にエージェントへの指示が混ざり得る。Host では防げないため、外部へ繋がる枠の annotations を正しく付け、サーバー単位で有効・無効を切り替えられるようにする。
5. R6（Host は拡張固有の知識を持たない）を守る。Host は拡張の宣言を写すだけにし、core の `target` ツールも `sf.target.*` 標準契約だけを使う。

## 未決事項

- core の初期ツールの一覧（候補: workspace 情報、エディターで開く・差分表示、Terminal の一覧と出力、`sf.target.*`）。
- MCP 仕様の版と、Rust SDK を使うか最小実装にするか。
- destructive 確認の Client UI。
- 指すだけの枠の設定スキーマ（`settings.md` のスコープに合わせる）。
