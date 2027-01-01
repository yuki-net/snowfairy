use gpui::{Global, Rgba, rgba};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum QuotaProviderId {
    Antigravity,
    Claude,
    OpenCode,
    Mistral,
}

impl QuotaProviderId {
    pub const ALL: [Self; 4] = [
        Self::Antigravity,
        Self::Claude,
        Self::OpenCode,
        Self::Mistral,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Antigravity => "antigravity",
            Self::Claude => "claude",
            Self::OpenCode => "opencode",
            Self::Mistral => "mistral",
        }
    }

    pub fn index(self) -> usize {
        match self {
            Self::Antigravity => 0,
            Self::Claude => 1,
            Self::OpenCode => 2,
            Self::Mistral => 3,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Antigravity => "Antigravity",
            Self::Claude => "Claude",
            Self::OpenCode => "OpenCode",
            Self::Mistral => "Mistral",
        }
    }

    pub fn plan(self) -> &'static str {
        match self {
            Self::Antigravity => "AI Pro",
            Self::OpenCode => "Zen",
            Self::Mistral => "Student",
            Self::Claude => "Pro",
        }
    }

    pub fn windows(self) -> &'static [QuotaWindow] {
        const ANTIGRAVITY: [QuotaWindow; 3] = [
            QuotaWindow::new("5h", "5h", 24, 68, 96),
            QuotaWindow::new("7d", "7d", 62, 26, 7440),
            QuotaWindow::new("pro", "Pro", 48, 50, 5040),
        ];
        const CLAUDE: [QuotaWindow; 2] = [
            QuotaWindow::new("5h", "5h", 65, 30, 210),
            QuotaWindow::new("7d", "7d", 52, 55, 4500),
        ];
        const OPENCODE: [QuotaWindow; 2] = [
            QuotaWindow::new("5h", "5h", 34, 82, 54),
            QuotaWindow::new("7d", "7d", 18, 40, 6060),
        ];
        const MISTRAL: [QuotaWindow; 1] = [QuotaWindow::new("7d", "7d", 72, 90, 1000)];
        match self {
            Self::Antigravity => &ANTIGRAVITY,
            Self::Claude => &CLAUDE,
            Self::OpenCode => &OPENCODE,
            Self::Mistral => &MISTRAL,
        }
    }

    pub fn brand_color(self) -> Rgba {
        match self {
            Self::Antigravity => rgba(0x4285f4ff),
            Self::Claude => rgba(0xd97757ff),
            Self::OpenCode => rgba(0x8b5cf6ff),
            Self::Mistral => rgba(0xf59e0bff),
        }
    }

    pub fn layer_color(self, index: usize) -> Rgba {
        let index = index.min(2);
        match (self, index) {
            (Self::Antigravity, 0) => rgba(0x4285f4ff),
            (Self::Antigravity, 1) => rgba(0x7baaf7ff),
            (Self::Antigravity, _) => rgba(0xa8c7faff),
            (Self::Claude, 0) => rgba(0xd97757ff),
            (Self::Claude, 1) => rgba(0xeb9b7eff),
            (Self::Claude, _) => rgba(0xf6c2aeff),
            (Self::OpenCode, 0) => rgba(0x8b5cf6ff),
            (Self::OpenCode, 1) => rgba(0xa78bfaff),
            (Self::OpenCode, _) => rgba(0xc4b5fdff),
            (Self::Mistral, 0) => rgba(0xf59e0bff),
            (Self::Mistral, 1) => rgba(0xfbbf24ff),
            (Self::Mistral, _) => rgba(0xfde68aff),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct QuotaWindow {
    pub id: &'static str,
    pub label: &'static str,
    pub used_pct: u8,
    pub elapsed_pct: u8,
    pub reset_minutes: u32,
}

impl QuotaWindow {
    pub const fn new(
        id: &'static str,
        label: &'static str,
        used_pct: u8,
        elapsed_pct: u8,
        reset_minutes: u32,
    ) -> Self {
        Self {
            id,
            label,
            used_pct,
            elapsed_pct,
            reset_minutes,
        }
    }

    pub fn ended(self) -> bool {
        self.used_pct >= 100
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum QuotaDisplayMode {
    #[default]
    Remaining,
    Used,
}

impl QuotaDisplayMode {
    pub fn from_value(value: Option<&str>) -> Self {
        match value {
            Some("used") => Self::Used,
            _ => Self::Remaining,
        }
    }

    pub fn label_key(self) -> &'static str {
        match self {
            Self::Remaining => "quota.mode.remaining",
            Self::Used => "quota.mode.used",
        }
    }
}

#[derive(Clone, Debug)]
pub struct QuotaSettingsSnapshot {
    pub enabled: [bool; 4],
    pub width: i32,
    pub mode: QuotaDisplayMode,
    pub show_percent: bool,
    pub show_time_marker: bool,
}

impl Default for QuotaSettingsSnapshot {
    fn default() -> Self {
        Self {
            enabled: [true; 4],
            width: 44,
            mode: QuotaDisplayMode::Remaining,
            show_percent: false,
            show_time_marker: true,
        }
    }
}

#[derive(Clone, Debug)]
pub struct QuotaProvider {
    pub id: QuotaProviderId,
    pub enabled: bool,
    pub options: QuotaSettingsSnapshot,
}

impl QuotaProvider {
    pub fn name(&self) -> &'static str {
        self.id.name()
    }

    pub fn plan(&self) -> &'static str {
        self.id.plan()
    }

    pub fn windows(&self) -> &'static [QuotaWindow] {
        self.id.windows()
    }

    pub fn layers(&self) -> &'static [QuotaWindow] {
        let windows = self.windows();
        &windows[..windows.len().min(3)]
    }

    pub fn ended(&self) -> bool {
        self.windows().iter().any(|window| window.ended())
    }

    pub fn amount_pct(&self, window: &QuotaWindow) -> u8 {
        let shown = match self.options.mode {
            QuotaDisplayMode::Remaining => 100u8.saturating_sub(window.used_pct),
            QuotaDisplayMode::Used => window.used_pct,
        };
        shown.min(100)
    }

    pub fn time_pct(&self, window: &QuotaWindow) -> u8 {
        let shown = match self.options.mode {
            QuotaDisplayMode::Remaining => 100u8.saturating_sub(window.elapsed_pct),
            QuotaDisplayMode::Used => window.elapsed_pct,
        };
        shown.min(100)
    }

    pub fn primary_window(&self) -> Option<&'static QuotaWindow> {
        self.windows()
            .iter()
            .find(|window| window.ended())
            .or_else(|| self.windows().first())
    }

    pub fn primary_amount_pct(&self) -> u8 {
        self.primary_window()
            .map(|window| self.amount_pct(window))
            .unwrap_or(0)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QuotaPace {
    Ended,
    Over,
    Even,
    Under,
}

impl QuotaPace {
    pub fn arrow(self) -> &'static str {
        match self {
            Self::Ended => "×",
            Self::Over => "↗",
            Self::Even => "→",
            Self::Under => "↘",
        }
    }

    pub fn label_key(self) -> &'static str {
        match self {
            Self::Ended => "quota.pace.ended",
            Self::Over => "quota.pace.over",
            Self::Even => "quota.pace.even",
            Self::Under => "quota.pace.under",
        }
    }
}

