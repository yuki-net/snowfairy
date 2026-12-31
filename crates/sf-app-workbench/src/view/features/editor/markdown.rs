use super::*;
use gpui::{AnyElement, canvas, relative};
use sf_ui_kit::components::{ScrollAxis, scroll_items_viewport, scroll_viewport};
use sf_ui_kit::{markdown::markdown_document, theme, tokens};
use std::cell::Cell;

const SPLIT_MIN_RATIO: f32 = 0.25;
const SPLIT_MAX_RATIO: f32 = 0.75;
impl Editor {
    pub(crate) fn is_markdown_document(&self) -> bool {
        self.session
            .path()
            .and_then(|path| path.file_name())
            .and_then(|name| name.to_str())
            .is_some_and(|name| name.ends_with(".md"))
    }

    pub(crate) fn markdown_mode(&self) -> MarkdownViewMode {
        self.document_id
            .as_ref()
            .and_then(|id| self.markdown_modes.get(id))
            .copied()
            .unwrap_or(MarkdownViewMode::Source)
    }

    pub(super) fn set_markdown_mode(&mut self, mode: MarkdownViewMode, cx: &mut Context<Self>) {
        let Some(id) = self.document_id.clone() else {
            return;
        };
        if self.markdown_mode() != mode {
            self.markdown_modes.insert(id, mode);
            cx.notify();
        }
    }

    pub(crate) fn toggle_markdown_split(&mut self, cx: &mut Context<Self>) {
        if !self.is_markdown_document() {
            return;
        }
        let mode = self.markdown_mode();
        let next = if mode == MarkdownViewMode::Split {
            MarkdownViewMode::Source
        } else {
            MarkdownViewMode::Split
        };
        self.set_markdown_mode(next, cx);
    }

    fn render_markdown_preview(&self, cx: &mut Context<Self>) -> gpui::Div {
        let source = self.session.content_for_save();
        let content = div()
            .w_full()
            .px(tokens::spacing::LG)
            .py(tokens::spacing::MD)
            .child(markdown_document(&source, cx));
        let on_scroll = |_: &gpui::ScrollWheelEvent, _: &mut Window, _: &mut App| {};
        div()
            .flex()
            .h_full()
            .min_h(px(0.0))
            .min_w(px(0.0))
            .flex_1()
            .flex_col()
            .on_mouse_down(MouseButton::Left, |_, window, cx| {
                #[cfg(target_family = "wasm")]
                window.blur(cx);
                #[cfg(not(target_family = "wasm"))]
                window.blur();
                cx.stop_propagation();
            })
            .child(
                scroll_items_viewport(
                    "markdown-preview-scroll",
                    &self.markdown_preview_scroll,
                    vec![content],
                    px(0.0),
                    on_scroll,
                    cx,
                )
                .flex_1()
                .min_h(px(0.0)),
            )
    }

    fn render_split_handle(
        ratio: f32,
        bounds_slot: Rc<RefCell<Option<Bounds<Pixels>>>>,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let colors = theme::colors(cx);
        let dragging = Rc::new(Cell::new(false));
        let entity = cx.entity();
        let handle_dragging = dragging.clone();
        let handle = canvas(
            move |_, _, _| (),
            move |bounds, _, window, _cx| {
                let dragging_down = handle_dragging.clone();
                let bounds_down = bounds_slot.clone();
                let entity_down = entity.clone();
                window.on_mouse_event(move |event: &MouseDownEvent, _, window, cx| {
                    if event.button != MouseButton::Left || !bounds.contains(&event.position) {
                        return;
                    }
                    window.prevent_default();
                    cx.stop_propagation();
                    dragging_down.set(true);
                    update_split_ratio(&entity_down, &bounds_down, event.position.x, cx);
                });
                let dragging_move = handle_dragging.clone();
                let bounds_slot_move = bounds_slot.clone();
                let entity_move = entity.clone();
                window.on_mouse_event(move |event: &MouseMoveEvent, _, _, cx| {
                    if dragging_move.get() {
                        update_split_ratio(&entity_move, &bounds_slot_move, event.position.x, cx);
                    }
                });
                let dragging_up = handle_dragging.clone();
                window.on_mouse_event(move |_: &MouseUpEvent, _, _, _| {
                    dragging_up.set(false);
                });
            },
        )
        .size_full();
        let group = gpui::SharedString::from("markdown-split-handle");
        div()
            .absolute()
            .top_0()
            .bottom(tokens::spacing::MD)
            .left(relative(ratio))
            .ml(px(-2.5))
            .w(px(5.0))
            .cursor(CursorStyle::ResizeLeftRight)
            .group(group.clone())
            .child(
                div()
                    .w(px(1.0))
                    .h_full()
                    .mx_auto()
                    .rounded_full()
                    .group_hover(group, |style| style.bg(colors.accent_base)),
            )
            .child(handle)
    }

