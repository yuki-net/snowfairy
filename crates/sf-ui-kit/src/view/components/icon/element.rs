use gpui::{App, IntoElement, Pixels, RenderOnce, Styled, Transformation, Window, radians, svg};

use super::{IconName, assets};

#[derive(IntoElement)]
pub struct Icon {
    name: IconName,
    size: Option<Pixels>,
    transformation: Option<Transformation>,
    color: Option<gpui::Rgba>,
}

impl Icon {
    pub const fn new(name: IconName) -> Self {
        Self {
            name,
            size: None,
            transformation: None,
            color: None,
        }
    }

    pub fn color(mut self, color: gpui::Rgba) -> Self {
        self.color = Some(color);
        self
    }

    pub fn size(mut self, size: Pixels) -> Self {
        self.size = Some(size);
        self
    }

    pub fn with_rotation(mut self, angle: f32) -> Self {
        self.transformation = Some(Transformation::rotate(radians(angle)));
        self
    }
}

impl RenderOnce for Icon {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let color = self
            .color
            .unwrap_or_else(|| crate::view::theme::colors(cx).text_secondary);
        let mut icon = svg().path(assets::path(self.name)).text_color(color);

        if let Some(size) = self.size {
            icon = icon.size(size);
        } else {
            icon = icon.size_4();
        }

        if let Some(transformation) = self.transformation {
            icon.with_transformation(transformation)
        } else {
            icon
        }
    }
}
