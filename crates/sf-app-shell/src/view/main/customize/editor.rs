use super::*;
use crate::view::main::customize::ChromeDragPreview;
use sf_ui_kit::components::ControlVariant;
use sf_ui_kit::components::{
    ButtonOptions, ButtonSize, ButtonVariant, Icon, IconName, ScrollAxis, button_with,
    paint_control, scroll_viewport, visual_state,
};

const PALETTE_ITEMS: &[(&str, &str, &str)] = &[
    ("chrome.new-document", "command.new-document", "new-file"),
    ("chrome.open-document", "command.open-document", "files"),
    ("chrome.command-palette", "command.show-commands", "search"),
    (
        "chrome.start-terminal",
        "command.start-terminal",
        "terminal",
    ),
    ("chrome.tool-files", "view.files", "files"),
    ("chrome.tool-git", "view.git", "git"),
    ("chrome.tool-terminal", "view.terminal", "terminal"),
    ("chrome.tool-notifications", "view.notifications", "bell"),
];

impl Shell {
    fn render_customize_column_choice(
        &self,
        surface: &'static str,
        label_key: &'static str,
        value: u8,
        options: &[(u8, &'static str)],
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let colors = theme::colors(cx);
        let chrome_surface = match surface {
            "left" => ChromeSurface::LeftBar,
            "right" => ChromeSurface::RightBar,
            _ => ChromeSurface::BottomBar,
        };
        div()
            .flex()
            .items_center()
            .gap(px(6.0))
            .text_size(tokens::typography::FONT_CAPTION)
            .line_height(tokens::typography::LINE_HEIGHT_CAPTION)
            .text_color(colors.text_secondary)
            .child(self.t(label_key))
            .child(
                div()
                    .flex()
                    .gap(px(2.0))
                    .rounded(tokens::radius::CONTROL)
                    .border_1()
                    .border_color(colors.border_default)
                    .bg(colors.surface_canvas)
                    .p(px(2.0))
                    .children(options.iter().map(|(id, key)| {
                        let id = *id;
                        let selected = value == id;
                        let mut button_options = ButtonOptions::new(ButtonSize::Xs);
                        button_options.variant = ButtonVariant::Ghost;
                        button_options.selected = selected;
                        button_with(
                            ElementId::Name(format!("toolbar-columns-{surface}-{id}").into()),
                            self.t(key),
                            button_options,
                            cx,
                        )
                        .debug_selector(move || format!("toolbar-columns-{surface}-{id}"))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if this.shell.chrome.set_toolbar_columns(chrome_surface, id) {
                                cx.notify();
                            }
                        }))
                    })),
            )
    }

    fn render_customize_palette(&self, cx: &mut Context<Self>) -> gpui::Stateful<gpui::Div> {
        let colors = theme::colors(cx);
        let mut palette = div()
            .id("toolbar-palette")
            .debug_selector(|| "toolbar-palette".into())
            .flex()
            .flex_wrap()
            .gap(px(6.0))
            .min_h(px(56.0))
            .rounded(tokens::radius::SURFACE)
            .border_1()
            .border_color(colors.border_default)
            .bg(colors.surface_canvas)
            .p(px(10.0))
            .on_drop(cx.listener(|this, dragged: &DraggedChromeItem, _, cx| {
                this.hide_chrome_item(&dragged.id, cx);
            }));
        for (id, _label_key, icon) in PALETTE_ITEMS {
            let paint = paint_control(
                ControlVariant::Outline,
                visual_state(false, false, false),
                cx,
            );
            let hover = paint.hover_background;
            palette = palette.child(
                div()
                    .id(ElementId::Name(format!("toolbar-palette-{id}").into()))
                    .debug_selector({
                        let id = *id;
                        move || format!("toolbar-palette-{id}")
                    })
                    .w(px(36.0))
                    .h(px(36.0))
                    .rounded(tokens::radius::CONTROL)
                    .border_1()
                    .border_color(paint.border)
                    .bg(paint.background)
                    .when_some(hover, |card, hover| {
                        card.hover(move |style| style.bg(hover))
                    })
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_color(paint.text)
                    .child(
                        Icon::new(IconName::for_tool(icon))
                            .size(px(15.0))
                            .color(colors.text_secondary),
                    ),
            );
        }
        for slot in self.shell.chrome.hidden_slots() {
            let label = self.chrome_slot_label(&slot);
            let icon = self.chrome_slot_icon(&slot);
            let id = slot.id.clone();
            let drag = DraggedChromeItem { id: id.clone() };
            let preview_label = label.clone();
            let is_custom = matches!(slot.source, ChromeSlotSource::Custom(_));
            let remove_id = id.clone();
            let group = format!("toolbar-palette-{id}");
            let card = div()
                .id(ElementId::Name(format!("toolbar-palette-card-{id}").into()))
                .debug_selector({
                    let id = id.clone();
                    move || format!("toolbar-palette-{id}")
                })
                .relative()
                .group(group.clone())
                .w(px(36.0))
                .h(px(36.0))
                .rounded(tokens::radius::CONTROL)
                .border_1()
                .border_color(colors.border_default)
                .bg(colors.surface_raised)
                .hover(move |style| style.bg(colors.surface_hover))
                .cursor(CursorStyle::OpenHand)
                .flex()
                .items_center()
                .justify_center()
                .on_drag(drag, move |_, _, _, cx| {
                    cx.new(|_| ChromeDragPreview {
                        label: preview_label.clone(),
                    })
                })
                .child(Icon::new(icon).size(px(15.0)).color(colors.text_secondary));
            let badge = is_custom.then(|| {
                let paint = paint_control(
                    ControlVariant::DangerOutline,
                    visual_state(false, false, false),
                    cx,
                );
                div()
                    .id(ElementId::Name(
                        format!("toolbar-palette-remove-{id}").into(),
                    ))
                    .debug_selector(move || format!("toolbar-palette-remove-{id}"))
                    .absolute()
                    .top(px(-4.0))
                    .right(px(-4.0))
                    .size(px(14.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded_full()
                    .border_1()
                    .border_color(paint.border)
                    .bg(paint.background)
                    .text_color(paint.text)
                    .text_size(px(9.0))
                    .opacity(0.0)
                    .group_hover(group, |style| style.opacity(1.0))
                    .cursor(CursorStyle::PointingHand)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if this.shell.chrome.remove_custom_shortcut(&remove_id) {
                            cx.notify();
                        }
                    }))
                    .child("×")
            });
            palette = palette.child(card.children(badge));
        }
        palette
    }

    pub(in crate::view::main) fn render_toolbar_customize_content(
        &self,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let colors = theme::colors(cx);
        let left = self.render_customize_column_choice(
            "left",
            "chrome.columns.left",
            self.shell.chrome.left_toolbar_columns(),
            &[
                (0, "chrome.columns.none"),
                (1, "chrome.columns.one"),
                (2, "chrome.columns.two"),
            ],
            cx,
        );
        let right = self.render_customize_column_choice(
            "right",
            "chrome.columns.right",
            self.shell.chrome.right_toolbar_columns(),
            &[
                (0, "chrome.columns.none"),
                (1, "chrome.columns.one"),
                (2, "chrome.columns.two"),
            ],
            cx,
        );
        let bottom_value = if self.shell.chrome.bottom_bar_visible() {
            1
        } else {
            0
        };
        let bottom = self.render_customize_column_choice(
            "bottom",
            "chrome.columns.bottom",
            bottom_value,
            &[(0, "chrome.columns.none"), (1, "chrome.columns.bottom-one")],
            cx,
        );
        let mut add_options = ButtonOptions::new(ButtonSize::Xs);
        add_options.variant = ButtonVariant::Ghost;
        add_options.icon_only = true;
        let add = button_with(
            "toolbar-add-shortcut",
            Icon::new(IconName::Plus)
                .size(px(14.0))
                .color(colors.text_secondary),
            add_options,
            cx,
        )
        .debug_selector(|| "toolbar-add-shortcut".into())
        .on_click(cx.listener(|this, _, _, cx| {
            let surface = this.customize_surface;
            this.open_custom_shortcut_picker(surface, cx);
        }));
        let mut reset_options = ButtonOptions::new(ButtonSize::Xs);
        reset_options.variant = ButtonVariant::Ghost;
        reset_options.icon_only = true;
        let reset = button_with(
            "toolbar-reset",
            Icon::new(IconName::Undo)
                .size(px(14.0))
                .color(colors.text_secondary),
            reset_options,
            cx,
        )
        .debug_selector(|| "toolbar-reset".into())
        .on_click(cx.listener(|this, _, _, cx| {
            this.shell.chrome.reset_layout();
            cx.notify();
        }));
        let palette = self.render_customize_palette(cx);
        let content = div()
            .w_full()
            .max_w(tokens::size::CUSTOMIZE_CONTENT_WIDTH)
            .flex()
            .flex_col()
            .gap(tokens::spacing::MD)
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(tokens::spacing::MD)
                    .child(left)
                    .child(right)
                    .child(bottom)
                    .child(
                        div()
                            .ml_auto()
                            .flex()
                            .items_center()
                            .gap(tokens::spacing::XS)
                            .child(add)
                            .child(reset),
                    ),
            )
            .child(palette);
        let centered = div().w_full().flex().justify_center().child(content);
        div().size_full().min_h(px(0.0)).child(
            scroll_viewport(
                "toolbar-customize-scroll",
                ScrollAxis::Vertical,
                &self.scroll_states.chrome_customizer(),
                centered,
                cx,
            )
            .size_full(),
        )
    }
}
