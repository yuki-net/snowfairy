mod detail;
mod list;

use crate::view::components::form;
use crate::view::features::extensions_fixtures::{
    build_sections, entries, first_of, normalize_query,
};
use crate::view::features::settings::*;
use gpui::{Context, div, px};
use sf_ui_kit::tokens;

impl SettingsFeature {
    pub(super) fn toggle_extension_enabled(&mut self, id: String, cx: &mut Context<Self>) {
        if let Some(index) = self
            .extensions_enabled
            .iter()
            .position(|enabled| enabled == &id)
        {
            self.extensions_enabled.remove(index);
        } else {
            self.extensions_enabled.push(id);
        }
        cx.notify();
    }

    pub(super) fn render_extensions_view(&mut self, cx: &mut Context<Self>) -> gpui::Div {
        let query = normalize_query(&self.extensions_query);
        let sections = build_sections(entries(), &query, &self.extensions_enabled);
        let selected = self
            .extensions_selected
            .as_ref()
            .and_then(|id| entries().iter().find(|entry| entry.id == *id).cloned())
            .or_else(|| first_of(&sections));
        let narrow = Self::is_narrow(self.extensions_body_width.get());
        let search = self.extensions_search.clone();
        let toggle = narrow.then(|| {
            form::search_header_toggle("extensions-nav-toggle", cx)
                .debug_selector(|| "extensions-nav-toggle".into())
                .on_click(cx.listener(|this, _, _, cx| {
                    this.extensions_list_open_narrow = !this.extensions_list_open_narrow;
                    cx.notify();
                }))
        });
        let search_row = form::search_header(
            toggle,
            div()
                .id("extensions-search")
                .debug_selector(|| "extensions-search".into())
                .child(
                    search
                        .map(|search| search.into_any_element())
                        .unwrap_or_else(|| div().into_any_element()),
                ),
        );
        let list_panel = div()
            .flex_shrink_0()
            .h_full()
            .min_h(px(0.0))
            .flex()
            .flex_col()
            .child(Self::fade_in(
                self.render_extensions_view_list(
                    &sections,
                    selected.as_ref().map(|entry| entry.id.as_str()),
                    cx,
                ),
                "extensions-list-panel",
            ));
        let detail_inner = self.render_extensions_view_detail(selected.as_ref(), cx);
        let body = if narrow && self.extensions_list_open_narrow {
            div()
                .w_full()
                .h_full()
                .min_w(px(0.0))
                .min_h(px(0.0))
                .flex()
                .child(list_panel.w_full())
        } else if narrow {
            div()
                .w_full()
                .h_full()
                .min_w(px(0.0))
                .min_h(px(0.0))
                .flex()
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .flex_1()
                        .min_w(px(0.0))
                        .min_h(px(0.0))
                        .child(Self::fade_in(detail_inner, "extensions-detail-panel")),
                )
        } else {
            div()
                .w_full()
                .h_full()
                .min_w(px(0.0))
                .min_h(px(0.0))
                .flex()
                .gap_6()
                .child(list_panel.w(tokens::size::NARROW_PANEL_WIDTH))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .flex_1()
                        .min_w(px(0.0))
                        .min_h(px(0.0))
                        .max_w(tokens::size::WORKBENCH_DETAIL_WIDTH)
                        .child(Self::fade_in(detail_inner, "extensions-detail-panel")),
                )
        };
        div()
            .size_full()
            .min_h(px(0.0))
            .flex()
            .flex_col()
            .child(div().h(tokens::size::TAB_HEIGHT).w_full().flex_shrink_0())
            .child(
                div()
                    .flex()
                    .min_h(px(0.0))
                    .w_full()
                    .min_w(px(0.0))
                    .flex_1()
                    .flex_col()
                    .items_center()
                    .gap(tokens::spacing::LG)
                    .pt_8()
                    .child(
                        div()
                            .flex()
                            .min_h(px(0.0))
                            .w_full()
                            .min_w(px(0.0))
                            .flex_1()
                            .flex_col()
                            .gap(tokens::spacing::LG)
                            .when(!narrow, |block| {
                                block.max_w(tokens::size::WORKBENCH_WIDE_BLOCK_WIDTH)
                            })
                            .child(search_row)
                            .child(
                                div()
                                    .min_h(px(0.0))
                                    .w_full()
                                    .min_w(px(0.0))
                                    .flex_1()
                                    .on_children_prepainted({
                                        let slot = self.extensions_body_width.clone();
                                        let entity = cx.entity();
                                        move |bounds, _, app| {
                                            let Some(frame) = bounds.first() else {
                                                return;
                                            };
                                            let previous = slot.replace(frame.size.width);
                                            if Self::is_narrow(previous)
                                                != Self::is_narrow(frame.size.width)
                                            {
                                                entity.update(app, |_, cx| cx.notify());
                                            }
                                        }
                                    })
                                    .child(body),
                            ),
                    ),
            )
    }
}
