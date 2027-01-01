mod capabilities;
mod detail;
mod list;

use crate::view::features::settings::*;
use gpui::{Context, div, px};
use sf_ui_kit::tokens;

impl SettingsFeature {
    pub(super) fn render_extensions_view(&mut self, cx: &mut Context<Self>) -> gpui::Div {
        let entries = self
            .extension
            .as_ref()
            .and_then(|session| session.snapshot())
            .map(|snapshot| snapshot.extensions().to_vec())
            .unwrap_or_default();
        let query = self.extensions_query.trim().to_lowercase();
        let filtered = entries
            .iter()
            .filter(|entry| !entry.incompatible && self.extension_matches_query(entry, &query))
            .cloned()
            .collect::<Vec<_>>();
        let selected_id = self
            .extensions_selected
            .as_ref()
            .filter(|id| filtered.iter().any(|entry| entry.id == **id))
            .cloned()
            .or_else(|| filtered.first().map(|entry| entry.id.clone()));
        let selected = selected_id
            .as_ref()
            .and_then(|id| filtered.iter().find(|entry| entry.id == *id))
            .cloned();
        let search = self.extensions_search.clone();

        div()
            .size_full()
            .min_h(px(0.0))
            .flex()
            .flex_col()
            .child(div().h(tokens::size::TAB_HEIGHT).w_full().flex_shrink_0())
            .child(
                div()
                    .w_full()
                    .min_h(px(0.0))
                    .flex_1()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap_4()
                    .pt_8()
                    .child(
                        div()
                            .w_full()
                            .max_w(tokens::size::WORKBENCH_WIDE_BLOCK_WIDTH)
                            .min_h(px(0.0))
                            .flex_1()
                            .flex()
                            .flex_col()
                            .gap_4()
                            .child(crate::view::components::form::search_header(
                                None,
                                search
                                    .map(|search| search.into_any_element())
                                    .unwrap_or_else(|| div().into_any_element()),
                            ))
                            .child(
                                div()
                                    .w_full()
                                    .min_h(px(0.0))
                                    .flex_1()
                                    .flex()
                                    .gap_6()
                                    .child(
                                        div()
                                            .w(tokens::size::NARROW_PANEL_WIDTH)
                                            .h_full()
                                            .min_h(px(0.0))
                                            .flex_shrink_0()
                                            .flex()
                                            .flex_col()
                                            .child(self.render_extensions_view_list(
                                                &filtered,
                                                selected_id.as_deref(),
                                                cx,
                                            )),
                                    )
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w(px(0.0))
                                            .max_w(tokens::size::WORKBENCH_DETAIL_WIDTH)
                                            .h_full()
                                            .min_h(px(0.0))
                                            .flex()
                                            .flex_col()
                                            .child(self.render_extensions_view_detail(
                                                selected.as_ref(),
                                                cx,
                                            )),
                                    ),
                            ),
                    ),
            )
    }
}
