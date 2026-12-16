use super::*;
use crate::view::keymap::{KeymapEntry, KeymapOverride, KeymapSettings, Shortcut};
use gpui::{Context, FocusHandle, Render, Window, div, prelude::*};

struct KeyboardTarget {
    focus: FocusHandle,
    saves: usize,
}

include!("rebind_tests.rs");
