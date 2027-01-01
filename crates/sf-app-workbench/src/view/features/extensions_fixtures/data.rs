use super::readme::{
    README_AI_COMPLETION, README_TERMINAL_SHELL, README_VIM_KEYMAP, build_readme,
    readme_cattppuccin,
};
use super::{ExtensionEntry, ExtensionKind};

fn owner_of(repository: &str) -> String {
    repository
        .split('/')
        .next()
        .unwrap_or(repository)
        .to_owned()
}

struct Doc {
    kind: ExtensionKind,
    description: &'static str,
    features: &'static [&'static str],
}

const fn doc(
    kind: ExtensionKind,
    description: &'static str,
    features: &'static [&'static str],
) -> Doc {
    Doc {
        kind,
        description,
        features,
    }
}

fn catalog_doc(id: &str) -> Doc {
    use ExtensionKind::*;
    match id {
        "cattppuccin.fleet-theme" => doc(
            Theme,
            "Soothing pastel theme",
            &["Mocha / Latte", "アクセント上書き"],
        ),
        "nord.snowfairy-theme" => doc(
            Theme,
            "Nord の寒色パレット",
            &["ポラールナイト由来", "アクセント 6 色"],
        ),
        "tokyo-night.sf" => doc(
            Theme,
            "夜向けの高コントラストテーマ",
            &["dark のみ", "ANSI 16 色"],
        ),
        "gruvbox.sf" => doc(
            Theme,
            "Gruvbox Material の移植",
            &["dark / light", "diff 色つき"],
        ),
        "yuki-net.sf-ext-language-ja" => doc(
            Language,
            "UI とメッセージの日本語ロケール",
            &["設定の全文翻訳", "通知の翻訳"],
        ),
        "yuki-net.sf-rust-analyzer" => doc(
            Language,
            "rust-analyzer を起動する",
            &["補完と定義ジャンプ", "rustup component を利用"],
        ),
        "sf-python-lsp" => doc(
            Language,
            "Python の補完と型チェック",
            &["pyright 連携", "仮想環境の選択"],
        ),
        "sf-go-tools" => doc(
            Language,
            "Go の整形とテスト実行",
            &["gopls 連携", "保存時に gofmt"],
        ),
        "sf-zig-tools" => doc(
            Language,
            "Zig の補完",
            &["zls 連携", "ビルドステップの実行"],
        ),
        "sf-vim-keymap" => doc(
            Keymap,
            "Vim のキーバインド一式",
            &["ノーマル / 挿入", "`:` コマンド"],
        ),
        "sf-emacs-keymap" => doc(
            Keymap,
            "Emacs のキーバインド一式",
            &["C-x / M-x", "kill-ring"],
        ),
        "sf-sublime-keymap" => doc(Keymap, "Sublime 風の複数カーソル", &["Ctrl+D", "矩形選択"]),
        "sf-helix-keymap" => doc(
            Keymap,
            "Helix の選択ベース操作",
            &["選択してから操作", "space メニュー"],
        ),
        "zhihao.rainbow-brackets" => doc(
            Tooling,
            "括弧を深さごとに色分けする",
            &["6 段まで色分け", "入れ子の強調"],
        ),
        "yuki-net.sf-git-blame" => doc(
            Tooling,
            "行末に最終コミットを出す",
            &["400ms 止めたときだけ描く", "incremental で引く"],
        ),
        "sf-markdown-preview" => doc(
            Tooling,
            "README をその場でプレビュー",
            &["同期スクロール", "表と脚注"],
        ),
        "sf-rest-client" => doc(
            Tooling,
            "HTTP リクエストをファイルから実行",
            &[".http 形式", "環境変数"],
        ),
        "sf-docker" => doc(
            Tooling,
            "Docker コンテナを操作",
            &["一覧と状態", "ログ追従", "compose 連携"],
        ),
        "sf-todo-tree" => doc(
            Tooling,
            "コメント中の TODO を集める",
            &["TODO / FIXME", "ツリー表示"],
        ),
        "sf-spell-check" => doc(
            Tooling,
            "コメントと文書の綴り検査",
            &["辞書の追加", "コードは除外"],
        ),
        "sf-live-pairing" => doc(
            Tooling,
            "同じワークスペースを共有する",
            &["カーソル共有", "読み取り専用モード"],
        ),
        "sf-ai-bridge" => doc(
            Tooling,
            "任意のモデルを補完に繋ぐ",
            &["ローカル優先", "トークン上限"],
        ),
        "sf-test-explorer" => doc(
            Tooling,
            "テストを一覧から実行",
            &["失敗の再実行", "出力の折り畳み"],
        ),
        "sf-database" => doc(
            Tooling,
            "SQL を書いて結果を見る",
            &["接続プロファイル", "CSV 書き出し"],
        ),
        "sf-json-tools" => doc(
            Tooling,
            "JSON の整形とスキーマ検証",
            &["整形", "スキーマ補完"],
        ),
        "sf-regex-lab" => doc(
            Tooling,
            "正規表現をその場で試す",
            &["マッチの強調", "置換プレビュー"],
        ),
        "sf-color-picker" => doc(
            Tooling,
            "色の選択と変換",
            &["hex / rgb 変換", "アクセントへ適用"],
        ),
        _ => doc(Tooling, "", &[]),
    }
}

