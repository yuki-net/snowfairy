//! `PanelUi` を GPUI 要素へ変換する唯一の描画器。
//!
//! 機能側は「ツリー + 状態 + アクションハンドラ」だけを渡す。値の解決、
//! リストの繰り返し、イベントの組み立てはここで行う。

use std::cell::Cell;
use std::collections::BTreeMap;
use std::rc::Rc;

use gpui::{AnyElement, App, Entity, FontWeight, SharedString, Window, div, prelude::*, px};
use sf_protocol::extension_ui::{
    MAX_PANEL_UI_NODES, MAX_PANEL_UI_ROWS, PanelUi, ScrollAxis, UiAction, UiActionEvent, UiAxis,
    UiBinding, UiBox, UiButton, UiFill, UiForm, UiInput, UiItem, UiItemKey, UiJustify, UiList,
    UiNode, UiNodeId, UiNodeKind, UiScroll, UiSeparator, UiSplit, UiState, UiText, UiTone, UiTree,
    UiValue, UiWeight,
};

use crate::view::components::{SearchInput, action_button_with_id, separator};
use crate::view::theme;

mod diff;
mod diff_rows;
mod facade;
mod values;
use facade::Handler;
pub use facade::{PanelInputKey, PanelUiInputs, panel_ui, panel_ui_with_inputs};
pub use values::{panel_items, panel_text_value};

struct Renderer<'a> {
    state: &'a UiState,
    inputs: &'a PanelUiInputs,
    handler: Handler,
    cx: &'a App,
    rendered: Cell<usize>,
}

