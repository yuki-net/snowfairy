use crate::view::components::{
    ButtonTone, Icon, IconName, ScrollAxis, scroll_viewport, text_button,
};
use crate::view::features::settings::*;
use gpui::{Context, CursorStyle, div, px};
use sf_ui_kit::{theme, tokens};

impl SettingsFeature {
    pub(super) fn extension_matches_query(
        &self,
        entry: &sf_app_core::state::HostExtension,
        query: &str,
    ) -> bool {
        if query.is_empty() {
            return true;
        }
        let status = match entry.active {
            Some(true) => self.t("settings.extensions.active"),
            Some(false) => self.t("settings.extensions.inactive"),
            None => self.t("settings.extensions.unknown"),
        };
        let bundled = self.t("settings.extensions.bundled");
        [
            entry.id.as_str(),
            entry.version.as_str(),
            status.as_str(),
            bundled.as_str(),
        ]
        .iter()
        .any(|field| field.to_lowercase().contains(query))
    }

    pub(super) fn render_extensions_view_list(
        &self,
        entries: &[sf_app_core::state::HostExtension],
        selected_id: Option<&str>,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let focused =
            sf_ui_kit::focus_scope::is_view_focused(crate::view::features::id::VIEW_EXTENSIONS, cx);
        let mut content = div().w_full().flex().flex_col().gap_2();
        if entries.is_empty() {
            let message = if self.extensions_query.trim().is_empty() {
                self.t("extensions.list.empty")
            } else {
                self.t("extensions.search.empty")
            };
            content = content.child(
                div()
                    .px(tokens::spacing::XS)
                    .py(tokens::spacing::SM)
                    .text_size(tokens::typography::FONT_BODY)
                    .text_color(theme::colors(cx).text_tertiary)
                    .child(message),
            );
        } else {
            content = content
                .child(self.render_extension_section_header(
                    "extensions.section.installed",
                    entries.len(),
                    cx,
                ))
                .children(entries.iter().enumerate().map(|(index, entry)| {
                    self.render_extensions_view_row(index, entry, selected_id, focused, cx)
                }));
        }
        scroll_viewport(
            "extensions-view-list-scroll",
            ScrollAxis::Vertical,
            &self.extensions_list_scroll,
            content,
            cx,
        )
        .size_full()
    }

    pub(super) fn render_extensions_view_row(
        &self,
        index: usize,
        entry: &sf_app_core::state::HostExtension,
        selected_id: Option<&str>,
        focused: bool,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let colors = theme::colors(cx);
        let selected = selected_id == Some(entry.id.as_str());
        let selected_focused = selected && focused;
        let entry_id = entry.id.clone();
        let current = match entry.active {
            Some(true) => self.t("settings.extensions.active"),
            Some(false) => self.t("settings.extensions.inactive"),
            None => self.t("settings.extensions.unknown"),
        };
        let subtitle = format!("v{} · {}", entry.version, current);
        let title_color = if selected_focused {
            colors.accent_on_accent
        } else {
            colors.text_primary
        };
        let sub_color = if selected_focused {
            colors.accent_on_accent
        } else {
            colors.text_secondary
        };
        let add_label = if entry.installed {
            None
        } else {
            Some(self.t("extensions.action.add"))
        };
        let mut row =
            div()
                .id(("extensions-view-row", index))
                .debug_selector({
                    let entry_id = entry_id.clone();
                    move || format!("extensions-view-row-{entry_id}")
                })
                .w_full()
                .min_w(px(0.0))
                .h(px(44.0))
                .pl(px(6.0))
                .pr(tokens::spacing::XS)
                .rounded(tokens::radius::CONTROL)
                .flex()
                .items_center()
                .gap_2()
                .cursor_pointer()
                .when(selected, |row| {
                    row.bg(if selected_focused {
                        colors.accent_base
                    } else {
                        colors.selection_row
                    })
                })
                .when(!selected, |row| {
                    row.hover(move |style| style.bg(colors.surface_hover))
                })
                .cursor(CursorStyle::PointingHand)
                .on_click(cx.listener({
                    let entry_id = entry.id.clone();
                    move |this, _, _, cx| {
                        this.extensions_selected = Some(entry_id.clone());
                        cx.notify();
                    }
                }))
                .child(
                    div()
                        .size(px(24.0))
                        .flex_shrink_0()
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(Icon::new(IconName::Blocks).size(px(16.0)).color(
                            if selected_focused {
                                colors.accent_on_accent
                            } else {
                                colors.text_secondary
                            },
                        )),
                )
                .child(
                    div()
                        .min_w(px(0.0))
                        .flex_1()
                        .flex()
                        .flex_col()
                        .child(
                            div()
                                .min_w(px(0.0))
                                .truncate()
                                .text_size(tokens::typography::FONT_BODY)
                                .line_height(tokens::typography::LINE_HEIGHT_SM)
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .text_color(title_color)
                                .child(entry.id.clone()),
                        )
                        .child(
                            div()
                                .min_w(px(0.0))
                                .truncate()
                                .text_size(tokens::typography::FONT_SM)
                                .line_height(tokens::typography::LINE_HEIGHT_SM)
                                .text_color(sub_color)
                                .child(subtitle),
                        ),
                );
        if let Some(label) = add_label {
            let id = entry.id.clone();
            row = row.child(
                div().flex_shrink_0().child(
                    text_button(
                        gpui::SharedString::from(format!("extensions-view-add-{id}")),
                        label,
                        ButtonTone::Filled,
                        true,
                        cx,
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.set_extension_enabled(id.clone(), true, cx)
                    })),
                ),
            );
        }
        row.into_any_element()
    }
}
