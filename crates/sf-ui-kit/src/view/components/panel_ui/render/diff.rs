//! unified diff の描画。行番号と追加・削除の色を付け、hunk 見出しに操作を置く。

use gpui::{AnyElement, div, prelude::*, px};
use sf_protocol::extension_ui::{UiActionEvent, UiDiff, UiItem, UiItemKey, UiNode};

use super::diff_rows::{DiffRow, diff_rows};
use super::*;

/// 1 件の差分で描く行の上限。超えた分は切り捨てて示す。
const MAX_DIFF_LINES: usize = 2000;
const MONO_FONT_FAMILY: &str = "Cascadia Mono";

impl Renderer<'_> {
    pub(super) fn diff(&self, node: &UiNode, diff: &UiDiff, item: Option<&UiItem>) -> AnyElement {
        let patch = self.text_value(&diff.patch, item);
        let element_id = self.element_id(node, item);
        let debug_id = element_id.to_string();
        let colors = theme::colors(self.cx);
        let parsed = diff_rows(&patch);
        let total = parsed.len();
        let mut body = div()
            .debug_selector(move || debug_id)
            .id(element_id)
            .flex()
            .flex_col()
            .w_full()
            .min_w(px(0.0))
            .font_family(MONO_FONT_FAMILY)
            .text_size(px(11.0));
        for row in parsed.into_iter().take(MAX_DIFF_LINES) {
            body = body.child(match row {
                DiffRow::Meta { text } => div()
                    .text_color(colors.text_secondary)
                    .child(text.to_owned())
                    .into_any_element(),
                DiffRow::Hunk { index, header } => {
                    let mut hunk = div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(6.0))
                        .bg(colors.surface_raised)
                        .child(
                            div()
                                .flex_1()
                                .min_w(px(0.0))
                                .text_color(colors.status_info_text)
                                .child(header.to_owned()),
                        );
                    if let Some(action) = &diff.action {
                        let key = match &diff.item {
                            Some(prefix) => format!("{prefix}#{index}"),
                            None => index.to_string(),
                        };
                        let event = UiActionEvent {
                            node: node.id.clone(),
                            action: action.clone(),
                            item: Some(UiItemKey::new(key)),
                            value: None,
                        };
                        let handler = self.handler.clone();
                        let label = diff.action_label.clone().unwrap_or_else(|| "Hunk".into());
                        let button_id =
                            SharedString::new(format!("{}/hunk-{index}", node.id.as_str()));
                        let debug_id = button_id.to_string();
                        hunk = hunk.child(
                            action_button_with_id(
                                button_id,
                                SharedString::new(label),
                                false,
                                self.cx,
                            )
                            .debug_selector(move || debug_id)
                            .on_click(move |_, window, cx| handler(event.clone(), window, cx)),
                        );
                    }
                    hunk.into_any_element()
                }
                DiffRow::Line { old, new, text } => {
                    let color = if text.starts_with('+') {
                        colors.status_positive_text
                    } else if text.starts_with('-') {
                        colors.status_danger_text
                    } else {
                        colors.text_secondary
                    };
                    div()
                        .flex()
                        .flex_row()
                        .items_start()
                        .w_full()
                        .min_w(px(0.0))
                        .child(self.line_number(old))
                        .child(self.line_number(new))
                        .child(
                            div()
                                .flex_1()
                                .min_w(px(0.0))
                                .text_color(color)
                                .child(text.to_owned()),
                        )
                        .into_any_element()
                }
            });
        }
        if total > MAX_DIFF_LINES {
            body = body.child(
                div()
                    .text_color(colors.text_secondary)
                    .child(format!("ほか {} 行", total - MAX_DIFF_LINES)),
            );
        }
        body.into_any_element()
    }

    fn line_number(&self, value: Option<usize>) -> gpui::Div {
        div()
            .w(px(34.0))
            .flex_shrink_0()
            .text_right()
            .mr_1()
            .text_color(theme::colors(self.cx).text_secondary)
            .child(value.map(|value| value.to_string()).unwrap_or_default())
    }
}
