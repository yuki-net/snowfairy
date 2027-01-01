use gpui::{App, Div, ElementId, div, prelude::*, px};

use super::{Inline, MarkdownBlock, TableAlign, parse_inline, parse_markdown};
use crate::view::components::{
    ButtonOptions, ButtonSize, ButtonVariant, Icon, IconName, button_with,
};
use crate::view::{theme, tokens};

fn inline_nodes(nodes: &[Inline], cx: &App) -> Div {
    let colors = theme::colors(cx);
    div()
        .flex()
        .flex_wrap()
        .items_center()
        .min_w(px(0.0))
        .children(nodes.iter().map(|node| {
            match node {
                Inline::Text(text) => div()
                    .min_w(px(0.0))
                    .text_size(tokens::typography::FONT_BODY)
                    .line_height(tokens::typography::LINE_HEIGHT_BODY)
                    .text_color(colors.text_primary)
                    .child(text.clone())
                    .into_any_element(),
                Inline::Code(text) => div()
                    .flex_shrink_0()
                    .rounded(tokens::radius::INSET)
                    .bg(colors.surface_selected)
                    .px(px(6.0))
                    .py(px(2.0))
                    .font_family("Cascadia Mono")
                    .text_size(tokens::typography::FONT_SM)
                    .line_height(tokens::typography::LINE_HEIGHT_SM)
                    .text_color(colors.text_primary)
                    .child(text.clone())
                    .into_any_element(),
                Inline::Strong(text) => div()
                    .flex_shrink_0()
                    .text_size(tokens::typography::FONT_BODY)
                    .line_height(tokens::typography::LINE_HEIGHT_BODY)
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .text_color(colors.text_primary)
                    .child(text.clone())
                    .into_any_element(),
                Inline::Link { text, href } => {
                    let url = href.clone();
                    div()
                        .id(ElementId::Name(format!("md-link-{}", href).into()))
                        .flex_shrink_0()
                        .cursor_pointer()
                        .text_size(tokens::typography::FONT_BODY)
                        .line_height(tokens::typography::LINE_HEIGHT_BODY)
                        .text_color(colors.accent_base)
                        .underline()
                        .hover(move |style| style.text_color(colors.accent_text))
                        .on_click(move |_, _, cx| cx.open_url(&url))
                        .child(text.clone())
                        .into_any_element()
                }
            }
        }))
}

fn code_block(lang: &str, lines: &[String], cx: &App) -> Div {
    let colors = theme::colors(cx);
    let code = lines.join("\n");
    let copy = code.clone();
    let mut options = ButtonOptions::new(ButtonSize::TwoXs);
    options.variant = ButtonVariant::Ghost;
    options.icon_only = true;
    let copy_button = button_with(
        ElementId::Name(format!("markdown-copy-{}", code.len()).into()),
        Icon::new(IconName::Copy)
            .size(px(12.0))
            .color(colors.text_secondary),
        options,
        cx,
    )
    .on_click(move |_, _, cx| {
        cx.write_to_clipboard(gpui::ClipboardItem::new_string(copy.clone()));
    });
    let header = div()
        .h(px(28.0))
        .flex_shrink_0()
        .flex()
        .items_center()
        .justify_between()
        .pr(px(6.0))
        .pl(px(12.0))
        .text_size(tokens::typography::FONT_CAPTION)
        .line_height(tokens::typography::LINE_HEIGHT_CAPTION)
        .text_color(colors.text_secondary)
        .child(
            div()
                .font_weight(gpui::FontWeight::MEDIUM)
                .child(if lang.is_empty() { "text" } else { lang }.to_owned()),
        )
        .child(copy_button);
    let body = if lines.is_empty() {
        div().text_color(colors.text_tertiary).child(" ")
    } else {
        div()
            .flex()
            .flex_col()
            .children(lines.iter().enumerate().map(|(index, line)| {
                div()
                    .flex()
                    .child(
                        div()
                            .w(px(24.0))
                            .flex_shrink_0()
                            .pr(px(8.0))
                            .text_right()
                            .text_color(colors.text_tertiary)
                            .child((index + 1).to_string()),
                    )
                    .child(
                        div()
                            .whitespace_nowrap()
                            .child(if line.is_empty() { " " } else { line.as_str() }.to_owned()),
                    )
            }))
    };
    div()
        .my(px(4.0))
        .flex()
        .w_full()
        .flex_col()
        .overflow_hidden()
        .rounded(tokens::radius::SURFACE)
        .border_1()
        .border_color(colors.border_default)
        .bg(colors.surface_raised)
        .child(header)
        .child(
            div()
                .mx(px(8.0))
                .mb(px(8.0))
                .overflow_hidden()
                .rounded(tokens::radius::CONTROL)
                .bg(colors.surface_panel)
                .px(px(8.0))
                .py(px(8.0))
                .font_family("Cascadia Mono")
                .text_size(tokens::typography::FONT_SM)
                .line_height(tokens::typography::LINE_HEIGHT_SM)
                .text_color(colors.text_primary)
                .child(body),
        )
}

