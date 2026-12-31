use gpui::{ElementId, Pixels, Stateful, div, prelude::*, px};

use super::{Icon, IconName};
use crate::{view::theme, view::tokens};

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

pub fn button(
    id: impl Into<ElementId>,
    content: impl IntoElement,
    size: ButtonSize,
    cx: &gpui::App,
) -> Stateful<gpui::Div> {
    let colors = theme::colors(cx);
    div()
        .id(id)
        .h(size.height())
        .px(tokens::spacing::XS)
        .flex_shrink_0()
        .flex()
        .items_center()
        .justify_center()
        .overflow_hidden()
        .whitespace_nowrap()
        .occlude()
        .rounded(tokens::radius::CONTROL)
        .border_1()
        .border_color(gpui::rgba(0x00000000))
        .bg(gpui::rgba(0x00000000))
        .text_size(size.font_size())
        .text_color(colors.text_secondary)
        .hover(move |style| {
            style
                .bg(colors.surface_hover)
                .text_color(colors.text_primary)
        })
        .child(content)
}

pub fn bar_button(
    id: impl Into<ElementId>,
    content: impl IntoElement,
    size: ButtonSize,
    cx: &gpui::App,
) -> Stateful<gpui::Div> {
    let colors = theme::colors(cx);
    div()
        .id(id)
        .h(size.height())
        .px(tokens::spacing::XS)
        .flex_shrink_0()
        .flex()
        .items_center()
        .justify_center()
        .overflow_hidden()
        .whitespace_nowrap()
        .occlude()
        .rounded(tokens::radius::CONTROL)
        .border_1()
        .border_color(gpui::rgba(0x00000000))
        .bg(gpui::rgba(0x00000000))
        .text_size(size.font_size())
        .text_color(colors.text_primary)
        .hover(move |style| style.bg(colors.surface_hover))
        .child(content)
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
    header_button(id, Icon::new(icon).size(tokens::size::HEADER_ICON), cx)
        .w(tokens::size::HEADER_BUTTON)
        .px(px(0.))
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
    let colors = theme::colors(cx);
    let label = label.into();
    div()
        .id(id)
        .h(tokens::size::BUTTON_SM)
        .px(tokens::spacing::SM)
        .flex_shrink_0()
        .flex()
        .items_center()
        .justify_center()
        .overflow_hidden()
        .whitespace_nowrap()
        .occlude()
        .rounded(tokens::radius::BUTTON)
        .border_1()
        .text_size(tokens::typography::FONT_XS)
        .map(|button| {
            if primary {
                button
                    .border_color(colors.accent_base)
                    .bg(colors.surface_pressed)
                    .text_color(colors.text_primary)
            } else {
                button
                    .border_color(colors.border_default)
                    .bg(colors.surface_raised)
                    .text_color(colors.text_secondary)
                    .hover(move |style| {
                        style
                            .bg(colors.surface_hover)
                            .text_color(colors.text_primary)
                    })
            }
        })
        .child(label)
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
        });
    }
}
