use super::*;

impl Shell {
    pub(super) fn chrome_customizer_placed(
        &self,
        selected: ChromeSurface,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let mut placed = div().flex().flex_col().gap_1();
        let mut placed_empty = true;
        for slot in self.shell.chrome.placed_slots(selected) {
            placed_empty = false;
            let label = self.chrome_slot_label(&slot);
            let icon = self.chrome_slot_icon(&slot);
            let region = self.t(match slot.region {
                ChromeRegion::Start => "chrome.region.start",
                ChromeRegion::Center => "chrome.region.center",
                ChromeRegion::End => "chrome.region.end",
            });
            let drag = DraggedChromeItem {
                id: slot.id.clone(),
            };
            let preview_label = label.clone();
            let drop_id = slot.id.clone();
            let surface = slot.surface;
            let slot_region = slot.region;
            let hide_id = slot.id.clone();
            let is_custom = matches!(slot.source, ChromeSlotSource::Custom(_));
            let remove_id = slot.id.clone();
            let remove_button = div()
                .id(ElementId::Name(format!("chrome-remove-{}", slot.id).into()))
                .px_1()
                .cursor(CursorStyle::PointingHand)
                .text_size(tokens::typography::FONT_XS)
                .text_color(theme::colors(cx).text_dangerous)
                .hover(|style| style.text_color(theme::colors(cx).text_primary))
                .on_click(cx.listener(move |this, _, _, cx| {
                    if this.shell.chrome.remove_custom_shortcut(&remove_id) {
                        cx.notify();
                    }
                }))
                .child(self.t("chrome.customize.remove-shortcut"));
            placed = placed.child(
                div()
                    .id(ElementId::Name(format!("chrome-placed-{}", slot.id).into()))
                    .debug_selector({
                        let id = slot.id.clone();
                        move || format!("chrome-placed-{id}")
                    })
                    .h(px(24.0))
                    .px_1()
                    .rounded(tokens::radius::CONTROL)
                    .flex()
                    .items_center()
                    .gap_1()
                    .cursor(CursorStyle::OpenHand)
                    .hover(|style| style.bg(theme::colors(cx).button_background_hover))
                    .on_drag(drag, move |_, _, _, cx| {
                        cx.new(|_| ChromeDragPreview {
                            label: preview_label.clone(),
                        })
                    })
                    .on_drop(
                        cx.listener(move |this, dragged: &DraggedChromeItem, _, cx| {
                            this.drop_chrome_item(
                                dragged,
                                surface,
                                slot_region,
                                Some(&drop_id),
                                cx,
                            );
                        }),
                    )
                    .child(Icon::new(icon).size(px(12.0)))
                    .child(div().flex_1().truncate().child(label))
                    .child(
                        div()
                            .text_size(tokens::typography::FONT_XS)
                            .text_color(theme::colors(cx).text_tertiary)
                            .child(region),
                    )
                    .child(
                        div()
                            .id(ElementId::Name(format!("chrome-hide-{}", slot.id).into()))
                            .cursor(CursorStyle::PointingHand)
                            .text_color(theme::colors(cx).text_secondary)
                            .hover(|style| style.text_color(theme::colors(cx).text_primary))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.hide_chrome_item(&hide_id, cx);
                            }))
                            .child(Icon::new(IconName::X).size(px(10.0))),
                    )
                    .when(is_custom, |row| row.child(remove_button)),
            );
        }
        if placed_empty {
            placed = placed.child(
                div()
                    .text_size(tokens::typography::FONT_XS)
                    .text_color(theme::colors(cx).text_tertiary)
                    .child(self.t("chrome.customize.empty-surface")),
            );
        }

        placed
    }

    pub(super) fn chrome_customizer_palette(
        &self,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let mut palette = div()
            .id("chrome-palette")
            .debug_selector(|| "chrome-palette".into())
            .min_h(px(36.0))
            .p_1()
            .rounded(tokens::radius::CONTROL)
            .border_1()
            .border_color(theme::colors(cx).border_default)
            .flex()
            .flex_col()
            .gap_1()
            .on_drop(cx.listener(|this, dragged: &DraggedChromeItem, _, cx| {
                this.hide_chrome_item(&dragged.id, cx);
            }));
        let mut palette_empty = true;
        for slot in self.shell.chrome.hidden_slots() {
            palette_empty = false;
            let label = self.chrome_slot_label(&slot);
            let icon = self.chrome_slot_icon(&slot);
            let drag = DraggedChromeItem {
                id: slot.id.clone(),
            };
            let preview_label = label.clone();
            let show_id = slot.id.clone();
            let is_custom = matches!(slot.source, ChromeSlotSource::Custom(_));
            let remove_id = slot.id.clone();
            let remove_button = div()
                .id(ElementId::Name(
                    format!("chrome-palette-remove-{}", slot.id).into(),
                ))
                .px_1()
                .cursor(CursorStyle::PointingHand)
                .text_size(tokens::typography::FONT_XS)
                .text_color(theme::colors(cx).text_dangerous)
                .hover(|style| style.text_color(theme::colors(cx).text_primary))
                .on_click(cx.listener(move |this, _, _, cx| {
                    if this.shell.chrome.remove_custom_shortcut(&remove_id) {
                        cx.notify();
                    }
                }))
                .child(self.t("chrome.customize.remove-shortcut"));
            palette = palette.child(
                div()
                    .id(ElementId::Name(
                        format!("chrome-palette-{}", slot.id).into(),
                    ))
                    .debug_selector({
                        let id = slot.id.clone();
                        move || format!("chrome-palette-{id}")
                    })
                    .h(px(24.0))
                    .px_1()
                    .rounded(tokens::radius::CONTROL)
                    .flex()
                    .items_center()
                    .gap_1()
                    .cursor(CursorStyle::OpenHand)
                    .hover(|style| style.bg(theme::colors(cx).button_background_hover))
                    .on_drag(drag, move |_, _, _, cx| {
                        cx.new(|_| ChromeDragPreview {
                            label: preview_label.clone(),
                        })
                    })
                    .child(Icon::new(icon).size(px(12.0)))
                    .child(div().flex_1().truncate().child(label))
                    .child(
                        div()
                            .id(ElementId::Name(format!("chrome-show-{}", slot.id).into()))
                            .cursor(CursorStyle::PointingHand)
                            .text_color(theme::colors(cx).text_secondary)
                            .hover(|style| style.text_color(theme::colors(cx).text_primary))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.show_chrome_item(&show_id, cx);
                            }))
                            .child("＋"),
                    )
                    .when(is_custom, |row| row.child(remove_button)),
            );
        }
        if palette_empty {
            palette = palette.child(
                div()
                    .text_size(tokens::typography::FONT_XS)
                    .text_color(theme::colors(cx).text_tertiary)
                    .child(self.t("chrome.customize.palette-empty")),
            );
        }

        palette
    }
}
