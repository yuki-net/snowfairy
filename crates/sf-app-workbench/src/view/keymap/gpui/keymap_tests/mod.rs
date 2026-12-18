use super::*;
use crate::view::keymap::{KeymapEntry, KeymapOverride, KeymapSettings, Shortcut};
use gpui::{Context, FocusHandle, Render, Window, div, prelude::*};

struct KeyboardTarget {
    focus: FocusHandle,
    saves: usize,
}

impl Render for KeyboardTarget {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .key_context("Shell")
            .track_focus(&self.focus)
            .on_action(cx.listener(|this, _: &Save, _, _| this.saves += 1))
    }
}

mod default_binding_tests;
mod rebind_tests;
