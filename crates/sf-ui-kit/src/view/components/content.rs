//! 設定画面などの本文で共有する文字・カード・文字ボタン。

use gpui::{App, Div, ElementId, FontWeight, Stateful, div, prelude::*, px};

use crate::{view::theme, view::tokens};

/// 本文の文字の役割。大きさ・太さ・色の組を 1 か所で持つ。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextStyle {
    /// カテゴリの大見出し。
    Title,
    /// ページの見出し。
    PageTitle,
    /// 設定ページの見出し。
    Heading,
    /// ページ内の小見出し。
    Subheading,
    /// 一覧の項目名。
    Body,
    /// 項目が無いときの案内。
    BodyMuted,
    /// 値や短い本文。
    Label,
    /// 補足の説明。
    Muted,
    /// 強めた短い本文。
    Strong,
    /// 状態などの小さな補足。
    Caption,
    /// 小さな本文。
    Small,
    /// 押せる文字。
    Link,
    /// 一覧の上の短い案内。
    Hint,
    /// キー操作の表記。
    Shortcut,
    /// 一覧の行の識別子など、最も小さな補足。
    Tiny,
}

/// 役割に合わせた文字。
pub fn text(style: TextStyle, content: impl IntoElement, cx: &App) -> Div {
    use tokens::typography as font;
    let colors = theme::colors(cx);
    let (size, weight, color) = match style {
        TextStyle::Title => (
            font::FONT_TITLE,
            Some(FontWeight::BOLD),
            colors.text_primary,
        ),
        TextStyle::PageTitle => (font::FONT_LG, Some(FontWeight::BOLD), colors.text_primary),
        TextStyle::Heading => (
            font::FONT_HEADING,
            Some(FontWeight::SEMIBOLD),
            colors.text_primary,
        ),
        TextStyle::Subheading => (
            font::FONT_MD,
            Some(FontWeight::SEMIBOLD),
            colors.text_primary,
        ),
        TextStyle::Body => (font::FONT_BODY, None, colors.text_primary),
        TextStyle::BodyMuted => (font::FONT_BODY, None, colors.text_tertiary),
        TextStyle::Label => (font::FONT_SM, None, colors.text_primary),
        TextStyle::Muted => (font::FONT_SM, None, colors.text_tertiary),
        TextStyle::Strong => (
            font::FONT_SM,
            Some(FontWeight::SEMIBOLD),
            colors.text_primary,
        ),
        TextStyle::Caption => (font::FONT_CAPTION, None, colors.text_tertiary),
        TextStyle::Small => (font::FONT_CAPTION, None, colors.text_primary),
        TextStyle::Link => (font::FONT_SM, None, colors.accent_text),
        TextStyle::Hint => (font::FONT_XS, None, colors.text_tertiary),
        TextStyle::Shortcut => (font::FONT_XS, None, colors.text_secondary),
        TextStyle::Tiny => (font::FONT_XXS, None, colors.text_tertiary),
    };
    div()
        .text_size(size)
        .when_some(weight, |text, weight| text.font_weight(weight))
        .text_color(color)
        .child(content)
}

/// 項目をまとめる面。
pub fn card(cx: &App) -> Div {
    div()
        .px(tokens::spacing::LG)
        .py(tokens::spacing::MD)
        .rounded(tokens::radius::SURFACE)
        .bg(theme::colors(cx).surface_raised)
        .flex()
        .flex_col()
        .gap(tokens::spacing::LG)
}

/// 枠線つきの `card`。
pub fn outlined_card(cx: &App) -> Div {
    card(cx)
        .border_1()
        .border_color(theme::colors(cx).border_default)
}

/// 文字ボタンの見た目。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ButtonTone {
    /// 通常の面。
    Filled,
    /// 選ばれている候補。
    Selected,
    /// 枠線つき。
    Outlined,
    /// カードの上に置く控えめな面。
    Subtle,
    /// 面を持たない。
    Quiet,
}

/// 文字のボタン。`enabled` が偽なら文字を薄くし、押し先は呼び出し側が付けない。
pub fn text_button(
    id: impl Into<ElementId>,
    label: impl IntoElement,
    tone: ButtonTone,
    enabled: bool,
    cx: &App,
) -> Stateful<Div> {
    let colors = theme::colors(cx);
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
        .rounded(tokens::radius::BUTTON)
        .border_1()
        .border_color(gpui::rgba(0x00000000))
        .gap(tokens::spacing::XS)
        .text_size(tokens::typography::FONT_XS)
        .text_color(if enabled {
            colors.text_primary
        } else {
            colors.text_tertiary
        })
        .map(|button| match tone {
            ButtonTone::Filled => button
                .bg(colors.surface_raised)
                .hover(move |style| style.bg(colors.surface_hover)),
            ButtonTone::Selected => button
                .border_color(colors.accent_base)
                .bg(colors.selection_row),
            ButtonTone::Outlined => button
                .border_color(colors.border_default)
                .bg(colors.surface_raised)
                .text_color(colors.text_secondary)
                .when(enabled, |button| {
                    button.hover(move |style| {
                        style
                            .bg(colors.surface_hover)
                            .text_color(colors.text_primary)
                    })
                }),
            ButtonTone::Subtle => button
                .bg(colors.surface_raised)
                .hover(move |style| style.bg(colors.surface_hover)),
            ButtonTone::Quiet => button
                .text_color(colors.text_secondary)
                .when(enabled, |button| {
                    button.hover(move |style| {
                        style
                            .bg(colors.surface_hover)
                            .text_color(colors.text_primary)
                    })
                }),
        })
        .when(enabled, |button| button.cursor_pointer())
        .child(label)
}

/// 押せない小さな印。
pub fn badge(id: impl Into<ElementId>, label: impl IntoElement, cx: &App) -> Stateful<Div> {
    let colors = theme::colors(cx);
    div()
        .id(id)
        .px(px(6.0))
        .py(tokens::spacing::XXS)
        .rounded(tokens::radius::CONTROL)
        .border_1()
        .border_color(colors.border_default)
        .text_size(tokens::typography::FONT_XS)
        .text_color(colors.text_secondary)
        .child(label)
}

/// 横に並べて 1 つを選ぶタブ。選ばれていないものだけ hover で背景を変える。
pub fn tab_chip(
    id: impl Into<ElementId>,
    label: impl IntoElement,
    active: bool,
    cx: &App,
) -> Stateful<Div> {
    let colors = theme::colors(cx);
    div()
        .id(id)
        .px_3()
        .py_1()
        .rounded(tokens::radius::BUTTON)
        .cursor_pointer()
        .text_size(tokens::typography::FONT_BODY)
        .text_color(colors.text_primary)
        .when(active, |tab| tab.bg(colors.selection_row))
        .when(!active, |tab| {
            tab.hover(move |style| style.bg(colors.surface_hover))
        })
        .child(label)
}

/// 本文の上に置く 1 行の案内。状態の文と操作ボタンを横に並べる。
pub fn info_bar(cx: &App) -> Div {
    let colors = theme::colors(cx);
    div()
        .flex()
        .items_center()
        .gap_2()
        .px_3()
        .py_1()
        .bg(colors.surface_raised)
        .text_size(tokens::typography::FONT_CAPTION)
        .text_color(colors.text_secondary)
}