const CATALOG_ROWS: &[&str] = &[
    "cattppuccin.fleet-theme|Cattppuccin Fleet Theme|cattppuccin/sf-cattppuccin|1.4.0|1240|3180|2026-11-28",
    "nord.snowfairy-theme|Nord for Snowfairy|nord-theme/sf-nord|1.1.2|860|1980|2026-10-15",
    "tokyo-night.sf|Tokyo Night|enkia/sf-tokyo-night|2.0.1|640|1240|2026-12-03",
    "gruvbox.sf|Gruvbox Material|sainnhe/sf-gruvbox|1.3.0|410|760|2026-09-21",
    "yuki-net.sf-ext-language-ja|Japanese Language Pack|yuki-net/sf-ext-language-ja|0.6.0|96|320|2026-12-13",
    "yuki-net.sf-rust-analyzer|Rust Language Support|yuki-net/sf-rust-analyzer|0.9.2|640|1520|2026-12-11",
    "sf-python-lsp|Python Language Support|python-tools/sf-python|1.2.0|380|940|2026-11-02",
    "sf-go-tools|Go Language Support|golang-tools/sf-go|1.0.4|240|610|2026-08-30",
    "sf-zig-tools|Zig Language Support|ziglang-community/sf-zig|0.3.1|130|280|2026-12-06",
    "sf-vim-keymap|Vim Keymap (Marketplace)|idea-vim/sf-vim|3.1.0|1520|4210|2026-12-10",
    "sf-emacs-keymap|Emacs Keymap|emacs-users/sf-emacs|1.0.2|320|700|2026-07-19",
    "sf-sublime-keymap|Sublime Keymap|sublime-fans/sf-sublime|1.1.0|210|460|2026-06-12",
    "sf-helix-keymap|Helix Keymap|helix-editor/sf-helix|0.2.0|90|150|2026-11-25",
    "zhihao.rainbow-brackets|Rainbow Brackets for Fleet|zhihao/rainbow-brackets|2.1.0|212|840|2026-10-02",
    "yuki-net.sf-git-blame|Inline Git Blame|yuki-net/sf-git-blame|0.4.1|96|410|2026-12-01",
    "sf-markdown-preview|Markdown Preview|markdown-tools/sf-markdown|2.3.0|780|1890|2026-12-08",
    "sf-rest-client|REST Client|httpie/sf-rest|1.6.0|690|1620|2026-11-17",
    "sf-docker|Docker Integration|docker-tools/sf-docker|0.8.0|540|1100|2026-12-05",
    "sf-todo-tree|TODO Tree|gruntwork/sf-todo|1.0.0|470|980|2026-09-08",
    "sf-spell-check|Spell Checker|code-spell/sf-spell|1.1.3|350|720|2026-08-14",
    "sf-live-pairing|Live Pairing|pairing/sf-live|0.9.0|1200|2650|2026-12-12",
    "sf-ai-bridge|AI Bridge|ai-tools/sf-ai-bridge|0.5.2|980|2400|2026-12-09",
    "sf-test-explorer|Test Explorer|test-tools/sf-tests|1.4.0|430|860|2026-10-27",
    "sf-database|Database Client|db-tools/sf-db|2.2.0|300|640|2026-07-30",
    "sf-json-tools|JSON Tools|json-tools/sf-json|1.0.1|260|520|2026-06-25",
    "sf-regex-lab|Regex Lab|regex-tools/sf-regex|0.6.0|180|380|2026-05-16",
    "sf-color-picker|Color Picker|color-tools/sf-color|1.0.0|140|290|2026-04-11",
];

