use gpui::{
    AnyElement, App, ElementId, IntoElement, Pixels, RenderOnce, SharedString, Stateful, Window,
    div, prelude::*, px,
};

use super::{ScrollAxis, ScrollState, SurfaceVariant, floating_panel, scroll_viewport};
use crate::view::tokens;

mod spec;
use spec::{MIN_VIEWPORT_HEIGHT, VIEWPORT_MARGIN, menu_item, row_width};
pub use spec::{MenuIconTone, MenuItemSpec, MenuRowSize, TreeItem, menu_row};

/// 項目データと、その行固有のクリック処理・サブメニューを保持する。
pub struct MenuEntry {
    spec: MenuItemSpec,
    element: AnyElement,
    show_icon_slot: bool,
}

impl MenuEntry {
    pub fn new(
        spec: MenuItemSpec,
        cx: &App,
        decorate: impl FnOnce(Stateful<gpui::Div>) -> AnyElement,
    ) -> Self {
        Self::new_with_icon_slot(spec, true, cx, decorate)
    }

    pub fn new_with_icon_slot(
        spec: MenuItemSpec,
        show_icon_slot: bool,
        cx: &App,
        decorate: impl FnOnce(Stateful<gpui::Div>) -> AnyElement,
    ) -> Self {
        let row = menu_item(spec.clone(), show_icon_slot, cx);
        Self {
            spec,
            element: decorate(row),
            show_icon_slot,
        }
    }
}

/// 配列内の最も幅を必要とする行に左右padding・borderを加え、Window幅で制限する。
#[derive(IntoElement)]
pub struct Menu {
    id: ElementId,
    entries: Vec<MenuEntry>,
    padding: Pixels,
    max_height: Option<Pixels>,
    max_width: Option<Pixels>,
    debug_selector: String,
    min_width: Pixels,
    header: Option<AnyElement>,
    variant: SurfaceVariant,
}

impl Menu {
    pub fn new(id: impl Into<ElementId>, entries: Vec<MenuEntry>) -> Self {
        Self {
            id: id.into(),
            entries,
            padding: tokens::spacing::XS,
            max_height: None,
            max_width: None,
            debug_selector: String::new(),
            min_width: px(0.),
            header: None,
            variant: SurfaceVariant::Menu,
        }
    }

    pub fn variant(mut self, variant: SurfaceVariant) -> Self {
        self.variant = variant;
        self
    }

    pub fn max_width(mut self, width: Pixels) -> Self {
        self.max_width = Some(width);
        self
    }

    pub fn padding(mut self, padding: Pixels) -> Self {
        self.padding = padding;
        self
    }

    pub fn min_width(mut self, width: Pixels) -> Self {
        self.min_width = width;
        self
    }

    pub fn header(mut self, header: impl IntoElement) -> Self {
        self.header = Some(header.into_any_element());
        self
    }

    pub fn max_height(mut self, height: Pixels) -> Self {
        self.max_height = Some(height);
        self
    }

    /// viewport の高さに収まる上限を決める。Feature が viewport を直接読まないための共通 wrapper。
    pub fn max_height_in_viewport(mut self, window: &Window) -> Self {
        let available = (window.viewport_size().height - VIEWPORT_MARGIN).max(MIN_VIEWPORT_HEIGHT);
        self.max_height = Some(px(450.).min(available));
        self
    }

    pub fn debug_selector(mut self, selector: impl Into<String>) -> Self {
        self.debug_selector = selector.into();
        self
    }
}

impl RenderOnce for Menu {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let style = window.text_style();
        let measure = |text: &SharedString, font_size: Pixels| {
            window
                .text_system()
                .shape_line(text.clone(), font_size, &[style.to_run(text.len())], None)
                .width
        };
        let content_width = self
            .entries
            .iter()
            .map(|entry| row_width(&entry.spec, entry.show_icon_slot, measure))
            .fold(px(0.), Pixels::max);
        let mut width = (content_width + self.padding * 2. + px(2.))
            .ceil()
            .max(self.min_width)
            .min((window.viewport_size().width - tokens::spacing::SM * 2.).max(px(0.)));
        if let Some(max_width) = self.max_width {
            width = width.min(max_width);
        }
        let mut panel = floating_panel(self.id, self.variant, cx)
            .debug_selector(move || self.debug_selector)
            .flex()
            .flex_col()
            .w(width)
            .p(self.padding);
        if let Some(header) = self.header {
            panel = panel.child(header);
        }
        if let Some(height) = self.max_height {
            let mut list = div()
                .id("menu-list-scroll")
                .flex()
                .flex_col()
                .gap(px(0.))
                .flex_shrink_0();
            for entry in self.entries {
                if entry.spec.separator_before {
                    list = list.child(super::separator(cx));
                }
                list = list.child(entry.element);
            }
            panel.child(
                scroll_viewport(
                    "menu-scroll",
                    ScrollAxis::Vertical,
                    &ScrollState::new(),
                    list,
                    cx,
                )
                .max_h(height),
            )
        } else {
            panel.children(self.entries.into_iter().flat_map(|entry| {
                let separator = entry
                    .spec
                    .separator_before
                    .then(|| super::separator(cx).into_any_element());
                separator.into_iter().chain(std::iter::once(entry.element))
            }))
        }
    }
}

#[cfg(all(test, debug_assertions))]
mod tests;
