use crate::model::time::Instant;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use gpui::{
    CursorStyle, ElementId, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels,
    ScrollHandle, canvas, div, point, prelude::*, px,
};

use crate::view::theme;
use crate::view::tokens;
use sf_protocol::extension_ui::ScrollAxis;

mod bar;
mod viewport;

use bar::{scroll_for_pointer, thumb_metrics};
#[cfg(all(debug_assertions, not(target_family = "wasm")))]
pub use viewport::scroll_surface;
pub use viewport::{scroll_items_viewport, scroll_viewport};

const SCROLLBAR_VISIBLE_DURATION: Duration = Duration::from_millis(2_500);
const THUMB_MIN_LENGTH: Pixels = px(24.0);
const THUMB_SIZE: Pixels = px(6.0);

#[derive(Clone)]
pub struct ScrollState {
    inner: Rc<ScrollStateInner>,
}

struct ScrollStateInner {
    handle: ScrollHandle,
    visible_until: Cell<Option<Instant>>,
    drag: RefCell<Option<ScrollbarDragState>>,
}

#[derive(Clone, Copy)]
struct ScrollbarDragState {
    axis: ScrollAxis,
    grab_offset: f32,
    track_origin: f32,
    last_pointer: Option<f32>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct ThumbMetrics {
    position: Pixels,
    length: Pixels,
    travel: Pixels,
}

impl Default for ScrollState {
    fn default() -> Self {
        Self::new()
    }
}

impl ScrollState {
    pub fn shares_state_with(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.inner, &other.inner)
    }

    pub fn new() -> Self {
        Self::with_handle(ScrollHandle::new())
    }

    pub fn with_handle(handle: ScrollHandle) -> Self {
        Self {
            inner: Rc::new(ScrollStateInner {
                handle,
                visible_until: Cell::new(None),
                drag: RefCell::new(None),
            }),
        }
    }

    pub fn handle(&self) -> ScrollHandle {
        self.inner.handle.clone()
    }

    pub fn reveal(&self) {
        self.reveal_at(Instant::now());
    }

    fn reveal_at(&self, now: Instant) {
        self.inner
            .visible_until
            .set(Some(now + SCROLLBAR_VISIBLE_DURATION));
    }

    fn is_visible(&self) -> bool {
        self.is_visible_at(Instant::now())
    }

    fn is_visible_at(&self, now: Instant) -> bool {
        if self.inner.drag.borrow().is_some() {
            return true;
        }
        let visible = self
            .inner
            .visible_until
            .get()
            .is_some_and(|deadline| deadline > now);
        if !visible {
            self.inner.visible_until.set(None);
        }
        visible
    }

    fn begin_drag(&self, axis: ScrollAxis, grab_offset: f32, track_origin: f32) {
        self.reveal();
        *self.inner.drag.borrow_mut() = Some(ScrollbarDragState {
            axis,
            grab_offset,
            track_origin,
            last_pointer: None,
        });
    }

    fn end_drag(&self) {
        *self.inner.drag.borrow_mut() = None;
    }

    fn update_drag(&self, event: &MouseMoveEvent) -> bool {
        if !event.dragging() {
            self.end_drag();
            return false;
        }

        let mut drag = self.inner.drag.borrow_mut();
        let Some(drag) = drag.as_mut() else {
            return false;
        };
        let pointer = match drag.axis {
            ScrollAxis::Vertical => f32::from(event.position.y),
            ScrollAxis::Horizontal => f32::from(event.position.x),
            ScrollAxis::Both => return false,
        };
        if drag.last_pointer == Some(pointer) {
            return false;
        }
        drag.last_pointer = Some(pointer);

        let viewport = self.inner.handle.bounds().size;
        let max_offset = crate::view::gpui_compat::max_offset(&self.inner.handle);
        let (track_length, max_scroll) = match drag.axis {
            ScrollAxis::Vertical => (viewport.height, max_offset.height),
            ScrollAxis::Horizontal => (viewport.width, max_offset.width),
            ScrollAxis::Both => return false,
        };
        let Some(metrics) = thumb_metrics(track_length, max_scroll, px(0.0)) else {
            return false;
        };
        let new_scroll = scroll_for_pointer(
            px(pointer),
            px(drag.track_origin),
            px(drag.grab_offset),
            metrics.travel,
            max_scroll,
        );
        let current = self.inner.handle.offset();
        let next = match drag.axis {
            ScrollAxis::Vertical => point(current.x, -new_scroll),
            ScrollAxis::Horizontal => point(-new_scroll, current.y),
            ScrollAxis::Both => return false,
        };
        self.inner.handle.set_offset(next);
        self.reveal();
        true
    }
}
