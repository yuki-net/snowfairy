//! v2 パネルの描画。宣言を共通描画器へ渡し、複数あればタブで切り替える。

use gpui::{AnyElement, Context, Render, Window, div, prelude::*};
use sf_protocol::extension_ui::{
    MAX_PANEL_UI_ROWS, UiAction, UiActionEvent, UiBinding, UiItem, UiItemKey, UiNode, UiNodeId,
    UiNodeKind, UiState,
};
use sf_ui_kit::components::{
    PanelInputKey, PanelUiInputs, ScrollAxis, SearchInput, SearchInputEvent, TextFieldSize,
    TextStyle, action_button_with_id, panel_items, panel_text_value, panel_ui_with_inputs,
    scroll_viewport, text,
};

use super::V2PanelsFeature;
use super::feature::PanelKey;

impl V2PanelsFeature {
    /// 入力欄の Entity を用意する。パネル更新をまたいで入力中の文字を保つ。
    fn inputs_for(
        &mut self,
        key: &PanelKey,
        panel: &sf_protocol::extension_ui::HostPanel,
        cx: &mut Context<Self>,
    ) -> PanelUiInputs {
        let mut declared = Vec::new();
        collect_inputs(&panel.state, &panel.panel.root, None, &mut declared);
        let mut inputs = PanelUiInputs::new();
        for input in declared {
            let slot = (key.clone(), input.key.clone());
            let entity = match self.inputs.get(&slot) {
                Some(entity) => entity.clone(),
                None => {
                    let entity = cx.new(|cx| {
                        let mut field =
                            SearchInput::input(&input.placeholder, TextFieldSize::Sm, cx);
                        if !input.value.is_empty() {
                            field.set_text(input.value.clone(), cx);
                        }
                        field
                    });
                    if let Some(action) = input.action.clone() {
                        let subscription = subscribe_input(
                            cx,
                            &entity,
                            key.clone(),
                            input.node.clone(),
                            action,
                            input.item.clone(),
                        );
                        self.input_subscriptions.insert(slot.clone(), subscription);
                    }
                    self.inputs.insert(slot, entity.clone());
                    entity
                }
            };
            inputs.insert(input.key.clone(), entity);
        }
        inputs
    }

    /// 1 つのパネルの本体。
    pub(super) fn render_panel(
        &mut self,
        key: &PanelKey,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let panel = self
            .panels
            .iter()
            .find(|panel| PanelKey::of(panel) == *key)?
            .clone();
        let inputs = self.inputs_for(key, &panel, cx);
        let entity = cx.entity();
        let key = key.clone();
        Some(panel_ui_with_inputs(
            &panel.panel,
            &panel.state,
            &inputs,
            move |event, _, cx| {
                entity.update(cx, |feature, cx| feature.on_panel_action(&key, event, cx));
            },
            cx,
        ))
    }
}

/// 入力欄の宣言。繰返し項目の中では行ごとに 1 つずつ集める。
struct DeclaredInput {
    key: PanelInputKey,
    node: UiNodeId,
    action: Option<UiAction>,
    item: Option<UiItemKey>,
    value: String,
    placeholder: String,
}

/// 入力欄の確定を Feature の操作として購読する。
fn subscribe_input(
    cx: &mut Context<V2PanelsFeature>,
    entity: &gpui::Entity<SearchInput>,
    key: PanelKey,
    node: UiNodeId,
    action: UiAction,
    item: Option<UiItemKey>,
) -> gpui::Subscription {
    cx.subscribe(entity, move |feature, _, event, cx| {
        let SearchInputEvent::Submitted(value) = event else {
            return;
        };
        feature.on_panel_action(
            &key,
            UiActionEvent {
                node: node.clone(),
                action: action.clone(),
                item: item.clone(),
                value: Some(value.clone()),
            },
            cx,
        );
    })
}

