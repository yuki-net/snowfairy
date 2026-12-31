use gpui::{
    AnyElement, App, ElementId, IntoElement, Pixels, RenderOnce, SharedString, Stateful, Window,
    div, prelude::*, px,
};

use super::{Icon, IconName, SurfaceVariant, floating_panel};
use crate::{view::theme, view::tokens};

const FONT_SIZE: Pixels = tokens::typography::FONT_MENU;
const ICON_SIZE: Pixels = px(16.);
const CHEVRON_SIZE: Pixels = px(14.);
const LABEL_GAP: Pixels = px(16.);
/// Popup と画面端のあいだに残す余白。
const VIEWPORT_MARGIN: Pixels = px(56.);
/// viewport が極端に低いときでも操作できる最小の高さ。
const MIN_VIEWPORT_HEIGHT: Pixels = px(80.);

#[derive(Clone, Copy)]
pub enum TreeItem {
    Group { expanded: bool },
    Leaf,
}

#[derive(Clone)]
pub struct MenuItemSpec {
    pub id: SharedString,
    pub label: SharedString,
    pub shortcut: Option<SharedString>,
    pub icon: Option<IconName>,
    pub enabled: bool,
    pub selected: bool,
    pub indent: usize,
    pub tree: Option<TreeItem>,
    pub submenu: bool,
    pub separator_before: bool,
}

/// 項目データと、その行固有のクリック処理・サブメニューを保持する。
pub struct MenuEntry {
    spec: MenuItemSpec,
    element: AnyElement,
}

impl MenuEntry {
    pub fn new(
        spec: MenuItemSpec,
        cx: &App,
        decorate: impl FnOnce(Stateful<gpui::Div>) -> AnyElement,
    ) -> Self {
        let row = menu_item(spec.clone(), cx);
        Self {
            spec,
            element: decorate(row),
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
    debug_selector: String,
    min_width: Pixels,
    header: Option<AnyElement>,
}

impl Menu {
    pub fn new(id: impl Into<ElementId>, entries: Vec<MenuEntry>) -> Self {
        Self {
            id: id.into(),
            entries,
            padding: tokens::spacing::XS,
            max_height: None,
            debug_selector: String::new(),
            min_width: px(0.),
            header: None,
        }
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

fn row_lead_padding(indent: usize) -> Pixels {
    if indent > 0 {
        px(24.)
    } else {
        tokens::spacing::SM
    }
}

fn row_width(spec: &MenuItemSpec, measure: impl Fn(&SharedString) -> Pixels) -> Pixels {
    let trailing = spec
        .shortcut
        .as_ref()
        .map_or(px(0.), |text| LABEL_GAP + measure(text))
        + if spec.submenu {
            LABEL_GAP + CHEVRON_SIZE
        } else {
            px(0.)
        };
    row_lead_padding(spec.indent)
        + px(2.)
        + ICON_SIZE
        + tokens::spacing::SM
        + measure(&spec.label)
        + trailing
        + tokens::spacing::SM
        + if spec.tree.is_some() {
            ICON_SIZE
        } else {
            px(0.)
        }
}

impl RenderOnce for Menu {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let style = window.text_style();
        let measure = |text: &SharedString| {
            window
                .text_system()
                .shape_line(text.clone(), FONT_SIZE, &[style.to_run(text.len())], None)
                .width
        };
        let content_width = self
            .entries
            .iter()
            .map(|entry| row_width(&entry.spec, measure))
            .fold(px(0.), Pixels::max);
        let width = (content_width + self.padding * 2. + px(2.))
            .ceil()
            .max(self.min_width)
            .min((window.viewport_size().width - tokens::spacing::SM * 2.).max(px(0.)));
        floating_panel(self.id, SurfaceVariant::Menu, cx)
            .debug_selector(move || self.debug_selector)
            .flex()
            .flex_col()
            .w(width)
            .p(self.padding)
            .when_some(self.header, |menu, header| menu.child(header))
            .when_some(self.max_height, |menu, height| {
                menu.max_h(height).overflow_y_scroll()
            })
            .children(self.entries.into_iter().flat_map(|entry| {
                let separator = entry
                    .spec
                    .separator_before
                    .then(|| super::separator(cx).into_any_element());
                separator.into_iter().chain(std::iter::once(entry.element))
            }))
    }
}

fn menu_item(spec: MenuItemSpec, cx: &gpui::App) -> Stateful<gpui::Div> {
    let id = spec.id.clone();
    let enabled = spec.enabled;
    let selected = enabled && spec.selected;
    let colors = theme::colors(cx);
    let shortcut_and_submenu = spec.shortcut.is_some() && spec.submenu;
    div()
        .id(ElementId::Name(id))
        .h(tokens::size::MENU_ROW_HEIGHT)
        .flex_shrink_0()
        .w_full()
        .pr(tokens::spacing::SM)
        .pl(row_lead_padding(spec.indent))
        .rounded(tokens::radius::MENU_ITEM)
        .border_1()
        .border_color(gpui::rgba(0x00000000))
        .when(selected, |item| item.bg(colors.accent_base))
        .flex()
        .items_center()
        .text_size(FONT_SIZE)
        .whitespace_nowrap()
        .text_color(if !enabled {
            colors.text_tertiary
        } else if selected {
            colors.accent_on_accent
        } else {
            colors.text_primary
        })
        .when(enabled && !selected, |item| {
            item.hover(|style| style.bg(colors.surface_hover))
        })
        .when_some(spec.tree, |item, tree| {
            item.child(
                div()
                    .size(ICON_SIZE)
                    .flex_shrink_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .when_some(
                        match tree {
                            TreeItem::Group { expanded: true } => Some(IconName::ChevronDown),
                            TreeItem::Group { expanded: false } => Some(IconName::ChevronRight),
                            TreeItem::Leaf => None,
                        },
                        |slot, icon| slot.child(Icon::new(icon).size(CHEVRON_SIZE)),
                    ),
            )
        })
        .child(
            div()
                .size(ICON_SIZE)
                .mr(tokens::spacing::SM)
                .flex_shrink_0()
                .when_some(spec.icon, |slot, icon| slot.child(Icon::new(icon))),
        )
        .child(div().min_w(px(0.)).truncate().child(spec.label))
        .child(
            div()
                .flex_1()
                .when(spec.shortcut.is_some() || spec.submenu, |gap| {
                    gap.min_w(LABEL_GAP)
                }),
        )
        .when_some(spec.shortcut, |item, shortcut| {
            item.child(
                div()
                    .min_w(px(0.))
                    .truncate()
                    .text_color(if selected {
                        colors.accent_on_accent
                    } else {
                        colors.text_secondary
                    })
                    .child(shortcut),
            )
        })
        .when(shortcut_and_submenu, |row| {
            row.child(div().w(LABEL_GAP).flex_shrink_0())
        })
        .when(spec.submenu, |row| {
            row.child(Icon::new(IconName::ChevronRight).size(CHEVRON_SIZE))
        })
}

#[cfg(all(test, debug_assertions))]
mod tests;
