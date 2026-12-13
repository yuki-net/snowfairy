//! パネルの操作。確認と入力のダイアログを挟み、結果の依頼を本体へ知らせる。

use gpui::{AppContext, Context};
use sf_protocol::extension_ui::{
    DialogField, DialogOutcome, DialogRequest, DialogResult, DialogTone, PanelsActionOutcome,
    UiActionEvent, UiButton, UiEffect, UiNode, UiNodeId, UiNodeKind, parse_effects,
};
use sf_ui_kit::components::PanelDialog;
use sf_workspace::client_state::PanelsSession;

use super::state::{PanelKey, PendingAction, V2PanelsEvent, V2PanelsFeature, run};
use super::view::NodeChildren;

/// 入力を促すダイアログの入力欄キー。
const PROMPT_FIELD: &str = "value";

impl V2PanelsFeature {
    /// 宣言ツリーの描画器から返る操作を処理する。
    pub(super) fn on_panel_action(
        &mut self,
        key: &PanelKey,
        event: UiActionEvent,
        cx: &mut Context<Self>,
    ) {
        let button = self
            .panels
            .iter()
            .find(|panel| PanelKey::of(panel) == *key)
            .and_then(|panel| find_button(&panel.panel.root, &event.node))
            .cloned();
        let extension_id = key.extension_id.clone();
        match button {
            Some(UiButton {
                prompt: Some(title),
                ..
            }) => {
                let request = DialogRequest::new(dialog_id(&event), title, "OK")
                    .field(DialogField::new(PROMPT_FIELD, "入力"))
                    .cancel("キャンセル");
                self.open_dialog(request, extension_id, event, true, cx);
            }
            Some(UiButton {
                confirm: Some(message),
                ..
            }) => {
                let request = confirmation(&event, message);
                self.open_dialog(request, extension_id, event, false, cx);
            }
            _ => self.send(extension_id, event, false, cx),
        }
    }

    fn send(
        &mut self,
        extension_id: String,
        event: UiActionEvent,
        confirmed: bool,
        cx: &mut Context<Self>,
    ) {
        let generation = self.generation;
        let future = self
            .session
            .act(self.workspace.as_ref(), &extension_id, &event, confirmed);
        run(future, cx, move |feature, result, cx| {
            if feature.generation != generation {
                return;
            }
            match result {
                Ok(PanelsActionOutcome::Called(value)) => {
                    feature.error = None;
                    feature.request_environments(&extension_id, parse_effects(&value), cx);
                    feature.refresh(cx);
                }
                Ok(PanelsActionOutcome::NeedsConfirmation) => {
                    let message = format!("{} の操作は元に戻せません。", event.action.as_str());
                    let request = confirmation(&event, message);
                    feature.open_dialog(request, extension_id, event, false, cx);
                }
                Err(error) => {
                    feature.error = Some(error.to_string());
                    feature.refresh(cx);
                }
            }
            cx.notify();
        });
    }

    fn request_environments(
        &mut self,
        extension_id: &str,
        effects: Vec<UiEffect>,
        cx: &mut Context<Self>,
    ) {
        let Some(workspace) = self.workspace.clone() else {
            return;
        };
        for effect in effects {
            let workspace = workspace.clone();
            let environment = |id: &str| PanelsSession::environment_id(extension_id, id);
            cx.emit(match effect {
                UiEffect::OpenEnvironment(id) => V2PanelsEvent::Open {
                    workspace,
                    environment: environment(&id),
                },
                UiEffect::CloseEnvironment => V2PanelsEvent::Close { workspace },
                UiEffect::DiscardEnvironment(id) => V2PanelsEvent::Discard {
                    workspace,
                    environment: environment(&id),
                },
            });
        }
    }

    fn open_dialog(
        &mut self,
        request: DialogRequest,
        extension_id: String,
        event: UiActionEvent,
        prompt: bool,
        cx: &mut Context<Self>,
    ) {
        if let Err(error) = request.validate() {
            self.error = Some(error);
            cx.notify();
            return;
        }
        let dialog = cx.new(|cx| PanelDialog::new(request, cx));
        let subscription = cx.subscribe(&dialog, |this, _, result: &DialogResult, cx| {
            this.finish_dialog(result, cx)
        });
        self.header_open = None;
        self.dialog = Some(dialog);
        self._dialog_subscription = Some(subscription);
        self.pending = Some(PendingAction {
            extension_id,
            event,
            prompt,
        });
        cx.notify();
    }

    pub(super) fn close_dialog(&mut self) {
        self.pending = None;
        self.dialog = None;
        self._dialog_subscription = None;
    }

    pub(super) fn finish_dialog(&mut self, result: &DialogResult, cx: &mut Context<Self>) {
        let pending = self.pending.take();
        self.close_dialog();
        cx.notify();
        let (DialogOutcome::Confirmed(values), Some(mut pending)) = (&result.outcome, pending)
        else {
            return;
        };
        if pending.prompt {
            let value = values.get(PROMPT_FIELD).map(str::trim).unwrap_or_default();
            if value.is_empty() {
                return;
            }
            pending.event.value = Some(value.to_owned());
        }
        self.send(pending.extension_id, pending.event, true, cx);
    }
}

/// ダイアログの ID。
///
/// 元ノード ID から作らない。共通の上限（128 バイト）に内部の接頭辞と接尾辞を
/// 足すと、長いノード ID で検証に落ちるため。同時に開くダイアログは 1 つだけ。
fn dialog_id(_event: &UiActionEvent) -> String {
    "v2-panels.dialog".to_owned()
}

fn confirmation(event: &UiActionEvent, message: String) -> DialogRequest {
    DialogRequest::new(dialog_id(event), "この操作を実行しますか？", "実行")
        .message(message)
        .cancel("戻る")
        .tone(DialogTone::Warning)
}

fn find_button<'a>(node: &'a UiNode, id: &UiNodeId) -> Option<&'a UiButton> {
    if node.id == *id
        && let UiNodeKind::Button(button) = &node.kind
    {
        return Some(button);
    }
    node.children()
        .into_iter()
        .find_map(|child| find_button(child, id))
}
