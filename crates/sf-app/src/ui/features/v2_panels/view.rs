//! v2 パネルの描画。宣言を共通描画器へ渡し、複数あればタブで切り替える。

use gpui::{AnyElement, Context, Render, Window, div, prelude::*, px};
use sf_protocol::extension_ui::{UiNode, UiNodeId, UiNodeKind};
use sf_ui_kit::components::{
    PanelUiInputs, ScrollAxis, SearchInput, action_button_with_id, panel_ui_with_inputs,
    scroll_viewport,
};

use super::V2PanelsFeature;
use super::state::PanelKey;

impl V2PanelsFeature {
    /// 入力欄の Entity を用意する。パネル更新をまたいで入力中の文字を保つ。
    fn inputs_for(
        &mut self,
        key: &PanelKey,
        root: &UiNode,
        cx: &mut Context<Self>,
    ) -> PanelUiInputs {
        let mut ids = Vec::new();
        collect_inputs(root, &mut ids);
        let mut inputs = PanelUiInputs::new();
        for id in ids {
            let entity = self
                .inputs
                .entry((key.clone(), id.clone()))
                .or_insert_with(|| cx.new(|cx| SearchInput::new("", cx)))
                .clone();
            inputs.insert(id, entity);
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
        let inputs = self.inputs_for(key, &panel.panel.root, cx);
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

/// 宣言ツリーの入力欄を集める。
fn collect_inputs(node: &UiNode, inputs: &mut Vec<UiNodeId>) {
    if let UiNodeKind::Input(_) = &node.kind {
        inputs.push(node.id.clone());
    }
    for child in node.children() {
        collect_inputs(child, inputs);
    }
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
            column = column.child(div().text_size(px(11.0)).child(error));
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