fn bundled_entries() -> Vec<ExtensionEntry> {
    vec![
        ExtensionEntry {
            id: "snowfairy.ai-completion".to_owned(),
            name: "AI Completion".to_owned(),
            version: "1.0.0".to_owned(),
            author: "Snowfairy".to_owned(),
            kind: ExtensionKind::Tooling,
            description: "カーソル位置の文脈から補完候補を出す".to_owned(),
            readme: README_AI_COMPLETION.to_owned(),
            bundled: true,
            repository: None,
            stars: 0,
            downloads: 0,
            updated_at: String::new(),
        },
        ExtensionEntry {
            id: "snowfairy.terminal-shell".to_owned(),
            name: "Terminal Shell".to_owned(),
            version: "1.0.0".to_owned(),
            author: "Snowfairy".to_owned(),
            kind: ExtensionKind::Tooling,
            description: "端末のシェル統合とコマンド通知".to_owned(),
            readme: README_TERMINAL_SHELL.to_owned(),
            bundled: true,
            repository: None,
            stars: 0,
            downloads: 0,
            updated_at: String::new(),
        },
        ExtensionEntry {
            id: "snowfairy.vim-keymap".to_owned(),
            name: "Vim Keymap".to_owned(),
            version: "1.2.0".to_owned(),
            author: "Snowfairy".to_owned(),
            kind: ExtensionKind::Keymap,
            description: "エディタを Vim のキーバインドで操作する".to_owned(),
            readme: README_VIM_KEYMAP.to_owned(),
            bundled: true,
            repository: None,
            stars: 0,
            downloads: 0,
            updated_at: String::new(),
        },
        ExtensionEntry {
            id: "snowfairy.workspace-index".to_owned(),
            name: "Workspace Index".to_owned(),
            version: "1.1.0".to_owned(),
            author: "Snowfairy".to_owned(),
            kind: ExtensionKind::Tooling,
            description: "ファイル索引を作って Universal Search を速くする".to_owned(),
            readme: build_readme(
                "snowfairy.workspace-index",
                "Workspace Index",
                "1.1.0",
                "ワークスペースの索引を作り、検索と補完の候補を速く返す同梱拡張です。",
                &[
                    "索引はワークスペース単位",
                    "保存時に差分だけ更新",
                    "`10 万` ファイルまで",
                ],
            ),
            bundled: true,
            repository: None,
            stars: 0,
            downloads: 0,
            updated_at: String::new(),
        },
        ExtensionEntry {
            id: "snowfairy.json-schema".to_owned(),
            name: "JSON Schema".to_owned(),
            version: "0.9.0".to_owned(),
            author: "Snowfairy".to_owned(),
            kind: ExtensionKind::Tooling,
            description: "設定ファイルとスキーマの補完".to_owned(),
            readme: build_readme(
                "snowfairy.json-schema",
                "JSON Schema",
                "0.9.0",
                "JSON の補完と検証をスキーマから行う同梱拡張です。",
                &[
                    "`$schema` を自動で解決",
                    "保存時に検証",
                    "`colors.json` の補完",
                ],
            ),
            bundled: true,
            repository: None,
            stars: 0,
            downloads: 0,
            updated_at: String::new(),
        },
    ]
}

pub(super) fn build_entries() -> Vec<ExtensionEntry> {
    let bundled = bundled_entries();
    let mut entries = bundled.clone();
    let bundled_ids = bundled
        .iter()
        .map(|entry| entry.id.as_str())
        .collect::<Vec<_>>();
    for row in CATALOG_ROWS {
        let parts = row.split('|').collect::<Vec<_>>();
        if parts.len() < 7 {
            continue;
        }
        let id = parts[0];
        if bundled_ids.contains(&id) {
            continue;
        }
        let name = parts[1];
        let repository = parts[2];
        let version = parts[3];
        let stars = parts[4].parse().unwrap_or(0);
        let downloads = parts[5].parse().unwrap_or(0);
        let updated_at = parts[6];
        let doc = catalog_doc(id);
        let readme = if id == "cattppuccin.fleet-theme" {
            readme_cattppuccin()
        } else {
            build_readme(id, name, version, doc.description, doc.features)
        };
        entries.push(ExtensionEntry {
            id: id.to_owned(),
            name: name.to_owned(),
            version: version.to_owned(),
            author: owner_of(repository),
            kind: doc.kind,
            description: doc.description.to_owned(),
            readme,
            bundled: false,
            repository: Some(repository.to_owned()),
            stars,
            downloads,
            updated_at: updated_at.to_owned(),
        });
    }
    entries
}
