use gpui::{
    App, IntoElement, PathBuilder, Pixels, Point, RenderOnce, Rgba, Window, canvas, div, point,
    prelude::*, px,
};

use crate::model::time::Instant;
use crate::view::theme;
use crate::view::tokens;

use super::motion::{IconMotion, IconState, animated_parts};
use super::{Icon, IconName};

#[derive(IntoElement)]
pub struct AnimatedIcon {
    name: IconName,
    state: IconState,
    motion: IconMotion,
    size: Option<Pixels>,
    rotation: Option<f32>,
    color: Option<Rgba>,
}

impl AnimatedIcon {
    pub fn new(name: IconName, state: IconState, motion: IconMotion) -> Self {
        Self {
            name,
            state,
            motion,
            size: None,
            rotation: None,
            color: None,
        }
    }

    pub fn size(mut self, size: Pixels) -> Self {
        self.size = Some(size);
        self
    }

    pub fn color(mut self, color: Rgba) -> Self {
        self.color = Some(color);
        self
    }

    pub fn with_rotation(mut self, angle: f32) -> Self {
        self.rotation = Some(angle);
        self
    }
}

impl RenderOnce for AnimatedIcon {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let color = self
            .color
            .unwrap_or_else(|| theme::colors(cx).text_secondary);
        let size = self.size.unwrap_or(tokens::size::ICON_MD);
        let parts = animated_parts(self.name);
        if parts.is_empty() {
            let mut icon = Icon::new(self.name).size(size).color(color);
            if let Some(rotation) = self.rotation {
                icon = icon.with_rotation(rotation);
            }
            return icon.into_any_element();
        }

        let now = Instant::now();
        let (samples, animating) = self.motion.sample(self.name, self.state, now);
        if animating {
            window.request_animation_frame();
        }
        let scale = f32::from(size) / 24.0;
        let rotation = self.rotation.unwrap_or(0.0);
        let mut base = Icon::new(self.name).size(size).color(color);
        if self.rotation.is_some() {
            base = base.with_rotation(rotation);
        }
        let mut root = div().size(size).relative().child(base);
        for (part, width) in samples {
            if width <= 0.0 {
                continue;
            }
            let x0 = part.x * scale;
            let x1 = (part.x + width) * scale;
            let y0 = part.y * scale;
            let y1 = (part.y + part.height) * scale;
            root = root.child(
                canvas(
                    move |_, _, _| (),
                    move |bounds, _, window, _| {
                        let center = point(
                            bounds.origin.x + bounds.size.width / 2.0,
                            bounds.origin.y + bounds.size.height / 2.0,
                        );
                        let rotate = |x: f32, y: f32| -> Point<Pixels> {
                            let dx = x - f32::from(center.x);
                            let dy = y - f32::from(center.y);
                            let (sin, cos) = rotation.sin_cos();
                            point(
                                center.x + px(dx * cos - dy * sin),
                                center.y + px(dx * sin + dy * cos),
                            )
                        };
                        let origin_x = f32::from(bounds.origin.x);
                        let origin_y = f32::from(bounds.origin.y);
                        let corners = [
                            rotate(origin_x + x0, origin_y + y0),
                            rotate(origin_x + x1, origin_y + y0),
                            rotate(origin_x + x1, origin_y + y1),
                            rotate(origin_x + x0, origin_y + y1),
                        ];
                        let mut builder = PathBuilder::fill();
                        builder.move_to(corners[0]);
                        builder.line_to(corners[1]);
                        builder.line_to(corners[2]);
                        builder.line_to(corners[3]);
                        builder.close();
                        if let Ok(path) = builder.build() {
                            window.paint_path(path, color);
                        }
                    },
                )
                .absolute()
                .top_0()
                .left_0()
                .size_full(),
            );
        }
        root.into_any_element()
    }
}
