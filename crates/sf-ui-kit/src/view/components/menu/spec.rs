use gpui::{App, ElementId, Pixels, SharedString, Stateful, div, prelude::*, px};

use crate::view::components::{Icon, IconName};
use crate::view::{theme, tokens};

pub(super) const CHEVRON_SIZE: Pixels = px(14.);
pub(super) const LABEL_GAP: Pixels = px(16.);
pub(super) const VIEWPORT_MARGIN: Pixels = px(56.);
pub(super) const MIN_VIEWPORT_HEIGHT: Pixels = px(80.);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum MenuRowSize {
    #[default]
    Menu,
    Dense,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum MenuIconTone {
    #[default]
    Default,
    Warning,
    Danger,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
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
    pub size: MenuRowSize,
    pub icon_tone: MenuIconTone,
    pub danger: bool,
}

impl Default for MenuItemSpec {
    fn default() -> Self {
        Self {
            id: SharedString::default(),
            label: SharedString::default(),
            shortcut: None,
            icon: None,
            enabled: true,
            selected: false,
            indent: 0,
            tree: None,
            submenu: false,
            separator_before: false,
            size: MenuRowSize::Menu,
            icon_tone: MenuIconTone::Default,
            danger: false,
        }
    }
}

pub(super) fn row_lead_padding(size: MenuRowSize, indent: usize) -> Pixels {
    match (size, indent > 0) {
        (MenuRowSize::Menu, true) => px(24.),
        (MenuRowSize::Menu, false) => tokens::spacing::SM,
        (MenuRowSize::Dense, true) => px(20.),
        (MenuRowSize::Dense, false) => px(6.),
    }
}

fn row_metrics(size: MenuRowSize) -> (Pixels, Pixels) {
    match size {
        MenuRowSize::Menu => (tokens::typography::FONT_MENU, px(16.)),
        MenuRowSize::Dense => (tokens::typography::FONT_SM, px(14.)),
    }
}

pub(super) fn row_width(
    spec: &MenuItemSpec,
    show_icon_slot: bool,
    measure: impl Fn(&SharedString, Pixels) -> Pixels,
) -> Pixels {
    let (font_size, icon_size) = row_metrics(spec.size);
    let gap_after_icon = match spec.size {
        MenuRowSize::Menu => tokens::spacing::SM,
        MenuRowSize::Dense => px(6.),
    };
    let trailing = spec
        .shortcut
        .as_ref()
        .map_or(px(0.), |text| LABEL_GAP + measure(text, font_size))
        + if spec.submenu {
            LABEL_GAP + CHEVRON_SIZE
        } else {
            px(0.)
        };
    let lead = if show_icon_slot {
        px(2.) + icon_size + gap_after_icon
    } else {
        px(0.)
    };
    row_lead_padding(spec.size, spec.indent)
        + lead
        + measure(&spec.label, font_size)
        + trailing
        + tokens::spacing::SM
        + px(2.)
        + if spec.tree.is_some() {
            icon_size
        } else {
            px(0.)
        }
}

/// メニュー外でも同じ行の見た目を使えるようにする（クイック検索・ツール一覧など）。
pub fn menu_row(spec: MenuItemSpec, show_icon_slot: bool, cx: &App) -> Stateful<gpui::Div> {
    menu_item(spec, show_icon_slot, cx)
}

pub(super) fn menu_item(spec: MenuItemSpec, show_icon_slot: bool, cx: &App) -> Stateful<gpui::Div> {
    let id = spec.id.clone();
    let enabled = spec.enabled;
    let selected = enabled && spec.selected;
    let colors = theme::colors(cx);
    let shortcut_and_submenu = spec.shortcut.is_some() && spec.submenu;
    let (font_size, icon_size) = row_metrics(spec.size);
    let lead_padding = row_lead_padding(spec.size, spec.indent);
    let (pr, gap_after_icon, cell_icon_size) = match spec.size {
        MenuRowSize::Menu => (tokens::spacing::SM, tokens::spacing::SM, px(16.)),
        MenuRowSize::Dense => (px(6.), px(6.), px(14.)),
    };
    let row_height = match spec.size {
        MenuRowSize::Menu => tokens::size::MENU_ROW_HEIGHT,
        MenuRowSize::Dense => tokens::size::COMPACT_ROW_HEIGHT,
    };
    let tree_icon = match spec.tree {
        Some(TreeItem::Group { expanded: true }) => Some(IconName::ChevronDown),
        Some(TreeItem::Group { expanded: false }) => Some(IconName::ChevronRight),
        Some(TreeItem::Leaf) => None,
        None => None,
    };
    let icon_tone_color = match spec.icon_tone {
        MenuIconTone::Warning => Some(colors.status_warning_text),
        MenuIconTone::Danger => Some(colors.status_danger_text),
        MenuIconTone::Default => None,
    };
    let label_color = if !enabled {
        colors.text_tertiary
    } else if selected {
        colors.accent_on_accent
    } else if spec.danger {
        colors.status_danger_text
    } else {
        colors.text_primary
    };
    let mut item = div()
        .id(ElementId::Name(id))
        .h(row_height)
        .flex_shrink_0()
        .w_full()
        .pr(pr)
        .pl(lead_padding)
        .rounded(tokens::radius::MENU_ITEM)
        .border_1()
        .border_color(gpui::rgba(0x00000000))
        .when(selected, |item| item.bg(colors.accent_base))
        .flex()
        .items_center()
        .text_size(font_size)
        .line_height(match spec.size {
            MenuRowSize::Menu => tokens::typography::LINE_HEIGHT_MENU,
            MenuRowSize::Dense => tokens::typography::LINE_HEIGHT_SM,
        })
        .whitespace_nowrap()
        .text_color(if !enabled {
            colors.text_tertiary
        } else if selected {
            colors.accent_on_accent
        } else {
            colors.text_primary
        });
    if enabled {
        item = item.hover(move |style| {
            if selected {
                style
            } else {
                style
                    .bg(colors.accent_base)
                    .text_color(colors.accent_on_accent)
            }
        });
    }
    if let Some(tree_icon) = tree_icon {
        item = item.child(
            div()
                .size(icon_size)
                .flex_shrink_0()
                .flex()
                .items_center()
                .justify_center()
                .child(Icon::new(tree_icon).size(icon_size)),
        );
    }
    if show_icon_slot {
        let mut cell = div()
            .size(icon_size)
            .mr(gap_after_icon)
            .flex_shrink_0()
            .flex()
            .items_center()
            .justify_center();
        if let Some(icon) = spec.icon {
            let icon = Icon::new(icon).size(cell_icon_size);
            cell = cell.child(match icon_tone_color {
                Some(color) => icon.color(color),
                None => icon,
            });
        }
        item = item.child(cell);
    }
    item = item.child(
        div()
            .min_w(px(0.))
            .truncate()
            .text_color(label_color)
            .child(spec.label),
    );
    item = item.child(
        div()
            .flex_1()
            .when(spec.shortcut.is_some() || spec.submenu, |gap| {
                gap.min_w(LABEL_GAP)
            }),
    );
    if let Some(shortcut) = spec.shortcut {
        item = item.child(
            div()
                .min_w(px(0.))
                .truncate()
                .text_color(if selected {
                    colors.accent_on_accent
                } else {
                    colors.text_secondary
                })
                .child(shortcut),
        );
    }
    if shortcut_and_submenu {
        item = item.child(div().w(LABEL_GAP).flex_shrink_0());
    }
    if spec.submenu {
        item = item.child(Icon::new(IconName::ChevronRight).size(CHEVRON_SIZE).color(
            if selected {
                colors.accent_on_accent
            } else if enabled {
                colors.text_secondary
            } else {
                colors.text_tertiary
            },
        ));
    }
    item
}
