use gpui::{AnyElement, SharedString, div, prelude::*, px};

use super::{Icon, IconName};
use crate::{view::theme, view::tokens};

/// 空表示の共通の枠。任意のアイコン・本文・補足・操作を中央に縦並びで置く。
pub fn empty_state(
    icon: impl IntoElement,
    message: impl Into<SharedString>,
    detail: Option<SharedString>,
    action: Option<AnyElement>,
    cx: &gpui::App,
) -> gpui::Div {
    let colors = theme::colors(cx);
    div()
        .flex_1()
        .min_h(px(0.0))
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(tokens::spacing::XS)
        .text_center()
        .child(icon)
        .child(
            div()
                .text_size(tokens::typography::FONT_XS)
                .line_height(tokens::typography::LINE_HEIGHT_XS)
                .text_color(colors.text_secondary)
                .child(message.into()),
        )
        .when_some(detail, |layout, detail| {
            layout.child(
                div()
                    .text_size(tokens::typography::FONT_XS)
                    .line_height(tokens::typography::LINE_HEIGHT_XS)
                    .text_color(colors.text_tertiary)
                    .child(detail),
            )
        })
        .when_some(action, |layout, action| layout.child(action))
}

/// アイコン名から空表示を組む。アイコンは 20px・fg-tertiary。
pub fn text_empty_state(
    icon: IconName,
    message: impl Into<SharedString>,
    detail: Option<SharedString>,
    cx: &gpui::App,
) -> gpui::Div {
    empty_state(
        Icon::new(icon)
            .size(px(20.0))
            .color(theme::colors(cx).text_tertiary),
        message,
        detail,
        None,
        cx,
    )
}
