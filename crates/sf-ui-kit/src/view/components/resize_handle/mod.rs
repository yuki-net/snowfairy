use std::{cell::RefCell, rc::Rc, time::Duration};

use gpui::{
    App, Bounds, ElementId, HitboxBehavior, Pixels, Point, Rgba, Window, canvas, div, prelude::*,
    px,
};

use crate::model::time::Instant;
use crate::view::motion::{Transition, ease_in_out};
use crate::view::theme;
use crate::view::tokens;

mod input;
mod metrics;
mod paint;

pub use metrics::{
    HOVER_THICKNESS, REGULAR_THICKNESS, RESIZE_HANDLE_HITBOX, ResizeAxis, ResizeHandleOptions,
    ResizeHandleRect, ResizePalette, apply_opacity, centered_handle_rect, create_resize_palette,
    gradient_ratio, pointer_gradient_ratio,
};

const ANIMATION_DELAY: Duration = Duration::from_millis(50);
const ANIMATION_DURATION: Duration = Duration::from_millis(tokens::motion::NORMAL_MS);

pub type ResizeStart = Rc<dyn Fn(Point<Pixels>, &mut Window, &mut App)>;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Interaction {
    pub(super) hovered: bool,
    pub(super) pressed: bool,
    pub(super) dragging: bool,
    pub(super) pointer: Option<Point<Pixels>>,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct ResizeHandleFrame {
    pub(super) regular_color: Rgba,
    pub(super) edge_color: Rgba,
    pub(super) center_color: Rgba,
    pub(super) opacity: f32,
    pub(super) thickness: f32,
    pub(super) center_ratio: Option<f32>,
}

struct ResizeHandleState {
    interaction: Interaction,
    opacity: Transition<f32>,
    center_color: Transition<Rgba>,
    thickness: Transition<f32>,
}

impl ResizeHandleState {
    fn new(now: Instant) -> Self {
        Self {
            interaction: Interaction::default(),
            opacity: Transition::new(0.0, now, ANIMATION_DELAY, ANIMATION_DURATION, ease_in_out),
            center_color: Transition::new(
                gpui::rgba(0x00000000),
                now,
                ANIMATION_DELAY,
                ANIMATION_DURATION,
                ease_in_out,
            ),
            thickness: Transition::new(
                REGULAR_THICKNESS,
                now,
                ANIMATION_DELAY,
                ANIMATION_DURATION,
                ease_in_out,
            ),
        }
    }
}

struct ResizeHandleInner {
    axis: ResizeAxis,
    selector: String,
    element_id: ElementId,
    state: RefCell<ResizeHandleState>,
    #[cfg(test)]
    last_frame: RefCell<Option<ResizeHandleFrame>>,
}

#[derive(Clone)]
pub struct ResizeHandle {
    inner: Rc<ResizeHandleInner>,
}

impl ResizeHandle {
    pub fn new(axis: ResizeAxis, selector: impl Into<String>) -> Self {
        let selector = selector.into();
        Self {
            inner: Rc::new(ResizeHandleInner {
                axis,
                element_id: ElementId::Name(selector.clone().into()),
                selector,
                state: RefCell::new(ResizeHandleState::new(Instant::now())),
                #[cfg(test)]
                last_frame: RefCell::new(None),
            }),
        }
    }

    pub fn render(
        &self,
        options: ResizeHandleOptions,
        on_start: ResizeStart,
        cx: &App,
    ) -> gpui::Stateful<gpui::Div> {
        let palette = palette(cx, options);
        let prepaint = self.clone();
        let painter = self.clone();
        let selector = self.inner.selector.clone();
        let axis = self.inner.axis;
        let root = div()
            .id(self.inner.element_id.clone())
            .debug_selector(move || selector.clone())
            .relative()
            .cursor(axis.cursor());
        let root = match axis {
            ResizeAxis::Horizontal => root.w(px(RESIZE_HANDLE_HITBOX)).h_full(),
            ResizeAxis::Vertical => root.w_full().h(px(RESIZE_HANDLE_HITBOX)),
        };
        root.child(
            canvas(
                move |bounds, window, _| {
                    let now = Instant::now();
                    let frame = prepaint.frame(bounds, now, palette, options.active);
                    if prepaint.is_animating(now) {
                        window.request_animation_frame();
                    }
                    (frame, window.insert_hitbox(bounds, HitboxBehavior::Normal))
                },
                move |bounds, (frame, hitbox), window, _| {
                    paint::paint(window, axis, bounds, frame);
                    painter.register_mouse_handlers(hitbox, on_start, window);
                    #[cfg(test)]
                    painter.record_frame(frame);
                },
            )
            .absolute()
            .size_full(),
        )
    }

    fn frame(
        &self,
        bounds: Bounds<Pixels>,
        now: Instant,
        palette: ResizePalette,
        active: bool,
    ) -> ResizeHandleFrame {
        let mut state = self.inner.state.borrow_mut();
        let interaction = state.interaction;
        let lit = interaction.hovered || interaction.pressed || interaction.dragging || active;
        let opacity = state.opacity.sample(now, if lit { 1.0 } else { 0.0 });
        let color_target = if interaction.pressed || active {
            palette.pressed
        } else if interaction.hovered || interaction.dragging {
            palette.hovered
        } else {
            palette.regular
        };
        let center_color = state.center_color.sample(now, color_target);
        let thickness_target = if lit || opacity > 0.0 {
            HOVER_THICKNESS
        } else {
            REGULAR_THICKNESS
        };
        let thickness = state.thickness.sample(now, thickness_target);
        let center_ratio = interaction
            .pointer
            .map(|pointer| pointer_gradient_ratio(self.inner.axis, pointer, bounds));
        ResizeHandleFrame {
            regular_color: palette.regular,
            edge_color: palette.edge,
            center_color,
            opacity,
            thickness,
            center_ratio,
        }
    }

    fn is_animating(&self, now: Instant) -> bool {
        let state = self.inner.state.borrow();
        state.opacity.is_animating(now)
            || state.center_color.is_animating(now)
            || state.thickness.is_animating(now)
    }

    #[cfg(test)]
    fn record_frame(&self, frame: ResizeHandleFrame) {
        *self.inner.last_frame.borrow_mut() = Some(frame);
    }
}

fn palette(cx: &App, options: ResizeHandleOptions) -> ResizePalette {
    create_resize_palette(
        theme::colors(cx).accent_base,
        options.hovered_opacity.unwrap_or(0.3),
    )
}

#[cfg(test)]
mod tests;
