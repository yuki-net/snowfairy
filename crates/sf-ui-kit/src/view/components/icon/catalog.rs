pub(super) struct IconAsset {
    pub(super) path: &'static str,
    pub(super) bytes: &'static [u8],
}

macro_rules! define_icons {
    ($( $name:ident => ($path:literal, $bytes:expr) ),+ $(,)?) => {
        ///
        /// 拡張機能やテーマから提供される動的なアイコンは `crate::model::icons` が扱う。
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum IconName {
            $( $name, )+
        }

        impl IconName {
            pub(super) const ALL: &[Self] = &[$( Self::$name, )+];

            pub(super) const fn asset(self) -> IconAsset {
                match self {
                    $( Self::$name => IconAsset { path: $path, bytes: $bytes }, )+
                }
            }
        }
    };
}

// 固定アイコンを追加するときは、SVGファイルを置き、この一覧へ1行追加する。
define_icons! {
    Terminal => ("icons/terminal.svg", include_bytes!("../../../../assets/icons/terminal.svg")),
    Files => ("icons/files.svg", include_bytes!("../../../../assets/icons/files.svg")),
    Git => ("icons/git.svg", include_bytes!("../../../../assets/icons/git.svg")),
    Message => ("icons/message.svg", include_bytes!("../../../../assets/icons/message.svg")),
    History => ("icons/history.svg", include_bytes!("../../../../assets/icons/history.svg")),
    Preview => ("icons/preview.svg", include_bytes!("../../../../assets/icons/preview.svg")),
    Problems => ("icons/problems.svg", include_bytes!("../../../../assets/icons/problems.svg")),
    Menu => ("icons/menu.svg", include_bytes!("../../../../assets/icons/menu.svg")),
    Search => ("icons/search.svg", include_bytes!("../../../../assets/icons/search.svg")),
    Bell => ("icons/bell.svg", include_bytes!("../../../../assets/icons/bell.svg")),
    Close => ("icons/close.svg", include_bytes!("../../../../assets/icons/close.svg")),
    Minus => ("icons/minus.svg", include_bytes!("../../../../assets/icons/minus.svg")),
    Square => ("icons/square.svg", include_bytes!("../../../../assets/icons/square.svg")),
    X => ("icons/x.svg", include_bytes!("../../../../assets/icons/x.svg")),
    PanelLeft => ("icons/panel-left.svg", include_bytes!("../../../../assets/icons/panel-left.svg")),
    PanelLeftDashed => ("icons/panel-left-dashed.svg", include_bytes!("../../../../assets/icons/panel-left-dashed.svg")),
    Keyboard => ("icons/keyboard.svg", include_bytes!("../../../../assets/icons/keyboard.svg")),
    ChevronRight => ("icons/chevron-right.svg", include_bytes!("../../../../assets/icons/chevron-right.svg")),
    ChevronDown => ("icons/chevron-down.svg", include_bytes!("../../../../assets/icons/chevron-down.svg")),
    ChevronUp => ("icons/chevron-up.svg", include_bytes!("../../../../assets/icons/chevron-up.svg")),
    Info => ("icons/info.svg", include_bytes!("../../../../assets/icons/info.svg")),
    Check => ("icons/check.svg", include_bytes!("../../../../assets/icons/check.svg")),
    Pencil => ("icons/pencil.svg", include_bytes!("../../../../assets/icons/pencil.svg")),
    HelpCircle => ("icons/help-circle.svg", include_bytes!("../../../../assets/icons/help-circle.svg")),
    Save => ("icons/save.svg", include_bytes!("../../../../assets/icons/save.svg")),
    FilePlus => ("icons/file-plus.svg", include_bytes!("../../../../assets/icons/file-plus.svg")),
    FolderPlus => ("icons/folder-plus.svg", include_bytes!("../../../../assets/icons/folder-plus.svg")),
    Undo => ("icons/undo.svg", include_bytes!("../../../../assets/icons/undo.svg")),
    Redo => ("icons/redo.svg", include_bytes!("../../../../assets/icons/redo.svg")),
    Copy => ("icons/copy.svg", include_bytes!("../../../../assets/icons/copy.svg")),
    Cut => ("icons/cut.svg", include_bytes!("../../../../assets/icons/cut.svg")),
    Paste => ("icons/paste.svg", include_bytes!("../../../../assets/icons/paste.svg")),
    Plug => ("icons/plug.svg", include_bytes!("../../../../assets/icons/plug.svg")),
    Settings2 => ("icons/settings-2.svg", include_bytes!("../../../../assets/icons/settings-2.svg")),
    Palette => ("icons/palette.svg", include_bytes!("../../../../assets/icons/palette.svg")),
    AppWindow => ("icons/app-window.svg", include_bytes!("../../../../assets/icons/app-window.svg")),
    Blocks => ("icons/blocks.svg", include_bytes!("../../../../assets/icons/blocks.svg")),
    Bolt => ("icons/bolt.svg", include_bytes!("../../../../assets/icons/bolt.svg")),
    Bot => ("icons/bot.svg", include_bytes!("../../../../assets/icons/bot.svg")),
    ChartBar => ("icons/chart-bar.svg", include_bytes!("../../../../assets/icons/chart-bar.svg")),
    CircleAlert => ("icons/circle-alert.svg", include_bytes!("../../../../assets/icons/circle-alert.svg")),
    EllipsisVertical => ("icons/ellipsis-vertical.svg", include_bytes!("../../../../assets/icons/ellipsis-vertical.svg")),
    Globe => ("icons/globe.svg", include_bytes!("../../../../assets/icons/globe.svg")),
    Plus => ("icons/plus.svg", include_bytes!("../../../../assets/icons/plus.svg")),
    PreviewImage => ("icons/preview-image.svg", include_bytes!("../../../../assets/icons/preview-image.svg")),
    PreviewSource => ("icons/preview-source.svg", include_bytes!("../../../../assets/icons/preview-source.svg")),
    PreviewSplit => ("icons/preview-split.svg", include_bytes!("../../../../assets/icons/preview-split.svg")),
    PanelToggle => ("icons/panel-toggle.svg", include_bytes!("../../../../assets/icons/panel-toggle.svg")),
    PanelToggleOpen => ("icons/panel-toggle-open.svg", include_bytes!("../../../../assets/icons/panel-toggle-open.svg")),
    Undo2 => ("icons/undo-2.svg", include_bytes!("../../../../assets/icons/undo-2.svg")),
    WandSparkles => ("icons/wand-sparkles.svg", include_bytes!("../../../../assets/icons/wand-sparkles.svg")),
    QuotaAntigravity => ("icons/quota-antigravity.svg", include_bytes!("../../../../assets/icons/quota-antigravity.svg")),
    QuotaClaude => ("icons/quota-claude.svg", include_bytes!("../../../../assets/icons/quota-claude.svg")),
    QuotaOpencode => ("icons/quota-opencode.svg", include_bytes!("../../../../assets/icons/quota-opencode.svg")),
    QuotaMistral => ("icons/quota-mistral.svg", include_bytes!("../../../../assets/icons/quota-mistral.svg")),
}