    pub(crate) fn render_markdown_layout(
        &mut self,
        source: impl IntoElement,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let source = source.into_any_element();
        if !self.is_markdown_document() {
            return div()
                .flex()
                .h_full()
                .min_h(px(0.0))
                .min_w(px(0.0))
                .flex_1()
                .flex_col()
                .child(source)
                .into_any_element();
        }
        let mode = self.markdown_mode();
        let colors = theme::colors(cx);
        let source_pane = |source: AnyElement, cx: &mut Context<Self>| {
            scroll_viewport(
                "source-scroll",
                ScrollAxis::Both,
                &self.editor_scroll,
                source,
                cx,
            )
            .size_full()
        };
        let body = match mode {
            MarkdownViewMode::Source => div()
                .flex()
                .min_h(px(0.0))
                .min_w(px(0.0))
                .flex_1()
                .flex_col()
                .child(source_pane(source, cx)),
            MarkdownViewMode::Preview => self.render_markdown_preview(cx),
            MarkdownViewMode::Split => {
                let ratio = self.markdown_split_ratio;
                let bounds_slot = self.markdown_split_bounds.clone();
                let captured = bounds_slot.clone();
                let measure = canvas(
                    move |bounds, _, _| {
                        captured.replace(Some(bounds));
                    },
                    |_, _, _, _| (),
                )
                .absolute()
                .top_0()
                .left_0()
                .size_full();
                div()
                    .relative()
                    .flex()
                    .h_full()
                    .w_full()
                    .min_h(px(0.0))
                    .min_w(px(0.0))
                    .child(measure)
                    .child(
                        div()
                            .flex()
                            .h_full()
                            .min_h(px(0.0))
                            .min_w(px(0.0))
                            .flex_none()
                            .flex_col()
                            .w(relative(ratio))
                            .child(source_pane(source, cx)),
                    )
                    .child(self.render_markdown_preview(cx))
                    .child(
                        div()
                            .absolute()
                            .top_0()
                            .bottom(tokens::spacing::MD)
                            .left(relative(ratio))
                            .ml(px(-0.5))
                            .w(px(1.0))
                            .bg(colors.surface_canvas),
                    )
                    .child(Self::render_split_handle(ratio, bounds_slot, cx))
            }
        };
        div()
            .relative()
            .flex()
            .h_full()
            .min_h(px(0.0))
            .min_w(px(0.0))
            .flex_1()
            .child(body)
            .child(self.render_markdown_controls(mode, cx))
            .into_any_element()
    }
}

fn update_split_ratio(
    entity: &gpui::Entity<Editor>,
    bounds_slot: &Rc<RefCell<Option<Bounds<Pixels>>>>,
    x: Pixels,
    cx: &mut App,
) {
    let Some(bounds) = *bounds_slot.borrow() else {
        return;
    };
    let width = f32::from(bounds.size.width);
    if width <= 0.0 {
        return;
    }
    let raw = (f32::from(x - bounds.origin.x) / width).clamp(SPLIT_MIN_RATIO, SPLIT_MAX_RATIO);
    let _ = entity.update(cx, |editor, cx| {
        if (editor.markdown_split_ratio - raw).abs() > 0.001 {
            editor.markdown_split_ratio = raw;
            cx.notify();
        }
    });
}