/// 宣言ツリーを辿り、入力欄を集める。繰返し項目は行ごとに展開する。
fn collect_inputs(
    state: &UiState,
    node: &UiNode,
    item: Option<&UiItem>,
    declared: &mut Vec<DeclaredInput>,
) {
    if let UiNodeKind::Input(input) = &node.kind {
        declared.push(DeclaredInput {
            key: PanelInputKey::of(&node.id, item),
            node: node.id.clone(),
            action: input.action.clone(),
            item: item.map(|entry| entry.key.clone()),
            value: panel_text_value(state, &input.value, item),
            placeholder: input
                .placeholder
                .as_ref()
                .map(|binding| panel_text_value(state, binding, item))
                .unwrap_or_default(),
        });
    }
    for child in node.children() {
        match &child.kind {
            UiNodeKind::List(list) => {
                for row in rows(state, &list.items, item) {
                    collect_inputs(state, &list.item, Some(row), declared);
                }
            }
            UiNodeKind::Tree(tree) => {
                for row in rows(state, &tree.items, item) {
                    collect_inputs(state, &tree.item, Some(row), declared);
                }
            }
            _ => collect_inputs(state, child, item, declared),
        }
    }
}

/// 行リストの項目。上限は描画器と同じ。
fn rows<'b>(state: &'b UiState, binding: &'b UiBinding, item: Option<&'b UiItem>) -> &'b [UiItem] {
    let items = panel_items(state, binding, item);
    &items[..items.len().min(MAX_PANEL_UI_ROWS)]
}

impl Render for V2PanelsFeature {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let tabs: Vec<_> = self
            .panels
            .iter()
            .filter(|panel| !panel.header)
            .map(|panel| {
                let title = panel
                    .title
                    .clone()
                    .unwrap_or_else(|| panel.extension_id.clone());
                (PanelKey::of(panel), title)
            })
            .collect();
        let selected = self
            .selected
            .clone()
            .filter(|selected| tabs.iter().any(|(key, _)| key == selected))
            .or_else(|| tabs.first().map(|(key, _)| key.clone()));
        let mut column = div().w_full().flex().flex_col().gap_2().p_2();
        if tabs.len() > 1 {
            let mut bar = div().flex().flex_row().flex_wrap().gap_1();
            for (index, (key, title)) in tabs.iter().enumerate() {
                let key = key.clone();
                let primary = selected.as_ref() == Some(&key);
                bar = bar.child(
                    action_button_with_id(("v2-panel-tab", index), title.clone(), primary, cx)
                        .on_click(cx.listener(move |feature, _, _, cx| {
                            feature.selected = Some(key.clone());
                            cx.notify();
                        })),
                );
            }
            column = column.child(bar);
        }
        if let Some(error) = self.error.clone() {
            column = column.child(text(TextStyle::Small, error, cx));
        }
        column = column.children(selected.and_then(|key| self.render_panel(&key, cx)));
        scroll_viewport("v2-panels", ScrollAxis::Vertical, &self.scroll, column, cx)
    }
}

/// 子ノードの列挙。`UiNodeKind` の容器だけを辿る。
pub(super) trait NodeChildren {
    fn children(&self) -> Vec<&UiNode>;
}

impl NodeChildren for UiNode {
    fn children(&self) -> Vec<&UiNode> {
        match &self.kind {
            UiNodeKind::Column(container) | UiNodeKind::Row(container) => {
                container.children.iter().collect()
            }
            UiNodeKind::Split(split) => split.children.iter().collect(),
            UiNodeKind::Form(form) => form.children.iter().collect(),
            UiNodeKind::List(list) => vec![list.item.as_ref()],
            UiNodeKind::Tree(tree) => vec![tree.item.as_ref()],
            UiNodeKind::Scroll(scroll) => vec![scroll.child.as_ref()],
            UiNodeKind::Text(_)
            | UiNodeKind::Button(_)
            | UiNodeKind::Input(_)
            | UiNodeKind::Separator(_)
            | UiNodeKind::Diff(_) => Vec::new(),
        }
    }
}
