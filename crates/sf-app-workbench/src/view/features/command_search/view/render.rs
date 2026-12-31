use super::text_element::SearchTextElement;
use super::*;
use crate::view::components::{MenuItemSpec, MenuRowSize, empty_state, form, menu_row};
use sf_ui_kit::tokens;

impl Render for QuickSearch {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let keymap = crate::view::keymap::KeymapRegistry::active(cx);
        let rows = self
            .matches
            .iter()
            .cloned()
            .map(|mut item| {
                item.shortcut = keymap.shortcut_label(&item.command);
                item
            })
            .enumerate()
            .collect::<Vec<_>>();
        let colors = theme::colors(cx);
        let empty_message = if self.universal && !self.category.available() {
            self.t("quick-search.unavailable")
        } else if self.universal {
            self.t("quick-search.no-results")
        } else {
            "No matching commands".to_owned()
        };
        let show_empty = rows.is_empty() && self.path_title.is_none();
        let results_height = if show_empty {
            96.0
        } else {
            (rows.len() as f32 * 30.0 + 8.0).min(336.0)
        };

        div()
            .w_full()
            .min_h(px(0.0))
            .flex()
            .flex_col()
            .key_context("QuickSearch")
            .track_focus(&self.focus_handle())
            .on_action(cx.listener(Self::backspace))
            .on_action(cx.listener(Self::delete))
            .on_action(cx.listener(Self::left))
            .on_action(cx.listener(Self::right))
            .on_action(cx.listener(Self::select_all))
            .on_action(cx.listener(Self::home))
            .on_action(cx.listener(Self::end))
            .on_action(cx.listener(Self::previous))
            .on_action(cx.listener(Self::next))
            .on_action(cx.listener(Self::confirm))
            .on_action(cx.listener(Self::dismiss))
            .when(self.universal, |view| {
                view.child(
                    div()
                        .flex()
                        .flex_shrink_0()
                        .items_center()
                        .gap(tokens::spacing::XS)
                        .px(px(6.0))
                        .pt(px(6.0))
                        .children(SearchCategory::ALL.into_iter().map(|category| {
                            let active = self.category == category;
                            let available = category.available();
                            let tab = div()
                                .id(gpui::ElementId::Name(category.label().into()))
                                .h(tokens::size::TAB_HEIGHT)
                                .px(tokens::spacing::MD)
                                .rounded(tokens::radius::CONTROL)
                                .border_1()
                                .border_color(if active && available {
                                    colors.border_default
                                } else {
                                    gpui::rgba(0x00000000)
                                })
                                .text_size(tokens::typography::FONT_BODY)
                                .line_height(tokens::typography::LINE_HEIGHT_BODY)
                                .when(active && available, |tab| {
                                    tab.bg(colors.selection_row).text_color(colors.text_primary)
                                })
                                .when(!available, |tab| tab.text_color(colors.text_tertiary))
                                .when(available && !active, |tab| {
                                    tab.text_color(colors.text_secondary)
                                        .cursor_pointer()
                                        .hover(move |style| {
                                            style
                                                .bg(colors.surface_hover)
                                                .text_color(colors.text_primary)
                                        })
                                })
                                .flex()
                                .items_center()
                                .child(self.t(category.label()));
                            if available {
                                tab.on_click(cx.listener(move |this, _, window, cx| {
                                    this.select_category(category, cx);
                                    crate::view::gpui_compat::focus(window, &this.focus_handle, cx);
                                }))
                            } else {
                                tab
                            }
                        })),
                )
            })
            .when_some(self.path_title.clone(), |view, title| {
                view.child(div().px(px(6.0)).pt(px(6.0)).child(title))
            })
            .child(
                div()
                    .px(px(6.0))
                    .pt(tokens::spacing::XS)
                    .pb(tokens::spacing::XS)
                    .child(
                        form::search_field_frame(self.focus_handle().is_focused(window), false, cx)
                            .cursor(CursorStyle::IBeam)
                            .on_mouse_down(MouseButton::Left, cx.listener(Self::mouse_down))
                            .child(
                                div()
                                    .flex_shrink_0()
                                    .text_color(colors.text_secondary)
                                    .child(Icon::new(IconName::Search).size(px(16.0))),
                            )
                            .child(
                                div()
                                    .min_w(px(0.0))
                                    .flex_1()
                                    .child(SearchTextElement { input: cx.entity() }),
                            ),
                    ),
            )
            .child(
                div().h(px(results_height)).flex_shrink_0().child(
                    scroll_viewport(
                        "quick-search-results",
                        ScrollAxis::Vertical,
                        &self.results_scroll,
                        div()
                            .px(tokens::spacing::XS)
                            .pb(tokens::spacing::XS)
                            .flex()
                            .flex_col()
                            .when(show_empty, |results| {
                                results.child(
                                    empty_state(
                                        Icon::new(IconName::Search)
                                            .size(px(16.0))
                                            .color(colors.text_tertiary),
                                        empty_message,
                                        None,
                                        None,
                                        cx,
                                    )
                                    .px(tokens::spacing::MD)
                                    .py(px(12.0)),
                                )
                            })
                            .children(rows.into_iter().map(|(index, item)| {
                                let selected = index == self.selected_index;
                                let icon = if item.icon.is_empty() {
                                    None
                                } else {
                                    Some(IconName::for_tool(&item.icon))
                                };
                                let shortcut = item.shortcut.clone();
                                let spec = MenuItemSpec {
                                    id: gpui::SharedString::from(format!(
                                        "quick-search-result-{index}"
                                    )),
                                    label: item.title.clone().into(),
                                    shortcut: (!shortcut.is_empty()).then(|| shortcut.into()),
                                    icon,
                                    enabled: true,
                                    selected,
                                    size: MenuRowSize::Menu,
                                    ..MenuItemSpec::default()
                                };
                                menu_row(spec, true, cx)
                                    .debug_selector(move || format!("quick-search-result-{index}"))
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        this.execute_index(index, window, cx);
                                    }))
                            })),
                        cx,
                    )
                    .max_h(px(336.0))
                    .flex_1()
                    .min_h(px(0.0)),
                ),
            )
            .child(sf_ui_kit::components::separator(cx).my(px(0.0)))
            .child(
                div()
                    .flex()
                    .flex_shrink_0()
                    .items_center()
                    .gap(tokens::spacing::MD)
                    .px(px(10.0))
                    .py(tokens::spacing::XS)
                    .text_size(tokens::typography::FONT_XS)
                    .text_color(colors.text_tertiary)
                    .child(format!("↑↓ {}", self.t("quick-search.hint-move")))
                    .child(format!(
                        "{} {}",
                        self.t("quick-search.key-enter"),
                        self.t("quick-search.hint-run")
                    ))
                    .child(format!(
                        "{} {}",
                        self.t("quick-search.key-esc"),
                        self.t("quick-search.hint-close")
                    )),
            )
    }
}

impl Focusable for QuickSearch {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}
