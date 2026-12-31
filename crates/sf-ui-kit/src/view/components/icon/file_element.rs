use gpui::{App, IntoElement, Pixels, RenderOnce, Styled, Window, img, svg};

use super::{FileIconId, file_catalog};
use crate::view::{theme, tokens};

#[derive(IntoElement)]
pub struct FileIcon {
    name: FileIconId,
    size: Option<Pixels>,
}

impl FileIcon {
    pub const fn new(name: FileIconId) -> Self {
        Self { name, size: None }
    }

    pub fn size(mut self, size: Pixels) -> Self {
        self.size = Some(size);
        self
    }
}

impl RenderOnce for FileIcon {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let size = self.size.unwrap_or(tokens::size::ICON_MD);
        if self.name == FileIconId::TextAlignStart {
            return svg()
                .path(file_catalog::FileIconId::asset(self.name).path)
                .text_color(theme::colors(cx).text_secondary)
                .size(size)
                .into_any_element();
        }
        img(file_catalog::FileIconId::asset(self.name).path)
            .size(size)
            .into_any_element()
    }
}
