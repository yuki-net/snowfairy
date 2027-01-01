use gpui::{
    Bounds, DispatchPhase, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels,
    Window,
};

use super::{Interaction, ResizeHandle, ResizeStart};

impl ResizeHandle {
    pub(super) fn register_mouse_handlers(
        &self,
        bounds: Bounds<Pixels>,
        on_start: ResizeStart,
        window: &mut Window,
    ) {
        let moving = self.clone();
        window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, _| {
            if phase != DispatchPhase::Capture {
                return;
            }
            if moving.mouse_move(event, bounds) {
                window.refresh();
            }
        });
        let pressing = self.clone();
        window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
            if phase != DispatchPhase::Capture
                || event.button != MouseButton::Left
                || !bounds.contains(&event.position)
            {
                return;
            }
            pressing.mouse_down(event, bounds);
            window.prevent_default();
            cx.stop_propagation();
            on_start(event.position, window, cx);
            window.refresh();
        });
        let releasing = self.clone();
        window.on_mouse_event(move |event: &MouseUpEvent, phase, window, _| {
            if phase != DispatchPhase::Capture || event.button != MouseButton::Left {
                return;
            }
            if releasing.mouse_up(event, bounds) {
                window.refresh();
            }
        });
    }

    fn mouse_move(&self, event: &MouseMoveEvent, bounds: Bounds<Pixels>) -> bool {
        let mut state = self.inner.state.borrow_mut();
        let interaction = &mut state.interaction;
        let inside = bounds.contains(&event.position);
        let mut changed = false;
        if (inside || interaction.pressed || interaction.dragging)
            && interaction.pointer != Some(event.position)
        {
            interaction.pointer = Some(event.position);
            changed = true;
        }
        if interaction.hovered != inside {
            interaction.hovered = inside;
            changed = true;
        }
        if interaction.pressed && !event.dragging() {
            interaction.pressed = false;
            interaction.dragging = false;
            changed = true;
        } else if interaction.pressed && event.dragging() && !interaction.dragging {
            interaction.dragging = true;
            changed = true;
        }
        changed
    }

    fn mouse_down(&self, event: &MouseDownEvent, bounds: Bounds<Pixels>) {
        let mut state = self.inner.state.borrow_mut();
        state.interaction = Interaction {
            hovered: bounds.contains(&event.position),
            pressed: true,
            dragging: false,
            pointer: Some(event.position),
        };
    }

    fn mouse_up(&self, event: &MouseUpEvent, bounds: Bounds<Pixels>) -> bool {
        let mut state = self.inner.state.borrow_mut();
        let interaction = &mut state.interaction;
        if !interaction.pressed && !interaction.dragging {
            return false;
        }
        let inside = bounds.contains(&event.position);
        interaction.pressed = false;
        interaction.dragging = false;
        interaction.hovered = inside;
        if inside {
            interaction.pointer = Some(event.position);
        }
        true
    }
}
