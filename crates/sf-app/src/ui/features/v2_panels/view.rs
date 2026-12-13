//! v2 パネルの描画。拡張ごとに宣言を共通描画器へ渡す。

use gpui::{Context, Render, Window, prelude::*};
use sf_protocol::extension_ui::{
    MAX_PANEL_UI_ROWS, UiAction, UiActionEvent, UiBinding, UiItem, UiItemKey, UiNode, UiNodeId,
    UiNodeKind, UiState,
};
use sf_ui_kit::components::{
    PanelInputKey, PanelUiInputs, SearchInput, SearchInputEvent, panel_items, panel_text_value,
    panel_ui_with_inputs,
};

use super::V2PanelsFeature;
use super::state::PanelViewState;

impl V2PanelsFeature {
    /// 入力欄の Entity を用意する。初回だけ作り、パネル更新で作り直す。
    fn inputs_for(&mut self, index: usize, cx: &mut Context<Self>) -> PanelUiInputs {
        let mut inputs = PanelUiInputs::new();
        let Some(view) = self.panels.get_mut(index) else {
            return inputs;
        };
        if view.inputs.is_empty() {
            collect_inputs(view, cx);
        }
        inputs.extend(
            view.inputs
                .iter()
                .map(|(key, entity)| (key.clone(), entity.clone())),
        );
        inputs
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

/// 宣言ツリーの入力欄を `SearchInput` の Entity へ写す。
///
/// 初期値と placeholder は宣言から解決する。Enter の確定はその入力欄の `action` として
/// 拡張へ送る（Entity 経路は共有描画器の action 処理より先に返るため、ここで受ける）。
fn collect_inputs(view: &mut PanelViewState, cx: &mut Context<V2PanelsFeature>) {
    let mut declared = Vec::new();
    collect_inputs_in(&view.state, &view.panel.root, None, &mut declared);
    let extension_id = view.extension_id.clone();
    for input in declared {
        if view.inputs.contains_key(&input.key) {
            continue;
        }
        let entity = cx.new(|cx| {
            let mut field = SearchInput::new(&input.placeholder, cx);
            if !input.value.is_empty() {
                field.set_text(input.value.clone(), cx);
            }
            field
        });
        if let Some(action) = input.action.clone() {
            let extension = extension_id.clone();
            let node = input.node.clone();
            let item = input.item.clone();
            let subscription = cx.subscribe(&entity, move |feature, _, event, cx| {
                let SearchInputEvent::Submitted(value) = event else {
                    return;
                };
                feature.on_panel_action(
                    &extension,
                    UiActionEvent {
                        node: node.clone(),
                        action: action.clone(),
                        item: item.clone(),
                        value: Some(value.clone()),
                    },
                    cx,
                );
            });
            view.input_subscriptions.push(subscription);
        }
        view.inputs.insert(input.key, entity);
    }
}

/// 宣言ツリーを辿り、入力欄を集める。繰返し項目は行ごとに展開する。
fn collect_inputs_in(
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
                    collect_inputs_in(state, &list.item, Some(row), declared);
                }
            }
            UiNodeKind::Tree(tree) => {
                for row in rows(state, &tree.items, item) {
                    collect_inputs_in(state, &tree.item, Some(row), declared);
                }
            }
            _ => collect_inputs_in(state, child, item, declared),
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
        let mut column = gpui::div().flex().flex_col().gap_2().p_2();
        for index in 0..self.panels.len() {
            let (extension_id, panel, state) = {
                let view = &self.panels[index];
                (
                    view.extension_id.clone(),
                    view.panel.clone(),
                    view.state.clone(),
                )
            };
            let inputs = self.inputs_for(index, cx);
            let entity = cx.entity();
            let header = gpui::div()
                .text_size(gpui::px(11.0))
                .child(extension_id.clone());
            let body = panel_ui_with_inputs(
                &panel,
                &state,
                &inputs,
                move |event, _, cx| {
                    entity.update(cx, |feature, cx| {
                        feature.on_panel_action(&extension_id, event, cx)
                    });
                },
                cx,
            );
            column = column.child(header).child(body);
            if let Some(error) = self.panels[index].error.clone() {
                column = column.child(gpui::div().text_size(gpui::px(11.0)).child(error));
            }
        }
        // パネルが 1 件も無いと、取得の失敗はどこにも出ない。
        if self.panels.is_empty()
            && let Some(error) = self.fetch_error.clone()
        {
            column = column.child(gpui::div().text_size(gpui::px(11.0)).child(error));
        }
        if let Some(dialog) = self.dialog.clone() {
            column = column.child(dialog);
        }
        column.into_any_element()
    }
}

/// 子ノードの列挙。`UiNodeKind` の容器だけを辿る。
trait NodeChildren {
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
            | UiNodeKind::Separator(_) => Vec::new(),
        }
    }
}
