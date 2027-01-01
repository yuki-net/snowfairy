use gpui::{App, Context, IntoElement, Render, Window, div, prelude::*, px};

use super::feature::{KeymapFeature, KeymapRowModel, localizer, translate};
use super::keystroke::keystroke_label;
use crate::view::components::{
    ButtonOptions, ButtonSize, ButtonVariant, ControlVariant, Icon, IconName, Popup,
    PopupPlacement, PopupScope, button_with, form, paint_control, scroll_items_viewport,
    visual_state,
};
use sf_ui_kit::{theme, tokens};

impl KeymapFeature {
    fn key_cap(binding: &str, boxed: bool, cx: &App) -> gpui::Div {
        let colors = theme::colors(cx);
        div()
            .flex_shrink_0()
            .rounded(tokens::radius::INSET)
            .px(px(6.0))
            .py(px(2.0))
            .text_size(tokens::typography::FONT_SM)
            .line_height(tokens::typography::LINE_HEIGHT_SM)
            .whitespace_nowrap()
            .text_color(colors.text_primary)
            .when(boxed, |cap| cap.bg(colors.surface_panel))
            .child(keystroke_label(binding))
    }

    fn bindings(
        bindings: &[String],
        boxed: bool,
        locale: &sf_ui_kit::localization::Localizer,
        cx: &App,
    ) -> gpui::Div {
        let colors = theme::colors(cx);
        if bindings.is_empty() {
            return div()
                .px(px(6.0))
                .py(px(2.0))
                .text_size(tokens::typography::FONT_SM)
                .line_height(tokens::typography::LINE_HEIGHT_SM)
                .text_color(colors.text_tertiary)
                .child(translate(locale, "keymap.row.unassigned"));
        }
        div()
            .flex_shrink_0()
            .flex()
            .items_center()
            .gap(px(4.0))
            .children(bindings.iter().enumerate().map(|(index, binding)| {
                div()
                    .flex()
                    .items_center()
                    .gap(px(4.0))
                    .when(index > 0, |row| {
                        row.child(
                            div()
                                .px(px(4.0))
                                .py(px(2.0))
                                .text_size(tokens::typography::FONT_XS)
                                .line_height(tokens::typography::LINE_HEIGHT_SM)
                                .text_color(colors.text_secondary)
                                .child(translate(locale, "keymap.row.or")),
                        )
                    })
                    .child(Self::key_cap(binding, boxed, cx))
            }))
    }

    fn render_row(
        &self,
        row: KeymapRowModel,
        locale: &sf_ui_kit::localization::Localizer,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let colors = theme::colors(cx);
        let selected = self.selected.as_deref() == Some(row.command_id.as_str());
        let menu_open = self.menu_command.as_deref() == Some(row.command_id.as_str());
        let paint = paint_control(
            ControlVariant::Band,
            visual_state(selected, false, false),
            cx,
        );
        let hover = paint.hover_background;
        let command = row.command_id.clone();
        let debug_id = row.command_id.clone();
        let content = div()
            .h_full()
            .w_full()
            .min_w(px(0.0))
            .flex()
            .items_center()
            .gap(tokens::spacing::SM)
            .pr(px(2.0))
            .pl(tokens::spacing::SM)
            .child(
                div()
                    .min_w(px(0.0))
                    .flex_1()
                    .truncate()
                    .text_size(tokens::typography::FONT_SM)
                    .line_height(tokens::typography::LINE_HEIGHT_SM)
                    .child(row.label.clone()),
            )
            .child(Self::bindings(&row.bindings, selected, locale, cx));
        let control = div()
            .id(gpui::SharedString::from(format!(
                "keymap-row-{}",
                row.command_id
            )))
            .debug_selector(move || debug_id.clone())
            .h(tokens::size::COMPACT_ROW_HEIGHT)
            .w_full()
            .min_w(px(0.0))
            .flex()
            .items_center()
            .rounded(tokens::radius::CONTROL)
            .border_1()
            .border_color(paint.border)
            .bg(paint.background)
            .text_color(paint.text)
            .when_some(hover, |control, hover| {
                control.hover(move |style| style.bg(hover))
            })
            .on_click(cx.listener(move |this, _, _, cx| {
                this.select_row(command.clone(), cx);
            }))
            .child(content);

        let group = format!("keymap-row-{}", row.command_id);
        let mut options = ButtonOptions::new(ButtonSize::Xs);
        options.variant = ButtonVariant::Ghost;
        options.icon_only = true;
        let menu_button = button_with(
            gpui::ElementId::Name(format!("keymap-menu-{}", row.command_id).into()),
            Icon::new(IconName::EllipsisVertical)
                .size(px(14.0))
                .color(colors.text_secondary),
            options,
            cx,
        )
        .when(!selected && !menu_open, |button| {
            button
                .opacity(0.0)
                .group_hover(group.clone(), |style| style.opacity(1.0))
        })
        .on_click(cx.listener({
            let command = row.command_id.clone();
            move |this, _, _, cx| this.open_menu(command.clone(), cx)
        }));
        let popup = Popup::new(menu_button, PopupPlacement::BelowEnd, PopupScope::default())
            .offset_y(px(4.0))
            .on_dismiss(cx.listener(|this, _: &(), _, cx| this.close_menu(cx)))
            .when(menu_open, |popup| {
                popup.content(self.row_menu(&row, locale, cx))
            });

        div()
            .group(group)
            .w_full()
            .min_w(px(0.0))
            .flex()
            .items_center()
            .gap(px(4.0))
            .child(
                div()
                    .h(tokens::size::COMPACT_ROW_HEIGHT)
                    .min_w(px(0.0))
                    .flex()
                    .flex_1()
                    .child(control),
            )
            .child(
                div()
                    .w(px(24.0))
                    .flex_shrink_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(popup),
            )
    }
}

impl Render for KeymapFeature {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let locale = localizer(cx);
        let rows = self.rows(&locale, cx);
        let list_items = if rows.is_empty() {
            vec![
                div().px(px(4.0)).py(px(8.0)).child(
                    div()
                        .text_size(tokens::typography::FONT_BODY)
                        .line_height(px(20.0))
                        .text_color(theme::colors(cx).text_tertiary)
                        .child(translate(&locale, "keymap.search.empty")),
                ),
            ]
        } else {
            let mut list = div()
                .w_full()
                .flex_shrink_0()
                .flex()
                .flex_col()
                .gap(px(2.0))
                .pb(tokens::spacing::LG);
            for row in rows {
                list = list.child(self.render_row(row, &locale, cx));
            }
            vec![list]
        };
        let on_scroll = |_: &gpui::ScrollWheelEvent, _: &mut Window, _: &mut App| {};
        let list = div()
            .h_full()
            .min_h(px(0.0))
            .w_full()
            .min_w(px(0.0))
            .flex()
            .flex_col()
            .child(
                scroll_items_viewport(
                    "keymap-list-scroll",
                    &self.scroll,
                    list_items,
                    px(0.0),
                    on_scroll,
                    cx,
                )
                .flex_1()
                .min_h(px(0.0)),
            );
        let search = form::search_header(
            None,
            div()
                .id("keymap-search")
                .debug_selector(|| "keymap-search".into())
                .child(self.search.clone()),
        );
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
                            .max_w(tokens::size::WORKBENCH_BLOCK_WIDTH)
                            .child(search)
                            .child(list),
                    ),
            )
    }
}