pub fn quota_pace(window: &QuotaWindow) -> QuotaPace {
    if window.ended() {
        return QuotaPace::Ended;
    }
    let delta = i16::from(window.used_pct) - i16::from(window.elapsed_pct);
    if delta >= 15 {
        QuotaPace::Over
    } else if delta <= -10 {
        QuotaPace::Under
    } else {
        QuotaPace::Even
    }
}

pub fn format_reset_minutes(total_minutes: u32) -> String {
    let days = total_minutes / (24 * 60);
    let hours = (total_minutes % (24 * 60)) / 60;
    let rest = total_minutes % 60;
    if days > 0 {
        format!("{days}d{hours:02}h")
    } else if hours > 0 {
        format!("{hours}h{rest:02}m")
    } else {
        format!("{rest}m")
    }
}

#[derive(Clone, Debug, Default)]
pub struct QuotaState {
    pub settings: QuotaSettingsSnapshot,
}

impl Global for QuotaState {}

impl QuotaState {
    pub fn all_providers(&self) -> Vec<QuotaProvider> {
        QuotaProviderId::ALL
            .into_iter()
            .map(|id| QuotaProvider {
                id,
                enabled: self.settings.enabled[id.index()],
                options: self.settings.clone(),
            })
            .collect()
    }

    pub fn visible_providers(&self) -> Vec<QuotaProvider> {
        self.all_providers()
            .into_iter()
            .filter(|provider| provider.enabled)
            .collect()
    }
}
