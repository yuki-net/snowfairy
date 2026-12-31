//! 設定画面などの入力フォームで共有する行・枠・チェックボックス・説明の印。

use gpui::{AnyElement, App, ClickEvent, Div, SharedString, Stateful, Window, div, prelude::*, px};

use super::{Icon, IconName, Popup, PopupPlacement, PopupScope, SurfaceVariant, surface};
use crate::{view::theme, view::tokens};

/// 入力枠と候補枠の高さ。見出しと上下中央で揃える。
pub const CONTROL_HEIGHT: f32 = 32.0;
/// 検索欄の高さ。
const SEARCH_BOX_HEIGHT: f32 = 36.0;
/// 見出しの幅。
const LABEL_WIDTH: f32 = 150.0;

/// 見出し。説明の印があれば右に並べる。
pub fn field_label(text: impl Into<SharedString>, hint: Option<AnyElement>, cx: &App) -> Div {
    div()
        .flex()
        .items_center()
        .gap_1()
        .min_w(px(0.0))
        .text_size(tokens::typography::FONT_SM)
        .text_color(theme::colors(cx).text_primary)
        .child(div().min_w(px(0.0)).truncate().child(text.into()))
        .children(hint)
}

/// 見出しと入力を横に並べる 1 行。
pub fn field_row(label: Div, control: impl IntoElement) -> Div {
    div()
        .w_full()
        .flex()
        .items_center()
        .gap(tokens::spacing::MD)
        .child(label.w(px(LABEL_WIDTH)).flex_shrink_0())
        .child(div().flex_1().min_w(px(0.0)).child(control))
        .child(div().w(px(24.0)).flex_shrink_0())
}

/// チェックボックスと見出しを横に並べる 1 行。
pub fn toggle_row(checkbox: impl IntoElement, label: Div) -> Div {
    div()
        .w_full()
        .flex()
        .items_center()
        .gap(tokens::spacing::SM)
        .child(checkbox)
        .child(label)
}

/// 真偽値のチェックボックス。押すと `on_click` を呼ぶ。
pub fn checkbox(
    id: String,
    checked: bool,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    cx: &App,
) -> Stateful<Div> {
    let colors = theme::colors(cx);
    let box_color = if checked {
        colors.accent_base
    } else {
        colors.border_default
    };
    div()
        .id(SharedString::from(id.clone()))
        .debug_selector(move || id)
        .size(px(16.0))
        .flex_shrink_0()
        .rounded(tokens::radius::INSET)
        .border_1()
        .border_color(box_color)
        .when(checked, |box_| box_.bg(colors.accent_base))
        .text_color(colors.accent_on_accent)
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .when(checked, |box_| {
            box_.child(
                Icon::new(IconName::Check)
                    .size(tokens::size::ICON_SM)
                    .color(colors.accent_on_accent),
            )
        })
        .on_click(on_click)
}

/// 入力欄・候補枠の外枠。`active` の間だけ枠をテーマ色にする。
pub fn control_frame(id: String, active: bool, cx: &App) -> Stateful<Div> {
    let colors = theme::colors(cx);
    let border = if active {
        colors.focus_outline
    } else {
        colors.border_default
    };
    div()
        .id(SharedString::from(id.clone()))
        .debug_selector(move || id)
        .h(px(CONTROL_HEIGHT))
        .w_full()
        .min_w(px(0.0))
        .px(tokens::spacing::MD)
        .rounded(tokens::radius::CONTROL)
        .border_1()
        .border_color(border)
        .bg(colors.surface_floating)
        .text_size(tokens::typography::FONT_SM)
        .text_color(colors.text_primary)
        .flex()
        .items_center()
        .when(!active, |frame| {
            frame.hover(move |style| style.bg(colors.surface_hover))
        })
}

/// 説明の印。押したときだけ説明を浮かべ、常時は出さない。
pub fn info_hint(
    id: String,
    open: bool,
    text: impl Into<SharedString>,
    on_toggle: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    on_dismiss: impl Fn(&(), &mut Window, &mut App) + 'static,
    cx: &App,
) -> Popup {
    let colors = theme::colors(cx);
    let trigger = div()
        .id(SharedString::from(id.clone()))
        .debug_selector(move || id)
        .size(px(14.0))
        .flex_shrink_0()
        .flex()
        .items_center()
        .justify_center()
        .rounded_full()
        .cursor_pointer()
        .text_color(if open {
            colors.text_primary
        } else {
            colors.text_tertiary
        })
        .hover(move |style| style.text_color(colors.text_primary))
        .child(Icon::new(IconName::Info).size(px(12.0)).color(if open {
            colors.text_primary
        } else {
            colors.text_tertiary
        }))
        .on_click(on_toggle);
    let text = text.into();
    Popup::new(trigger, PopupPlacement::BelowStart, PopupScope::default())
        .on_dismiss(on_dismiss)
        .when(open, |popup| {
            popup.content(
                surface(SurfaceVariant::Popover, cx)
                    .max_w(px(260.0))
                    .p_3()
                    .text_size(tokens::typography::FONT_SM)
                    .text_color(colors.text_secondary)
                    .child(text),
            )
        })
}

/// 一覧の上に置く検索欄の外枠。中に虫眼鏡と入力を並べる。
pub fn search_box(cx: &App) -> Div {
    search_box_focused(false, cx)
}

/// フォーカス状態で枠線を切り替える検索枠。
pub fn search_box_focused(focused: bool, cx: &App) -> Div {
    let colors = theme::colors(cx);
    div()
        .h(px(SEARCH_BOX_HEIGHT))
        .px(tokens::spacing::SM)
        .rounded(tokens::radius::CONTROL)
        .border_1()
        .border_color(if focused {
            colors.focus_outline
        } else {
            colors.border_floating
        })
        .bg(gpui::rgba(0x00000000))
        .flex()
        .items_center()
        .gap(tokens::spacing::SM)
        .overflow_hidden()
        .text_size(tokens::typography::FONT_BODY)
        .text_color(colors.text_primary)
}