fn list_block(items: &[Vec<Inline>], ordered: bool, cx: &App) -> Div {
    let colors = theme::colors(cx);
    div()
        .flex()
        .w_full()
        .flex_col()
        .gap(px(6.0))
        .children(items.iter().enumerate().map(|(index, item)| {
            div()
                .flex()
                .gap(tokens::spacing::SM)
                .text_size(tokens::typography::FONT_BODY)
                .line_height(tokens::typography::LINE_HEIGHT_BODY)
                .text_color(colors.text_primary)
                .child(
                    div()
                        .w(tokens::spacing::LG)
                        .flex_shrink_0()
                        .text_right()
                        .text_color(colors.text_tertiary)
                        .child(if ordered {
                            format!("{}.", index + 1)
                        } else {
                            "•".to_owned()
                        }),
                )
                .child(div().min_w(px(0.0)).child(inline_nodes(item, cx)))
        }))
}

fn table_align_class(align: TableAlign) -> gpui::TextAlign {
    match align {
        TableAlign::Left => gpui::TextAlign::Left,
        TableAlign::Center => gpui::TextAlign::Center,
        TableAlign::Right => gpui::TextAlign::Right,
    }
}

fn table_block(
    align: &[TableAlign],
    header: &[Vec<Inline>],
    rows: &[Vec<Vec<Inline>>],
    cx: &App,
) -> Div {
    let colors = theme::colors(cx);
    let align_of = |index: usize| align.get(index).copied().unwrap_or(TableAlign::Left);
    let header_row = div()
        .flex()
        .children(header.iter().enumerate().map(|(index, cell)| {
            div()
                .flex_1()
                .min_w(px(0.0))
                .border_1()
                .border_color(colors.border_default)
                .px(tokens::spacing::MD)
                .py(tokens::spacing::SM)
                .text_align(table_align_class(align_of(index)))
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .child(inline_nodes(cell, cx))
        }));
    let body_rows = rows.iter().map(|row| {
        div()
            .flex()
            .children(row.iter().enumerate().map(|(index, cell)| {
                let colors = theme::colors(cx);
                div()
                    .flex_1()
                    .min_w(px(0.0))
                    .border_1()
                    .border_color(colors.border_default)
                    .px(tokens::spacing::MD)
                    .py(tokens::spacing::SM)
                    .text_align(table_align_class(align_of(index)))
                    .text_color(colors.text_secondary)
                    .child(inline_nodes(cell, cx))
            }))
    });
    div()
        .w_full()
        .overflow_hidden()
        .text_size(tokens::typography::FONT_BODY)
        .line_height(tokens::typography::LINE_HEIGHT_BODY)
        .child(header_row)
        .children(body_rows)
}

fn heading(level: usize, text: &str, first: bool, cx: &App) -> Div {
    let colors = theme::colors(cx);
    let (font_size, line_height, top) = match level {
        1 => (
            tokens::typography::FONT_TITLE,
            tokens::typography::LINE_HEIGHT_TITLE,
            8.0,
        ),
        2 => (
            tokens::typography::FONT_XL,
            tokens::typography::LINE_HEIGHT_XL,
            12.0,
        ),
        3 => (
            tokens::typography::FONT_HEADING,
            tokens::typography::LINE_HEIGHT_HEADING,
            4.0,
        ),
        _ => (
            tokens::typography::FONT_BODY,
            tokens::typography::LINE_HEIGHT_BODY,
            4.0,
        ),
    };
    div()
        .when(!first, |heading| heading.pt(px(top)))
        .font_weight(gpui::FontWeight::SEMIBOLD)
        .text_size(font_size)
        .line_height(line_height)
        .text_color(colors.text_primary)
        .child(inline_nodes(&parse_inline(text), cx))
}

fn block_view(block: &MarkdownBlock, index: usize, cx: &App) -> Div {
    let colors = theme::colors(cx);
    match block {
        MarkdownBlock::Heading { level, text } => heading(*level, text, index == 0, cx),
        MarkdownBlock::Paragraph { inline } => div().child(inline_nodes(inline, cx)),
        MarkdownBlock::List { ordered, items } => list_block(items, *ordered, cx),
        MarkdownBlock::Code { lang, lines } => code_block(lang, lines, cx),
        MarkdownBlock::Quote { inline } => div()
            .border_l_2()
            .border_color(colors.border_default)
            .pl(tokens::spacing::MD)
            .text_size(tokens::typography::FONT_BODY)
            .line_height(tokens::typography::LINE_HEIGHT_BODY)
            .text_color(colors.text_secondary)
            .child(inline_nodes(inline, cx)),
        MarkdownBlock::Table {
            align,
            header,
            rows,
        } => table_block(align, header, rows, cx),
        MarkdownBlock::Rule => div()
            .my(tokens::spacing::SM)
            .h(px(1.0))
            .w_full()
            .bg(colors.border_floating),
    }
}

/// README の文字列をブロック単位で描く。表とコードブロックまで対応する。
pub fn markdown_document(source: &str, cx: &App) -> Div {
    let blocks = parse_markdown(source);
    div()
        .flex()
        .w_full()
        .flex_col()
        .gap(tokens::spacing::MD)
        .children(
            blocks
                .iter()
                .enumerate()
                .map(|(index, block)| block_view(block, index, cx)),
        )
}