impl IconName {
    pub fn for_tool(icon: &str) -> Self {
        match icon {
            "files" => Self::Files,
            "search" => Self::Search,
            "git" => Self::Git,
            "history" => Self::History,
            "preview" => Self::Preview,
            "assistant" | "tasks" => Self::Message,
            "terminal" | "output" => Self::Terminal,
            "problems" => Self::Problems,
            "settings" => Self::Bolt,
            "keyboard" => Self::Keyboard,
            "menu" => Self::Menu,
            "bell" => Self::Bell,
            "close" => Self::Close,
            "x" => Self::X,
            "save" => Self::Save,
            "new-file" => Self::FilePlus,
            "new-folder" => Self::FolderPlus,
            "panel" | "left-panel" | "right-panel" | "bottom-panel" => Self::PanelLeft,
            "undo" => Self::Undo,
            "redo" => Self::Redo,
            "cut" => Self::Cut,
            "copy" => Self::Copy,
            "paste" => Self::Paste,
            "plug" => Self::Plug,
            "pencil" => Self::Pencil,
            "help" => Self::HelpCircle,
            "square" => Self::Square,
            "new-window" => Self::AppWindow,
            "bolt" => Self::Bolt,
            "chart-bar" => Self::ChartBar,
            "circle-alert" => Self::CircleAlert,
            "ellipsis-vertical" => Self::EllipsisVertical,
            "globe" => Self::Globe,
            "blocks" => Self::Blocks,
            "bot" => Self::Bot,
            "plus" => Self::Plus,
            "undo-2" => Self::Undo2,
            "wand-sparkles" => Self::WandSparkles,
            "preview-source" => Self::PreviewSource,
            "preview-image" => Self::PreviewImage,
            "preview-split" => Self::PreviewSplit,
            "panel-toggle" => Self::PanelToggle,
            "app-window" => Self::AppWindow,
            _ => Self::Square,
        }
    }

    /// 設定カタログが持つアイコン名を固定アイコンへ解決する。未知の名前は描かない。
    ///
    /// 名前は `sf_protocol::settings::catalog` の見出しが宣言しているものだけを受ける。
    pub fn for_settings(icon: &str) -> Option<Self> {
        match icon {
            "general" => Some(Self::Settings2),
            "appearance" | "editor" => Some(Self::Palette),
            "terminal" => Some(Self::Terminal),
            "app" => Some(Self::AppWindow),
            "connection" => Some(Self::Globe),
            "extensions" => Some(Self::Blocks),
            "ai" => Some(Self::Bot),
            _ => None,
        }
    }
}
