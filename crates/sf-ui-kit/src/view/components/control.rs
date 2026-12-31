//! Clickable control の状態と配色。HTML モックの Control / Button と同じ規則を 1 か所に置く。

use gpui::{App, Rgba, rgba};

use crate::view::{theme, tokens};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ControlVariant {
    Ghost,
    Row,
    Band,
    Outline,
    Soft,
    Field,
    Bar,
    Bare,
    Danger,
    DangerOutline,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ControlState {
    Idle,
    Selected,
    Focused,
    Disabled,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ControlRadius {
    Button,
    Control,
    Inset,
    Surface,
    Full,
}

impl ControlRadius {
    pub fn pixels(self) -> gpui::Pixels {
        match self {
            Self::Button => tokens::radius::BUTTON,
            Self::Control => tokens::radius::CONTROL,
            Self::Inset => tokens::radius::INSET,
            Self::Surface => tokens::radius::SURFACE,
            Self::Full => tokens::radius::FULL,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct ControlPaint {
    pub border: Rgba,
    pub background: Rgba,
    pub text: Rgba,
    pub hover_border: Option<Rgba>,
    pub hover_background: Option<Rgba>,
    pub hover_text: Option<Rgba>,
}

pub fn visual_state(selected: bool, focused: bool, disabled: bool) -> ControlState {
    if disabled {
        ControlState::Disabled
    } else if focused {
        ControlState::Focused
    } else if selected {
        ControlState::Selected
    } else {
        ControlState::Idle
    }
}

fn transparent() -> Rgba {
    rgba(0x00000000)
}

pub fn paint_control(variant: ControlVariant, state: ControlState, cx: &App) -> ControlPaint {
    use ControlState::{Disabled, Focused, Idle, Selected};
    use ControlVariant::*;
    let c = theme::colors(cx);
    let t = transparent();
    let paint = |border, background, text| ControlPaint {
        border,
        background,
        text,
        hover_border: None,
        hover_background: None,
        hover_text: None,
    };
    match (variant, state) {
        (Row, Selected) => paint(t, c.selection_row, c.text_primary),
        (Row, Focused) => paint(t, c.accent_base, c.accent_on_accent),
        (Row, Disabled) => paint(t, t, c.text_tertiary),
        (Row, Idle) => ControlPaint {
            border: t,
            background: t,
            text: c.text_primary,
            hover_border: None,
            hover_background: Some(c.surface_hover),
            hover_text: None,
        },
        (Band, Selected) => paint(t, c.selection_row, c.text_primary),
        (Band, Focused) => paint(t, c.accent_subtle, c.text_primary),
        (Band, Disabled) => paint(t, t, c.text_tertiary),
        (Band, Idle) => ControlPaint {
            border: t,
            background: t,
            text: c.text_primary,
            hover_border: None,
            hover_background: Some(c.surface_hover),
            hover_text: None,
        },
        (Ghost, Selected) => paint(c.border_default, c.selection_row, c.text_primary),
        (Ghost, Focused) => paint(c.accent_base, c.accent_subtle, c.text_primary),
        (Ghost, Disabled) => paint(t, t, c.text_tertiary),
        (Ghost, Idle) => ControlPaint {
            border: t,
            background: t,
            text: c.text_secondary,
            hover_border: None,
            hover_background: Some(c.surface_hover),
            hover_text: Some(c.text_primary),
        },
        (Outline, Selected) | (Soft, Selected) => {
            paint(c.accent_base, c.selection_row, c.text_primary)
        }
        (Outline, Focused) | (Soft, Focused) => {
            paint(c.accent_base, c.surface_pressed, c.text_primary)
        }
        (Outline, Disabled) => paint(c.border_default, c.surface_raised, c.text_tertiary),
        (Outline, Idle) => ControlPaint {
            border: c.border_default,
            background: c.surface_raised,
            text: c.text_secondary,
            hover_border: None,
            hover_background: Some(c.surface_hover),
            hover_text: Some(c.text_primary),
        },
        (Soft, Disabled) => paint(c.border_default, c.surface_raised, c.text_tertiary),
        (Soft, Idle) => ControlPaint {
            border: t,
            background: c.surface_raised,
            text: c.text_primary,
            hover_border: None,
            hover_background: Some(c.surface_hover),
            hover_text: None,
        },
        (Field, Selected) => paint(c.accent_base, c.surface_floating, c.text_primary),
        (Field, Focused) => paint(c.focus_outline, c.surface_floating, c.text_primary),
        (Field, Disabled) => paint(c.border_default, c.surface_floating, c.text_tertiary),
        (Field, Idle) => ControlPaint {
            border: c.border_default,
            background: c.surface_floating,
            text: c.text_primary,
            hover_border: None,
            hover_background: Some(c.surface_hover),
            hover_text: None,
        },
        (Bar, Selected | Focused) => paint(t, c.surface_selected, c.text_primary),
        (Bar, Disabled) => paint(t, t, c.text_tertiary),
        (Bar, Idle) => ControlPaint {
            border: t,
            background: t,
            text: c.text_primary,
            hover_border: None,
            hover_background: Some(c.surface_hover),
            hover_text: None,
        },
        (Bare, Selected | Focused | Idle) => paint(t, t, c.text_primary),
        (Bare, Disabled) => paint(t, t, c.text_tertiary),
        (Danger, Selected | Focused) => paint(
            c.status_danger_text,
            c.status_danger_background,
            c.status_danger_text,
        ),
        (Danger, Disabled) => paint(c.border_default, c.surface_raised, c.text_disabled),
        (Danger, Idle) => paint(
            c.status_danger_text,
            c.status_danger_background,
            c.status_danger_text,
        ),
        (DangerOutline, Selected | Focused) => paint(
            c.status_danger_text,
            c.status_danger_background,
            c.status_danger_text,
        ),
        (DangerOutline, Disabled) => paint(c.border_default, c.surface_raised, c.text_tertiary),
        (DangerOutline, Idle) => ControlPaint {
            border: c.border_default,
            background: c.surface_raised,
            text: c.text_secondary,
            hover_border: Some(c.status_danger_text),
            hover_background: Some(c.surface_hover),
            hover_text: Some(c.status_danger_text),
        },
    }
}
