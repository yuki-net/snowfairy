pub(super) struct IconAsset {
    pub(super) path: &'static str,
    pub(super) bytes: &'static [u8],
}

macro_rules! define_icons {
    ($( $name:ident => ($path:literal, $bytes:expr) ),+ $(,)?) => {
        ///
        /// 拡張機能やテーマから提供される動的なアイコンは `crate::icons` が扱う。
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        #[allow(dead_code)] // 既存画面の置換は行わず、段階的に利用する。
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
    Terminal => ("icons/terminal.svg", include_bytes!("../../../assets/icons/terminal.svg")),
    Files => ("icons/files.svg", include_bytes!("../../../assets/icons/files.svg")),
    Git => ("icons/git.svg", include_bytes!("../../../assets/icons/git.svg")),
    BranchCurrent => ("icons/branch-current.svg", include_bytes!("../../../assets/icons/branch-current.svg")),
    Message => ("icons/message.svg", include_bytes!("../../../assets/icons/message.svg")),
    History => ("icons/history.svg", include_bytes!("../../../assets/icons/history.svg")),
    Preview => ("icons/preview.svg", include_bytes!("../../../assets/icons/preview.svg")),
    Problems => ("icons/problems.svg", include_bytes!("../../../assets/icons/problems.svg")),
    Menu => ("icons/menu.svg", include_bytes!("../../../assets/icons/menu.svg")),
    Search => ("icons/search.svg", include_bytes!("../../../assets/icons/search.svg")),
    Bell => ("icons/bell.svg", include_bytes!("../../../assets/icons/bell.svg")),
    Close => ("icons/close.svg", include_bytes!("../../../assets/icons/close.svg")),
    Minus => ("icons/minus.svg", include_bytes!("../../../assets/icons/minus.svg")),
    Square => ("icons/square.svg", include_bytes!("../../../assets/icons/square.svg")),
    X => ("icons/x.svg", include_bytes!("../../../assets/icons/x.svg")),
    PanelLeft => ("icons/panel-left.svg", include_bytes!("../../../assets/icons/panel-left.svg")),
    PanelLeftDashed => ("icons/panel-left-dashed.svg", include_bytes!("../../../assets/icons/panel-left-dashed.svg")),
    Settings => ("icons/settings.svg", include_bytes!("../../../assets/icons/settings.svg")),
    Keyboard => ("icons/keyboard.svg", include_bytes!("../../../assets/icons/keyboard.svg")),
    SunMoon => ("icons/sun-moon.svg", include_bytes!("../../../assets/icons/sun-moon.svg")),
    ChevronRight => ("icons/chevron-right.svg", include_bytes!("../../../assets/icons/chevron-right.svg")),
    ChevronDown => ("icons/chevron-down.svg", include_bytes!("../../../assets/icons/chevron-down.svg")),
    ChevronUp => ("icons/chevron-up.svg", include_bytes!("../../../assets/icons/chevron-up.svg")),
    Info => ("icons/info.svg", include_bytes!("../../../assets/icons/info.svg")),
    Check => ("icons/check.svg", include_bytes!("../../../assets/icons/check.svg")),
    Pencil => ("icons/pencil.svg", include_bytes!("../../../assets/icons/pencil.svg")),
    HelpCircle => ("icons/help-circle.svg", include_bytes!("../../../assets/icons/help-circle.svg")),
    Save => ("icons/save.svg", include_bytes!("../../../assets/icons/save.svg")),
    FilePlus => ("icons/file-plus.svg", include_bytes!("../../../assets/icons/file-plus.svg")),
    FolderPlus => ("icons/folder-plus.svg", include_bytes!("../../../assets/icons/folder-plus.svg")),
    Undo => ("icons/undo.svg", include_bytes!("../../../assets/icons/undo.svg")),
    Redo => ("icons/redo.svg", include_bytes!("../../../assets/icons/redo.svg")),
    Copy => ("icons/copy.svg", include_bytes!("../../../assets/icons/copy.svg")),
    Cut => ("icons/cut.svg", include_bytes!("../../../assets/icons/cut.svg")),
    Paste => ("icons/paste.svg", include_bytes!("../../../assets/icons/paste.svg")),
    Plug => ("icons/plug.svg", include_bytes!("../../../assets/icons/plug.svg")),
    Settings2 => ("icons/settings-2.svg", include_bytes!("../../../assets/icons/settings-2.svg")),
    Palette => ("icons/palette.svg", include_bytes!("../../../assets/icons/palette.svg")),
    SlidersHorizontal => (
        "icons/sliders-horizontal.svg",
        include_bytes!("../../../assets/icons/sliders-horizontal.svg")
    ),
    Puzzle => ("icons/puzzle.svg", include_bytes!("../../../assets/icons/puzzle.svg")),
    RefreshCw => ("icons/refresh-cw.svg", include_bytes!("../../../assets/icons/refresh-cw.svg")),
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
            "settings" => Self::Settings,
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
            "square" | "new-window" => Self::Square,
            _ => Self::Square,
        }
    }

    /// 設定カタログが持つアイコン名を固定アイコンへ解決する。未知の名前は描かない。
    pub fn for_settings(icon: &str) -> Option<Self> {
        match icon {
            "general" => Some(Self::Settings2),
            "appearance" => Some(Self::Palette),
            "terminal" => Some(Self::Terminal),
            "connection" => Some(Self::Plug),
            "update" => Some(Self::RefreshCw),
            "extensions" => Some(Self::Puzzle),
            "sliders" => Some(Self::SlidersHorizontal),
            _ => None,
        }
    }
}
