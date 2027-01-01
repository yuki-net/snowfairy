pub(super) const README_AI_COMPLETION: &str = "# AI Completion\n\nカーソル位置の文脈から補完候補を出す同梱拡張です。\n\n## 使い方\n\n1. エディタで `Ctrl+Space` を押す\n2. 候補を選んで `Tab` で確定\n\n候補は常にローカルのモデルで作られ、コードは外部に送られません。\n\n```toml\n[completion]\nmax_tokens = 128\n```";

pub(super) const README_TERMINAL_SHELL: &str = "# Terminal Shell\n\n端末のシェル統合を有効にする同梱拡張です。\n\n- 実行中のコマンドをタイトルに出す\n- 終了コードで通知を出す\n- `cd` をワークスペースのツリーに反映する\n\n> 通知は `settings.notification` の設定に従います。";

pub(super) const README_VIM_KEYMAP: &str = "# Vim Keymap\n\nエディタを Vim のキーバインドで操作する同梱拡張です。\n\n## 対応している操作\n\n- ノーマル / インサート / ビジュアル\n- `d` `y` `p` などの基本操作\n- `:` で始まるコマンド";

const PALETTE: &[(&str, &str)] = &[
    ("Rosewater", "#f5e0dc"),
    ("Flamingo", "#f2cdcd"),
    ("Pink", "#f5c2e7"),
    ("Mauve", "#cba6f7"),
    ("Red", "#f38ba8"),
    ("Peach", "#fab387"),
    ("Yellow", "#f9e2af"),
    ("Green", "#a6e3a1"),
    ("Teal", "#94e2d5"),
    ("Sky", "#89dceb"),
    ("Blue", "#89b4fa"),
    ("Lavender", "#b4befe"),
];

pub(super) fn build_readme(
    id: &str,
    name: &str,
    version: &str,
    summary: &str,
    features: &[&str],
) -> String {
    let rows = vec![
        format!("# {name}"),
        String::new(),
        summary.to_owned(),
        String::new(),
        "## 特長".to_owned(),
        String::new(),
        features
            .iter()
            .map(|feature| format!("- {feature}"))
            .collect::<Vec<_>>()
            .join("\n"),
        String::new(),
        "## インストール".to_owned(),
        String::new(),
        "```toml".to_owned(),
        "[extensions]".to_owned(),
        format!("\"{id}\" = \"{version}\""),
        "```".to_owned(),
    ];
    rows.join("\n")
}

pub(super) fn readme_cattppuccin() -> String {
    let mut rows = vec![
        "# Cattppuccin for Snowfairy".to_owned(),
        String::new(),
        "Soothing pastel theme for Snowfairy.".to_owned(),
        String::new(),
        "## Variants".to_owned(),
        String::new(),
        "- `cattppuccin-mocha` (dark)".to_owned(),
        "- `cattppuccin-latte` (light)".to_owned(),
        String::new(),
        "## Install".to_owned(),
        String::new(),
        "```toml".to_owned(),
        "[theme]".to_owned(),
        "id = \"cattppuccin.fleet-theme\"".to_owned(),
        "variant = \"mocha\"".to_owned(),
        "```".to_owned(),
        String::new(),
        "## Settings".to_owned(),
        String::new(),
        "1. 設定 → 外観 → アクセントカラーを開く".to_owned(),
        "2. `Cattppuccin` を選ぶ".to_owned(),
        "3. スウォッチをクリックして即時反映".to_owned(),
        String::new(),
        "## Palette".to_owned(),
        String::new(),
    ];
    for (name, hex) in PALETTE {
        rows.push(format!("- {name} `{hex}`"));
    }
    rows.extend([
        String::new(),
        "## Notes".to_owned(),
        String::new(),
        "> アクセントは 6 スロットすべてに色を渡す必要があります。省略したスロットは組み込み値になります。".to_owned(),
        String::new(),
        "カスタムの配色は `public/colors.json` で上書きできます。詳しくは".to_owned(),
        "[Cattppuccin palette](https://github.com/cattppuccin/cattppuccin) を参照してください。".to_owned(),
        String::new(),
        "## License".to_owned(),
        String::new(),
        "MIT".to_owned(),
    ]);
    rows.join("\n")
}
