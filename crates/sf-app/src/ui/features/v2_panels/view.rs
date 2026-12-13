//! v2 パネルの描画。拡張ごとに宣言を共通描画器へ渡す。

use std::collections::BTreeMap;

use gpui::{Context, Render, Window, prelude::*};
use sf_protocol::extension_ui::{UiNode, UiNodeId, UiNodeKind};
use sf_ui_kit::components::{PanelUiInputs, SearchInput, panel_ui_with_inputs};

use super::V2PanelsFeature;

impl V2PanelsFeature {
    /// 入力欄の Entity を用意する。初回だけ作り、パネル更新で作り直す。
    fn inputs_for(&mut self, index: usize, cx: &mut Context<Self>) -> PanelUiInputs {
        let mut inputs = BTreeMap::new();
        let Some(view) = self.panels.get_mut(index) else {
            return inputs;
        };
        if view.inputs.is_empty() {
            collect_inputs(&view.panel.root, &mut view.inputs, cx);
        }
        inputs.extend(
            view.inputs
                .iter()
                .map(|(id, entity)| (id.clone(), entity.clone())),
        );
        inputs
    }
}

/// 宣言ツリーの入力欄を `SearchInput` の Entity へ写す。
fn collect_inputs(
    node: &UiNode,
    inputs: &mut BTreeMap<UiNodeId, gpui::Entity<SearchInput>>,
    cx: &mut Context<V2PanelsFeature>,
) {
    if let UiNodeKind::Input(_) = &node.kind
        && !inputs.contains_key(&node.id)
    {
        inputs.insert(node.id.clone(), cx.new(|cx| SearchInput::new("", cx)));
    }
    for child in node.children() {
        collect_inputs(child, inputs, cx);
    }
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
