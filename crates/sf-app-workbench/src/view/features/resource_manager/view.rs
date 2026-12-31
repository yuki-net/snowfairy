use gpui::{AnyElement, Context, Render, Window, div, prelude::*};
use sf_ui_kit::components::panel_ui;
use sf_ui_kit::{theme, tokens};

use super::ResourceManagerFeature;
use super::panel_ui::{panel_state, panel_tree};
use crate::view::features::{localizer, translate as tr};

impl Render for ResourceManagerFeature {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.state.snapshot.roots.is_empty() {
            return self.render_empty_panel(cx);
        }
        let state = panel_state(&self.state);
        let entity = cx.entity();
        panel_ui(
            panel_tree(),
            &state,
            move |event, _, cx| {
                entity.update(cx, |feature, cx| feature.on_panel_action(event, cx));
            },
            cx,
        )
    }
}

impl ResourceManagerFeature {
    fn render_empty_panel(&self, cx: &mut Context<Self>) -> AnyElement {
        let locale = localizer(cx);
        let colors = theme::colors(cx);
        let error = if self.state.messages.refresh.is_empty() {
            None
        } else {
            Some(self.state.messages.refresh.as_str())
        };
        let mut root = div()
            .flex()
            .flex_col()
            .gap(tokens::spacing::SM)
            .whitespace_nowrap()
            .text_color(colors.text_primary)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(tokens::spacing::SM)
                    .child(
                        div()
                            .text_size(tokens::typography::FONT_SM)
                            .line_height(tokens::typography::LINE_HEIGHT_SM)
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .child(tr(&locale, "processes.title")),
                    )
                    .child(
                        div()
                            .text_size(tokens::typography::FONT_SM)
                            .line_height(tokens::typography::LINE_HEIGHT_SM)
                            .text_color(colors.text_secondary)
                            .child(tr(&locale, "processes.owned-roots")),
                    ),
            )
            .child(
                div()
                    .text_size(tokens::typography::FONT_CAPTION)
                    .line_height(tokens::typography::LINE_HEIGHT_CAPTION)
                    .text_color(colors.text_secondary)
                    .child(tr(&locale, "processes.description")),
            );
        if let Some(error) = error {
            let text = if error == "process registry is unavailable for this connection" {
                tr(&locale, "processes.unavailable")
            } else {
                error.to_owned()
            };
            root = root.child(
                div()
                    .debug_selector(|| "snowfairy.core.resources.refresh-status".into())
                    .text_size(tokens::typography::FONT_SM)
                    .line_height(tokens::typography::LINE_HEIGHT_SM)
                    .text_color(colors.status_danger_text)
                    .child(text),
            );
        }
        root.child(
            div()
                .debug_selector(|| "snowfairy.core.resources.empty".into())
                .text_size(tokens::typography::FONT_SM)
                .line_height(tokens::typography::LINE_HEIGHT_SM)
                .text_color(colors.text_secondary)
                .child(tr(&locale, "processes.empty")),
        )
        .into_any_element()
    }
}
