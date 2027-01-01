//! 設定画面などの入力フォームで共有する行・枠・チェックボックス・説明の印。

use gpui::{AnyElement, App, ClickEvent, Div, SharedString, Stateful, Window, div, prelude::*, px};

use super::{
    ButtonOptions, ButtonSize, ButtonVariant, Icon, IconName, Popup, PopupPlacement, PopupScope,
    SurfaceVariant, button_with, surface,
};
use crate::{view::theme, view::tokens};

/// 入力枠と候補枠の高さ。見出しと上下中央で揃える。
pub const CONTROL_HEIGHT: f32 = 32.0;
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

/// チェックボックス単体の見た目。ラベルを外側に置くときに使う。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckboxTone {
    Row,
    Bar,
}

pub fn checkbox_indicator(
    checked: bool,
    indeterminate: bool,
    tone: CheckboxTone,
    align_top: bool,
    cx: &App,
) -> Div {
    let colors = theme::colors(cx);
    let active = checked || indeterminate;
    let border = if active {
        colors.accent_base
    } else if tone == CheckboxTone::Bar {
        colors.border_floating
    } else {
        colors.border_default
    };
    div()
        .when(align_top, |box_| box_.mt(px(2.0)))
        .size(px(16.0))
        .flex_shrink_0()
        .flex()
        .items_center()
        .justify_center()
        .rounded(tokens::radius::INSET)
        .border_1()
        .border_color(border)
        .when(active, |box_| box_.bg(colors.accent_base))
        .when(checked && !indeterminate, |box_| {
            box_.child(
                Icon::new(IconName::Check)
                    .size(tokens::size::ICON_SM)
                    .color(colors.accent_on_accent),
            )
        })
        .when(!checked && indeterminate, |box_| {
            box_.child(
                div()
                    .h(px(2.0))
                    .w(px(8.0))
                    .rounded_full()
                    .bg(colors.accent_on_accent),
            )
        })
}

/// 状態表示だけを担うチェックボックス。行全体をクリック可能にする場合は [`checkbox_row`] を使う。
pub fn checkbox(
    id: String,
    checked: bool,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    cx: &App,
) -> Stateful<Div> {
    div()
        .id(SharedString::from(id.clone()))
        .debug_selector(move || id)
        .size(px(20.0))
        .flex_shrink_0()
        .flex()
        .items_center()
        .justify_center()
        .rounded(tokens::radius::CONTROL)
        .cursor_pointer()
        .child(checkbox_indicator(
            checked,
            false,
            CheckboxTone::Row,
            false,
            cx,
        ))
        .on_click(on_click)
}

/// 行全体をクリック可能にするチェックボックスの見た目と状態。
#[derive(Default)]
pub struct CheckboxRowOptions {
    pub checked: bool,
    pub indeterminate: bool,
    pub align_top: bool,
    pub description: Option<SharedString>,
    pub leading: Option<AnyElement>,
}

