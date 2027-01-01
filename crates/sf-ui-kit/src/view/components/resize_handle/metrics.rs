use gpui::{Bounds, CursorStyle, Pixels, Point, Rgba, px, rgba};

pub const RESIZE_HANDLE_HITBOX: f32 = 5.0;
pub const REGULAR_THICKNESS: f32 = 1.0;
pub const HOVER_THICKNESS: f32 = 2.0;
const GRADIENT_EDGE_MIN: f32 = 0.05;
const GRADIENT_EDGE_MAX: f32 = 0.95;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResizeAxis {
    /// 左右に動く境界。線は縦になる。
    Horizontal,
    /// 上下に動く境界。線は横になる。
    Vertical,
}

impl ResizeAxis {
    pub fn cursor(self) -> CursorStyle {
        match self {
            Self::Horizontal => CursorStyle::ResizeRight,
            Self::Vertical => CursorStyle::ResizeDown,
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct ResizeHandleOptions {
    pub active: bool,
    pub hovered_opacity: Option<f32>,
}

impl ResizeHandleOptions {
    pub fn active(mut self, active: bool) -> Self {
        self.active = active;
        self
    }

    pub fn hovered_opacity(mut self, opacity: f32) -> Self {
        self.hovered_opacity = Some(opacity);
        self
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ResizePalette {
    pub regular: Rgba,
    pub hovered: Rgba,
    pub pressed: Rgba,
    pub edge: Rgba,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ResizeHandleRect {
    pub left: f32,
    pub top: f32,
    pub width: f32,
    pub height: f32,
}

pub fn create_resize_palette(accent: Rgba, hovered_opacity: f32) -> ResizePalette {
    ResizePalette {
        regular: rgba(0x00000000),
        hovered: apply_opacity(accent, hovered_opacity),
        pressed: accent,
        edge: rgba(0x00000000),
    }
}

pub fn apply_opacity(color: Rgba, opacity: f32) -> Rgba {
    Rgba {
        a: color.a * opacity.clamp(0.0, 1.0),
        ..color
    }
}

pub fn gradient_ratio(pointer: Pixels, origin: Pixels, length: Pixels) -> f32 {
    if length <= px(0.0) {
        return 0.5;
    }
    (f32::from(pointer - origin) / f32::from(length)).clamp(GRADIENT_EDGE_MIN, GRADIENT_EDGE_MAX)
}

pub fn pointer_gradient_ratio(
    axis: ResizeAxis,
    pointer: Point<Pixels>,
    bounds: Bounds<Pixels>,
) -> f32 {
    match axis {
        ResizeAxis::Horizontal => gradient_ratio(pointer.y, bounds.origin.y, bounds.size.height),
        ResizeAxis::Vertical => gradient_ratio(pointer.x, bounds.origin.x, bounds.size.width),
    }
}

pub fn centered_handle_rect(
    axis: ResizeAxis,
    x: f32,
    y: f32,
    width: f32,
    height: f32,
) -> ResizeHandleRect {
    match axis {
        ResizeAxis::Horizontal => ResizeHandleRect {
            left: x + (width - RESIZE_HANDLE_HITBOX) / 2.0,
            top: y,
            width: RESIZE_HANDLE_HITBOX,
            height,
        },
        ResizeAxis::Vertical => ResizeHandleRect {
            left: x,
            top: y + (height - RESIZE_HANDLE_HITBOX) / 2.0,
            width,
            height: RESIZE_HANDLE_HITBOX,
        },
    }
}
