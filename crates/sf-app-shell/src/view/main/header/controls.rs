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

/// Reuses the Lucide PanelLeft pair for every dock by rotating the SVG.
#[derive(IntoElement)]
pub struct PanelToggleIcon {
    position: ZonePosition,
    state: PanelState,
}

impl PanelToggleIcon {
    pub const fn new(position: ZonePosition, state: PanelState) -> Self {
        Self { position, state }
    }
}

impl gpui::RenderOnce for PanelToggleIcon {
    fn render(self, _: &mut Window, cx: &mut gpui::App) -> impl IntoElement {
        let colors = theme::colors(cx);
        let name = match self.state {
            PanelState::Open => sf_ui_kit::components::IconName::PanelToggleOpen,
            PanelState::Close => sf_ui_kit::components::IconName::PanelToggle,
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
            .text_color(colors.text_primary)
            .child(
                sf_ui_kit::components::Icon::new(name)
                    .size(tokens::size::HEADER_ICON)
                    .color(colors.text_primary)
                    .with_rotation(rotation),
            )
    }
}