impl Renderer<'_> {
    fn node(&self, node: &UiNode, item: Option<&UiItem>) -> Option<AnyElement> {
        let rendered = self.rendered.get() + 1;
        if rendered > MAX_PANEL_UI_NODES {
            tracing::warn!(
                limit = MAX_PANEL_UI_NODES,
                "パネル UI の描画ノード数が上限を超えたため切り捨てます"
            );
            return None;
        }
        self.rendered.set(rendered);
        if let Some(visible) = &node.visible
            && !self.boolean(visible, item)
        {
            return None;
        }
        Some(match &node.kind {
            UiNodeKind::Column(container) => self.container(node, container, false, item),
            UiNodeKind::Row(container) => self.container(node, container, true, item),
            UiNodeKind::Split(split) => self.split(node, split, item),
            UiNodeKind::Text(text) => self.text(node, text, item),
            UiNodeKind::Button(button) => self.button(node, button, item),
            UiNodeKind::Input(input) => self.input(node, input, item),
            UiNodeKind::List(list) => self.list(node, list, item),
            UiNodeKind::Tree(tree) => self.tree(node, tree, item),
            UiNodeKind::Form(form) => self.form(node, form, item),
            UiNodeKind::Scroll(scroll) => self.scroll(node, scroll, item),
            UiNodeKind::Separator(separator) => self.separator(separator),
            UiNodeKind::Diff(diff) => self.diff(node, diff, item),
        })
    }

    fn container(
        &self,
        node: &UiNode,
        container: &UiBox,
        horizontal: bool,
        item: Option<&UiItem>,
    ) -> AnyElement {
        let element_id = self.element_id(node, item);
        let debug_id = element_id.to_string();
        let mut element = div()
            .debug_selector(move || debug_id)
            .id(element_id)
            .flex()
            .when(horizontal, |element| {
                element.flex_row().flex_wrap().items_center()
            })
            .when(!horizontal, |element| element.flex_col())
            .gap(px(container.gap))
            .when(container.padding > 0.0, |element| {
                element.p(px(container.padding))
            })
            .when(container.padding_x > 0.0, |element| {
                element.px(px(container.padding_x))
            })
            .when(container.padding_top > 0.0, |element| {
                element.pt(px(container.padding_top))
            })
            .when(container.padding_bottom > 0.0, |element| {
                element.pb(px(container.padding_bottom))
            })
            .when(container.margin_top > 0.0, |element| {
                element.mt(px(container.margin_top))
            })
            .when(container.justify == UiJustify::Between, |element| {
                element.justify_between()
            })
            .when(container.fill == Some(UiFill::Card), |element| {
                element
                    .rounded(crate::view::tokens::radius::SURFACE)
                    .bg(theme::colors(self.cx).surface_raised)
            })
            .children(self.children(&container.children, item));
        if horizontal {
            element = element.items_center();
        }
        element.into_any_element()
    }

    fn split(&self, node: &UiNode, split: &UiSplit, item: Option<&UiItem>) -> AnyElement {
        let horizontal = split.direction == UiAxis::Horizontal;
        let element_id = self.element_id(node, item);
        let debug_id = element_id.to_string();
        div()
            .debug_selector(move || debug_id)
            .id(element_id)
            .flex()
            .when(horizontal, |element| element.flex_row())
            .when(!horizontal, |element| element.flex_col())
            .children(split.children.iter().filter_map(|child| {
                self.node(child, item)
                    .map(|element| div().flex_1().min_w(px(0.0)).child(element))
            }))
            .into_any_element()
    }

    fn text(&self, node: &UiNode, text: &UiText, item: Option<&UiItem>) -> AnyElement {
        let color = match text.tone {
            UiTone::Primary => theme::colors(self.cx).text_primary,
            UiTone::Secondary => theme::colors(self.cx).text_secondary,
            UiTone::Danger => theme::colors(self.cx).status_danger_text,
        };
        let element_id = self.element_id(node, item);
        let debug_id = element_id.to_string();
        div()
            .debug_selector(move || debug_id)
            .id(element_id)
            .when(text.weight == UiWeight::Semibold, |element| {
                element.font_weight(FontWeight::SEMIBOLD)
            })
            .text_size(px(text.size.unwrap_or(12.0)))
            .text_color(color)
            .when(text.margin_top > 0.0, |element| {
                element.mt(px(text.margin_top))
            })
            .child(self.text_value(&text.value, item))
            .into_any_element()
    }

    fn button(&self, node: &UiNode, button: &UiButton, item: Option<&UiItem>) -> AnyElement {
        let label = self.text_value(&button.label, item);
        let mut event = self.event(node, &button.action, item, None);
        // ボタンが操作対象を宣言していれば、一覧の項目キーより優先して返す。
        if let Some(target) = &button.item {
            event.item = Some(UiItemKey::new(target.as_str()));
        }
        let handler = self.handler.clone();
        let element_id = self.element_id(node, item);
        let debug_id = element_id.to_string();
        action_button_with_id(
            element_id,
            SharedString::new(label),
            button.primary,
            self.cx,
        )
        .debug_selector(move || debug_id)
        .on_click(move |_, window, cx| handler(event.clone(), window, cx))
        .into_any_element()
    }

    fn input(&self, node: &UiNode, input: &UiInput, item: Option<&UiItem>) -> AnyElement {
        if let Some(entity) = self.inputs.get(&PanelInputKey::of(&node.id, item)) {
            let element_id = self.element_id(node, item);
            let debug_id = element_id.to_string();
            return crate::view::components::form::text_field_frame(self.cx)
                .debug_selector(move || debug_id)
                .flex_1()
                .min_w(px(0.0))
                .child(entity.clone())
                .into_any_element();
        }
        let value = self.text_value(&input.value, item);
        let placeholder = input
            .placeholder
            .as_ref()
            .map(|binding| self.text_value(binding, item))
            .unwrap_or_default();
        let empty = value.is_empty();
        let element_id = self.element_id(node, item);
        let debug_id = element_id.to_string();
        let mut field = div()
            .debug_selector(move || debug_id)
            .id(element_id)
            .h(crate::view::tokens::size::BUTTON_FIELD)
            .px(crate::view::tokens::spacing::MD)
            .flex()
            .items_center()
            .rounded(crate::view::tokens::radius::CONTROL)
            .border_1()
            .border_color(theme::colors(self.cx).focus_outline)
            .bg(theme::colors(self.cx).surface_floating)
            .text_size(px(12.0))
            .text_color(if empty {
                theme::colors(self.cx).text_secondary
            } else {
                theme::colors(self.cx).text_primary
            })
            .child(if empty { placeholder } else { value.clone() });
        if let Some(action) = &input.action {
            let event = self.event(node, action, item, Some(value));
            let handler = self.handler.clone();
            field = field
                .cursor_pointer()
                .on_click(move |_, window, cx| handler(event.clone(), window, cx));
        }
        field.into_any_element()
    }

    fn list(&self, node: &UiNode, list: &UiList, item: Option<&UiItem>) -> AnyElement {
        let element_id = self.element_id(node, item);
        let debug_id = element_id.to_string();
        div()
            .debug_selector(move || debug_id)
            .id(element_id)
            .flex()
            .flex_col()
            .gap(px(list.gap))
            .children(
                self.rows(&list.items, item)
                    .iter()
                    .filter_map(|entry| self.node(&list.item, Some(entry))),
            )
            .into_any_element()
    }

    fn tree(&self, node: &UiNode, tree: &UiTree, item: Option<&UiItem>) -> AnyElement {
        let element_id = self.element_id(node, item);
        let debug_id = element_id.to_string();
        div()
            .debug_selector(move || debug_id)
            .id(element_id)
            .flex()
            .flex_col()
            .gap(px(tree.gap))
            .children(self.rows(&tree.items, item).iter().filter_map(|entry| {
                let depth = entry.get("depth").and_then(UiValue::number).unwrap_or(0.0);
                self.node(&tree.item, Some(entry))
                    .map(|element| div().pl(px(tree.indent * depth as f32)).child(element))
            }))
            .into_any_element()
    }

    fn form(&self, node: &UiNode, form: &UiForm, item: Option<&UiItem>) -> AnyElement {
        let element_id = self.element_id(node, item);
        let debug_id = element_id.to_string();
        div()
            .debug_selector(move || debug_id)
            .id(element_id)
            .flex()
            .flex_col()
            .gap(px(form.gap))
            .children(self.children(&form.children, item))
            .into_any_element()
    }

    fn scroll(&self, node: &UiNode, scroll: &UiScroll, item: Option<&UiItem>) -> AnyElement {
        let child = self
            .node(&scroll.child, item)
            .unwrap_or_else(|| div().into_any_element());
        let element_id = self.element_id(node, item);
        let debug_id = element_id.to_string();
        let mut element = div()
            .debug_selector(move || debug_id)
            .id(element_id)
            .flex_1()
            .min_h(px(0.0))
            .min_w(px(0.0));
        element = match scroll.axis {
            ScrollAxis::Vertical => element.overflow_y_scroll(),
            ScrollAxis::Horizontal => element.overflow_x_scroll(),
            ScrollAxis::Both => element.overflow_scroll(),
        };
        element.child(child).into_any_element()
    }

    fn separator(&self, declaration: &UiSeparator) -> AnyElement {
        let mut element = separator(self.cx);
        if declaration.spacing > 0.0 {
            element = element.mb(px(declaration.spacing));
        }
        element.into_any_element()
    }

    fn children(&self, nodes: &[UiNode], item: Option<&UiItem>) -> Vec<AnyElement> {
        nodes
            .iter()
            .filter_map(|node| self.node(node, item))
            .collect()
    }

    /// リスト項目内のノードは項目キーを前置し、行ごとに hover / scroll /
    /// focus の ElementId を分ける。
    fn element_id(&self, node: &UiNode, item: Option<&UiItem>) -> SharedString {
        match item {
            Some(item) => SharedString::new(format!("{}/{}", item.key.as_str(), node.id.as_str())),
            None => SharedString::new(node.id.as_str()),
        }
    }
}

#[cfg(test)]
mod tests;
