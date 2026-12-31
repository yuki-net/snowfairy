use gpui::{App, Context, Render, Window, div, prelude::*, px};
use sf_app_core::state::ResolvedSettings;
use sf_protocol::settings::{
    QUOTA_MODE, QUOTA_PROVIDER_ANTIGRAVITY_ENABLED, QUOTA_PROVIDER_CLAUDE_ENABLED,
    QUOTA_PROVIDER_MISTRAL_ENABLED, QUOTA_PROVIDER_OPENCODE_ENABLED, QUOTA_SHOW_PERCENT,
    QUOTA_SHOW_TIME_MARKER, QUOTA_WIDTH, SettingValue,
};
use sf_ui_kit::localization::Localizer;
use sf_ui_kit::quota::{QuotaDisplayMode, QuotaSettingsSnapshot, QuotaState, quota_usage_board};

use crate::view::components::ScrollState;

pub(crate) struct QuotaFeature {
    scroll: ScrollState,
}

impl QuotaFeature {
    pub(crate) fn new(_cx: &mut Context<Self>) -> Self {
        Self {
            scroll: ScrollState::default(),
        }
    }
}

impl Render for QuotaFeature {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut locale = Localizer::bundled();
        if let Some(coordinator) =
            sf_app_shell::runtime::settings_coordinator::SettingsCoordinator::try_shared(cx)
        {
            let values = coordinator.read(cx).values.clone();
            let _ = locale.set_active(&values.locale());
        }
        div()
            .size_full()
            .min_h(px(0.0))
            .child(quota_usage_board(&self.scroll, &locale, cx))
    }
}

fn flag(values: &ResolvedSettings, key: sf_protocol::settings::SettingKey, default: bool) -> bool {
    match values.value(key) {
        Some(SettingValue::Flag(value)) => *value,
        _ => default,
    }
}

pub(crate) fn sync_quota_state(values: &ResolvedSettings, cx: &mut App) {
    let defaults = QuotaSettingsSnapshot::default();
    let width = values.integer(QUOTA_WIDTH).unwrap_or(defaults.width as i64) as i32;
    let width = width.clamp(24, 96);
    let mode = QuotaDisplayMode::from_value(values.text(QUOTA_MODE));
    let snapshot = QuotaSettingsSnapshot {
        enabled: [
            flag(
                values,
                QUOTA_PROVIDER_ANTIGRAVITY_ENABLED,
                defaults.enabled[0],
            ),
            flag(values, QUOTA_PROVIDER_CLAUDE_ENABLED, defaults.enabled[1]),
            flag(values, QUOTA_PROVIDER_OPENCODE_ENABLED, defaults.enabled[2]),
            flag(values, QUOTA_PROVIDER_MISTRAL_ENABLED, defaults.enabled[3]),
        ],
        width,
        mode,
        show_percent: flag(values, QUOTA_SHOW_PERCENT, defaults.show_percent),
        show_time_marker: flag(values, QUOTA_SHOW_TIME_MARKER, defaults.show_time_marker),
    };
    cx.update_global::<QuotaState, _>(|state, _| state.settings = snapshot);
    cx.refresh_windows();
}
