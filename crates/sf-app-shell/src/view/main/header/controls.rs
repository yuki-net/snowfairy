use std::f32::consts::{FRAC_PI_2, PI};

use super::*;

#[derive(Clone, Copy)]
pub(crate) enum ZonePosition {
    Left,
    Bottom,
    Right,
}

#[derive(Clone, Copy)]
pub enum PanelState {
    Open,
    Close,
}

/// パネル開閉の面を表す PanelToggle アイコン。アイコンを回転して各ドックへ流用する。
#[derive(IntoElement)]
pub struct PanelToggleIcon {
    position: ZonePosition,
    state: PanelState,
    motion: sf_ui_kit::components::IconMotion,
}

impl PanelToggleIcon {
    pub fn new(
        position: ZonePosition,
        state: PanelState,
        motion: sf_ui_kit::components::IconMotion,
    ) -> Self {
        Self {
            position,
            state,
            motion,
        }
    }
}

impl gpui::RenderOnce for PanelToggleIcon {
    fn render(self, _: &mut Window, cx: &mut gpui::App) -> impl IntoElement {
        let colors = theme::colors(cx);
        let state = match self.state {
            PanelState::Open => sf_ui_kit::components::IconState::Open,
            PanelState::Close => sf_ui_kit::components::IconState::Closed,
        };
        let rotation = match self.position {
            ZonePosition::Left => 0.0,
            ZonePosition::Bottom => -FRAC_PI_2,
            ZonePosition::Right => PI,
        };

        div()
            .size(tokens::size::HEADER_ICON)
            .flex()
            .items_center()
            .justify_center()
            .child(
                sf_ui_kit::components::AnimatedIcon::new(
                    sf_ui_kit::components::IconName::PanelToggle,
                    state,
                    self.motion,
                )
                .size(tokens::size::HEADER_ICON)
                .color(colors.text_primary)
                .with_rotation(rotation),
            )
    }
}
