use super::*;
use crate::view::tokens;
use crate::view::{
    components::{Icon, IconName},
    theme,
};
use gpui::{
    Bounds, ElementInputHandler, MouseButton, MouseDownEvent, Render, Window, canvas, div, fill,
    point, prelude::*, px, size,
};

impl Render for SearchInput {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let input = cx.entity();
        let paint_input = input.clone();
        let focused = self.focus.is_focused(window);
        let colors = theme::colors(cx);
        let kind = self.kind;
        let variant = match kind {
            InputKind::Search(variant) => variant,
            InputKind::Field(_) => SearchInputVariant::Default,
        };
        let is_field = matches!(kind, InputKind::Field(_));
        let (font_size, line_height, input_height, cursor_height) = match kind {
            InputKind::Search(SearchInputVariant::Default | SearchInputVariant::Filled) => {
                (px(13.0), px(20.0), px(20.0), px(16.0))
            }
            InputKind::Search(SearchInputVariant::Bare) => (px(13.0), px(20.0), px(18.0), px(16.0)),
            InputKind::Search(SearchInputVariant::Plain) => {
                (px(12.0), px(16.0), px(16.0), px(14.0))
            }
            InputKind::Field(TextFieldSize::Body) => (px(13.0), px(20.0), px(20.0), px(16.0)),
            InputKind::Field(TextFieldSize::Sm) => (px(12.0), px(16.0), px(16.0), px(14.0)),
        };
        let icon = match self.kind {
            InputKind::Search(SearchInputVariant::Default | SearchInputVariant::Filled) => {
                Some((16.0, colors.text_secondary))
            }
            InputKind::Search(SearchInputVariant::Plain) => Some((14.0, colors.text_tertiary)),
            _ => None,
        };
        let placeholder_color = if variant == SearchInputVariant::Plain {
            colors.text_tertiary
        } else {
            colors.text_secondary
        };
        let root = if is_field {
            div()
        } else {
            match variant {
                SearchInputVariant::Default | SearchInputVariant::Filled => {
                    crate::view::components::form::search_field_frame(
                        focused,
                        variant == SearchInputVariant::Filled,
                        cx,
                    )
                }
                SearchInputVariant::Plain => div().px(px(6.0)).py(tokens::spacing::SM).gap(px(6.0)),
                SearchInputVariant::Bare => div(),
            }
        };
        let mut root = root
            .id("search-input")
            .track_focus(&self.focus)
            .w_full()
            .flex()
            .items_center()
            .overflow_hidden()
            .on_key_down(cx.listener(Self::key_down))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, event: &MouseDownEvent, window, cx| {
                    crate::view::gpui_compat::focus(window, &this.focus, cx);
                    let index = this.line.as_ref().zip(this.bounds).map_or(
                        this.text.len(),
                        |(line, bounds)| {
                            line.closest_index_for_x(event.position.x - bounds.left())
                                .min(this.text.len())
                        },
                    );
                    this.selection = index..index;
                    cx.notify();
                }),
            );
        if let Some((size, color)) = icon {
            root = root.child(Icon::new(IconName::Search).size(px(size)).color(color));
        }
        let placeholder_color = placeholder_color;
        root.child(
            canvas(
                move |bounds, window, cx| {
                    let input = input.read(cx);
                    let text: gpui::SharedString = if input.text.is_empty() {
                        input.placeholder.clone().into()
                    } else {
                        input.text.clone().into()
                    };
                    let mut style = window.text_style();
                    style.color = if input.text.is_empty() {
                        placeholder_color.into()
                    } else {
                        theme::colors(cx).text_primary.into()
                    };
                    let line = window.text_system().shape_line(
                        text.clone(),
                        font_size,
                        &[style.to_run(text.len())],
                        None,
                    );
                    (line, bounds)
                },
                move |_, (line, bounds), window, cx| {
                    let (focus, selection, empty) = paint_input.update(cx, |input, _| {
                        input.line = Some(line.clone());
                        input.bounds = Some(bounds);
                        (
                            input.focus.clone(),
                            input.selection.clone(),
                            input.text.is_empty(),
                        )
                    });
                    window.handle_input(
                        &focus,
                        ElementInputHandler::new(bounds, paint_input.clone()),
                        cx,
                    );
                    if focus.is_focused(window) && !selection.is_empty() {
                        window.paint_quad(fill(
                            Bounds::new(
                                bounds.origin + point(line.x_for_index(selection.start), px(0.)),
                                size(
                                    line.x_for_index(selection.end)
                                        - line.x_for_index(selection.start),
                                    input_height,
                                ),
                            ),
                            theme::colors(cx).selection_editor,
                        ));
                    }
                    crate::view::gpui_compat::paint_line(
                        &line,
                        bounds.origin,
                        line_height,
                        window,
                        cx,
                    );
                    if focus.is_focused(window) {
                        let x = if empty {
                            px(0.)
                        } else {
                            line.x_for_index(selection.end)
                        };
                        let y = (input_height - cursor_height) / 2.0;
                        window.paint_quad(fill(
                            Bounds::new(bounds.origin + point(x, y), size(px(1.), cursor_height)),
                            theme::colors(cx).text_primary,
                        ));
                    }
                },
            )
            .flex_1()
            .h(input_height),
        )
    }
}
