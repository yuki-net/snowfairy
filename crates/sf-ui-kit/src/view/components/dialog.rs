use gpui::{App, Div, ElementId, SharedString, Stateful, div, prelude::*, px, relative};

use super::{
    ButtonOptions, ButtonSize, ButtonVariant, Icon, IconName, button_with, floating_panel,
    modal_backdrop,
};
use crate::view::{theme, tokens};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DialogWidth {
    Fit,
    Sm,
    Md,
    Lg,
}

impl DialogWidth {
    fn pixels(self) -> gpui::Pixels {
        match self {
            DialogWidth::Fit => tokens::size::DIALOG_FIT_MAX_WIDTH,
            DialogWidth::Sm => tokens::size::DIALOG_SM_WIDTH,
            DialogWidth::Md => tokens::size::DIALOG_MD_WIDTH,
            DialogWidth::Lg => tokens::size::DIALOG_LG_WIDTH,
        }
    }
}

/// 画面全体を覆う暗い幕。中央にダイアログを置く。
pub fn dialog_backdrop(id: impl Into<ElementId>) -> Stateful<Div> {
    modal_backdrop().id(id).occlude()
}

/// 幕の中央に置く共通ダイアログの面。
pub fn dialog_panel(id: impl Into<ElementId>, width: DialogWidth, cx: &App) -> Stateful<Div> {
    let mut panel = floating_panel(id, super::SurfaceVariant::Popover, cx)
        .max_w(relative(0.9))
        .p(tokens::spacing::XL)
        .flex()
        .flex_col()
        .gap(tokens::spacing::MD)
        .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation());
    if width != DialogWidth::Fit {
        panel = panel.w(width.pixels());
    } else {
        panel = panel.w_auto().max_w(tokens::size::DIALOG_FIT_MAX_WIDTH);
    }
    panel
}

/// ダイアログ上部の見出し。閉じるボタンを右に並べる。
pub fn dialog_header(
    title: impl Into<SharedString>,
    on_close: impl Fn(&gpui::ClickEvent, &mut gpui::Window, &mut App) + 'static,
    cx: &App,
) -> Div {
    dialog_header_with_icon(title, None, on_close, cx)
}

/// 見出しの先頭にアイコンを添えたダイアログ上部。
pub fn dialog_header_with_icon(
    title: impl Into<SharedString>,
    icon: Option<IconName>,
    on_close: impl Fn(&gpui::ClickEvent, &mut gpui::Window, &mut App) + 'static,
    cx: &App,
) -> Div {
    let colors = theme::colors(cx);
    let mut options = ButtonOptions::new(ButtonSize::Xs);
    options.variant = ButtonVariant::Ghost;
    options.icon_only = true;
    let close = button_with(
        "dialog-close",
        Icon::new(IconName::X).size(px(12.0)),
        options,
        cx,
    )
    .on_click(on_close);
    div()
        .flex()
        .items_center()
        .gap(tokens::spacing::SM)
        .child(
            div()
                .flex()
                .min_w(px(0.0))
                .flex_1()
                .items_center()
                .gap(tokens::spacing::SM)
                .text_size(tokens::typography::FONT_TITLE)
                .line_height(tokens::typography::LINE_HEIGHT_TITLE)
                .text_color(colors.text_primary)
                .when_some(icon, |title_row, icon| {
                    title_row.child(Icon::new(icon).size(px(16.0)).color(colors.text_primary))
                })
                .child(div().min_w(px(0.0)).flex_1().truncate().child(title.into())),
        )
        .child(close)
}

/// ダイアログ下部の操作列。
pub fn dialog_footer() -> Div {
    div().flex().justify_end().gap(tokens::spacing::SM)
}
