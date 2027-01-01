use gpui::{
    DispatchPhase, Hitbox, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Window,
};

use super::{Interaction, ResizeHandle, ResizeStart};

impl ResizeHandle {
    pub(super) fn register_mouse_handlers(
        &self,
        hitbox: Hitbox,
        on_start: ResizeStart,
        window: &mut Window,
    ) {
        let moving = self.clone();
        let moving_hitbox = hitbox.clone();
        window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, _| {
            if phase != DispatchPhase::Capture {
                return;
            }
            if moving.mouse_move(event, &moving_hitbox, window) {
                window.refresh();
            }
        });
        let pressing = self.clone();
        let pressing_hitbox = hitbox.clone();
        window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
            if phase != DispatchPhase::Capture
                || event.button != MouseButton::Left
                || !pressing_hitbox.is_hovered(window)
            {
                return;
            }
            pressing.mouse_down(event, &pressing_hitbox, window);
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
            if releasing.mouse_up(event, &hitbox, window) {
                window.refresh();
            }
        });
    }

    fn mouse_move(&self, event: &MouseMoveEvent, hitbox: &Hitbox, window: &Window) -> bool {
        let mut state = self.inner.state.borrow_mut();
        let interaction = &mut state.interaction;
        let inside = hitbox.is_hovered(window);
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

    fn mouse_down(&self, event: &MouseDownEvent, hitbox: &Hitbox, window: &Window) {
        let mut state = self.inner.state.borrow_mut();
        state.interaction = Interaction {
            hovered: hitbox.is_hovered(window),
            pressed: true,
            dragging: false,
            pointer: Some(event.position),
        };
    }

    fn mouse_up(&self, event: &MouseUpEvent, hitbox: &Hitbox, window: &Window) -> bool {
        let mut state = self.inner.state.borrow_mut();
        let interaction = &mut state.interaction;
        if !interaction.pressed && !interaction.dragging {
            return false;
        }
        let inside = hitbox.is_hovered(window);
        interaction.pressed = false;
        interaction.dragging = false;
        interaction.hovered = inside;
        if inside {
            interaction.pointer = Some(event.position);
        }
        true
    }
}