/// ラベルと説明を持ち、行全体が当たり判定になるチェックボックス。
pub fn checkbox_row(
    id: impl Into<gpui::ElementId>,
    options: CheckboxRowOptions,
    label: impl IntoElement,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    cx: &App,
) -> Stateful<Div> {
    let colors = theme::colors(cx);
    let CheckboxRowOptions {
        checked,
        indeterminate,
        align_top,
        description,
        leading,
    } = options;
    let mut row = div()
        .id(id)
        .w_full()
        .flex()
        .items_start()
        .gap(tokens::spacing::SM)
        .px(tokens::spacing::XS)
        .py(tokens::spacing::XXS)
        .rounded(tokens::radius::CONTROL)
        .border_1()
        .border_color(gpui::rgba(0x00000000))
        .hover(move |style| style.bg(colors.surface_hover))
        .cursor_pointer()
        .on_click(on_click)
        .child(checkbox_indicator(
            checked,
            indeterminate,
            CheckboxTone::Row,
            align_top,
            cx,
        ));
    let mut label_column = div().flex().min_w(px(0.0)).flex_col().gap(px(2.0)).child(
        div()
            .flex()
            .min_w(px(0.0))
            .items_center()
            .gap(px(6.0))
            .text_size(tokens::typography::FONT_SM)
            .line_height(tokens::typography::LINE_HEIGHT_SM)
            .text_color(colors.text_primary)
            .when_some(leading, |line, leading| line.child(leading))
            .child(label),
    );
    if let Some(description) = description {
        label_column = label_column.child(
            div()
                .text_size(tokens::typography::FONT_CAPTION)
                .line_height(tokens::typography::LINE_HEIGHT_CAPTION)
                .text_color(colors.text_secondary)
                .child(description),
        );
    }
    row = row.child(label_column);
    row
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
        .h(tokens::size::BUTTON_FIELD)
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
    on_hover: impl Fn(&bool, &mut Window, &mut App) + 'static,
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
        .text_color(colors.text_tertiary)
        .child(
            Icon::new(IconName::Info)
                .size(px(12.0))
                .color(colors.text_tertiary),
        )
        .on_hover(on_hover);
    let text = text.into();
    Popup::new(trigger, PopupPlacement::BelowStart, PopupScope::default())
        .offset_y(px(6.0))
        .on_dismiss(on_dismiss)
        .when(open, |popup| {
            popup.content(
                surface(SurfaceVariant::Popover, cx)
                    .max_w(px(300.0))
                    .px(tokens::spacing::SM)
                    .py(tokens::spacing::XS)
                    .text_size(tokens::typography::FONT_CAPTION)
                    .line_height(tokens::typography::LINE_HEIGHT_CAPTION)
                    .whitespace_normal()
                    .text_color(colors.text_primary)
                    .child(text),
            )
        })
}

/// 検索欄の共通の枠。既定は透明な面、filled は一段上がった面を使う。
pub fn search_field_frame(focused: bool, filled: bool, cx: &App) -> Div {
    let colors = theme::colors(cx);
    let border = if focused {
        colors.focus_outline
    } else if filled {
        colors.border_default
    } else {
        colors.border_floating
    };
    let background = if filled {
        colors.surface_raised
    } else {
        gpui::rgba(0x00000000)
    };
    div()
        .h(px(36.0))
        .px(tokens::spacing::SM)
        .rounded(tokens::radius::CONTROL)
        .border_1()
        .border_color(border)
        .bg(background)
        .text_size(tokens::typography::FONT_BODY)
        .text_color(colors.text_primary)
        .flex()
        .items_center()
        .gap(tokens::spacing::SM)
        .overflow_hidden()
}

/// ダイアログや設定の入力欄を包む枠。フォーカス枠と余白を 1 か所で揃える。
pub fn text_field_frame(cx: &App) -> Div {
    let colors = theme::colors(cx);
    div()
        .h(tokens::size::BUTTON_FIELD)
        .min_w(px(0.0))
        .px(tokens::spacing::MD)
        .rounded(tokens::radius::CONTROL)
        .border_1()
        .border_color(colors.focus_outline)
        .bg(colors.surface_floating)
        .flex()
        .items_center()
}

/// Popup 用の枠も持たない検索表示。検索欄の見た目を 1 か所で揃える。
pub fn plain_search_frame(cx: &App) -> Div {
    let colors = theme::colors(cx);
    div()
        .flex()
        .items_center()
        .px(px(6.0))
        .py(tokens::spacing::SM)
        .gap(px(6.0))
        .text_size(tokens::typography::FONT_SM)
        .line_height(tokens::typography::LINE_HEIGHT_SM)
        .text_color(colors.text_primary)
}

/// 一覧上部の検索ヘッダー。狭いときの開閉ボタンは左に置く。
pub fn search_header(toggle: Option<Stateful<Div>>, search: impl IntoElement) -> Div {
    div()
        .w_full()
        .flex_shrink_0()
        .flex()
        .items_center()
        .gap(tokens::spacing::SM)
        .when_some(toggle, |row, toggle| row.child(toggle))
        .child(div().flex_1().min_w(px(0.0)).child(search))
}

/// 検索ヘッダーの狭幅トグル。ghost の icon-only ボタン。
pub fn search_header_toggle(id: impl Into<gpui::ElementId>, cx: &App) -> Stateful<Div> {
    let mut options = ButtonOptions::new(ButtonSize::Md);
    options.variant = ButtonVariant::Ghost;
    options.icon_only = true;
    button_with(
        id,
        Icon::new(IconName::PanelLeft).size(tokens::size::ICON_MD),
        options,
        cx,
    )
}
