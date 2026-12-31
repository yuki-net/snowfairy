use gpui::{ElementId, Pixels, Stateful, div, prelude::*, px};

use super::control::{ControlRadius, ControlVariant, paint_control, visual_state};
use super::{Icon, IconName};
use crate::view::{theme, tokens};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ButtonSize {
    TwoXs,
    Xs,
    Sm,
    Md,
}

impl ButtonSize {
    pub fn height(self) -> Pixels {
        match self {
            ButtonSize::TwoXs => tokens::size::BUTTON_2XS,
            ButtonSize::Xs => tokens::size::BUTTON_XS,
            ButtonSize::Sm => tokens::size::BUTTON_SM,
            ButtonSize::Md => tokens::size::BUTTON_MD,
        }
    }

    pub fn font_size(self) -> Pixels {
        match self {
            ButtonSize::Md => tokens::typography::FONT_SM,
            ButtonSize::TwoXs | ButtonSize::Xs | ButtonSize::Sm => tokens::typography::FONT_XS,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ButtonHeight {
    Size(ButtonSize),
    Field,
    Tab,
}

impl ButtonHeight {
    fn pixels(self) -> Pixels {
        match self {
            Self::Size(size) => size.height(),
            Self::Field => tokens::size::BUTTON_FIELD,
            Self::Tab => tokens::size::TAB_HEIGHT,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ButtonVariant {
    Ghost,
    Outline,
    Soft,
    Bar,
    Bare,
    Row,
    Field,
    Danger,
}

impl From<ButtonVariant> for ControlVariant {
    fn from(value: ButtonVariant) -> Self {
        match value {
            ButtonVariant::Ghost => ControlVariant::Ghost,
            ButtonVariant::Outline => ControlVariant::Outline,
            ButtonVariant::Soft => ControlVariant::Soft,
            ButtonVariant::Bar => ControlVariant::Bar,
            ButtonVariant::Bare => ControlVariant::Bare,
            ButtonVariant::Row => ControlVariant::Row,
            ButtonVariant::Field => ControlVariant::Field,
            ButtonVariant::Danger => ControlVariant::Danger,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ButtonAlign {
    Start,
    Center,
    End,
    Between,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ButtonPadding {
    Default,
    Wide,
}

#[derive(Clone, Debug)]
pub struct ButtonOptions {
    pub size: ButtonSize,
    pub height: Option<ButtonHeight>,
    pub variant: ButtonVariant,
    pub primary: bool,
    pub selected: bool,
    pub focused: bool,
    pub disabled: bool,
    pub full_width: bool,
    pub align: ButtonAlign,
    pub icon_only: bool,
    pub gap: Option<Pixels>,
    pub padding: ButtonPadding,
    pub radius: Option<ControlRadius>,
    pub truncate: bool,
}

impl ButtonOptions {
    pub fn new(size: ButtonSize) -> Self {
        Self {
            size,
            height: None,
            variant: ButtonVariant::Ghost,
            primary: false,
            selected: false,
            focused: false,
            disabled: false,
            full_width: false,
            align: ButtonAlign::Center,
            icon_only: false,
            gap: None,
            padding: ButtonPadding::Default,
            radius: None,
            truncate: false,
        }
    }
}

fn is_action(options: &ButtonOptions) -> bool {
    options.primary
        || matches!(
            options.variant,
            ButtonVariant::Outline | ButtonVariant::Soft | ButtonVariant::Danger
        )
}

pub fn button_with(
    id: impl Into<ElementId>,
    content: impl IntoElement,
    options: ButtonOptions,
    cx: &gpui::App,
) -> Stateful<gpui::Div> {
    let disabled = options.disabled;
    let focused = options.focused || options.primary;
    let state = visual_state(options.selected, focused, disabled);
    let paint = paint_control(options.variant.into(), state, cx);
    let radius = options.radius.unwrap_or_else(|| {
        if is_action(&options) {
            ControlRadius::Button
        } else {
            ControlRadius::Control
        }
    });
    let height = options
        .height
        .unwrap_or(ButtonHeight::Size(options.size))
        .pixels();
    let font_size = options.size.font_size();
    let width = if options.full_width {
        Some(tokens::spacing::NONE)
    } else if options.icon_only {
        Some(options.size.height())
    } else {
        None
    };
    let padding = if options.icon_only {
        px(0.0)
    } else if options.padding == ButtonPadding::Wide {
        tokens::spacing::MD
    } else if is_action(&options) {
        tokens::spacing::SM
    } else {
        tokens::spacing::XS
    };
    let mut button = div()
        .id(id)
        .h(height)
        .flex_shrink_0()
        .flex()
        .items_center()
        .overflow_hidden()
        .whitespace_nowrap()
        .when(options.variant != ButtonVariant::Bare, |button| {
            button.occlude()
        })
        .rounded(radius.pixels())
        .border_1()
        .border_color(paint.border)
        .bg(paint.background)
        .text_size(font_size)
        .line_height(font_size)
        .text_color(paint.text)
        .map(|button| match options.align {
            ButtonAlign::Start => button.justify_start(),
            ButtonAlign::Center => button.justify_center(),
            ButtonAlign::End => button.justify_end(),
            ButtonAlign::Between => button.justify_between(),
        });
    match width {
        Some(_) if options.full_width => button = button.w_full(),
        Some(value) => button = button.w(value),
        None => button = button.px(padding),
    }
    if let Some(gap) = options.gap {
        button = button.gap(gap);
    }
    if options.truncate {
        button = button.truncate();
    }
    if !disabled {
        let hover_border = paint.hover_border;
        let hover_background = paint.hover_background;
        let hover_text = paint.hover_text;
        if hover_border.is_some() || hover_background.is_some() || hover_text.is_some() {
            button = button.hover(move |mut style| {
                if let Some(border) = hover_border {
                    style = style.border_color(border);
                }
                if let Some(background) = hover_background {
                    style = style.bg(background);
                }
                if let Some(text) = hover_text {
                    style = style.text_color(text);
                }
                style
            });
        }
    }
    button.child(content)
}

pub fn button(
    id: impl Into<ElementId>,
    content: impl IntoElement,
    size: ButtonSize,
    cx: &gpui::App,
) -> Stateful<gpui::Div> {
    button_with(id, content, ButtonOptions::new(size), cx)
}

pub fn bar_button(
    id: impl Into<ElementId>,
    content: impl IntoElement,
    size: ButtonSize,
    cx: &gpui::App,
) -> Stateful<gpui::Div> {
    let mut options = ButtonOptions::new(size);
    options.variant = ButtonVariant::Bar;
    button_with(id, content, options, cx)
}

pub fn header_button(
    id: impl Into<ElementId>,
    content: impl IntoElement,
    cx: &gpui::App,
) -> Stateful<gpui::Div> {
    bar_button(id, content, ButtonSize::Md, cx)
}

pub fn icon_button(
    id: impl Into<ElementId>,
    icon: IconName,
    cx: &gpui::App,
) -> Stateful<gpui::Div> {
    let mut options = ButtonOptions::new(ButtonSize::Md);
    options.variant = ButtonVariant::Bar;
    options.icon_only = true;
    button_with(
        id,
        Icon::new(icon)
            .size(tokens::size::HEADER_ICON)
            .color(theme::colors(cx).text_primary),
        options,
        cx,
    )
}

pub fn action_button(
    label: impl Into<gpui::SharedString>,
    primary: bool,
    cx: &gpui::App,
) -> gpui::Stateful<gpui::Div> {
    let label = label.into();
    action_button_with_id(label.clone(), label, primary, cx)
}

/// 表示ラベルと要素 ID を分ける `action_button`。
///
/// 宣言ツリーのように同じラベルのボタンを複数並べる画面では、ノード ID を
/// 要素 ID に使い、クリック対象を一意にする。
pub fn action_button_with_id(
    id: impl Into<gpui::ElementId>,
    label: impl Into<gpui::SharedString>,
    primary: bool,
    cx: &gpui::App,
) -> gpui::Stateful<gpui::Div> {
    let mut options = ButtonOptions::new(ButtonSize::Sm);
    options.variant = ButtonVariant::Outline;
    options.primary = primary;
    button_with(id, label.into(), options, cx)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[gpui::test]
    fn action_buttons_do_not_install_hover_styles_twice(test_cx: &mut gpui::TestAppContext) {
        test_cx.update(|cx| {
            crate::view::theme::init(
                &sf_protocol::extension_ui::ThemeId::new("snowfairy.dark"),
                None,
                cx,
            );
            let _ = action_button("primary", true, cx);
            let _ = action_button("secondary", false, cx);
            let _ = button("ghost", "Ghost", ButtonSize::Md, cx);
            let _ = bar_button("bar", "Bar", ButtonSize::Xs, cx);
            let _ = crate::view::theme::colors(cx).surface_hover;
        });
    }
}
