//! v2 パネル機能の状態と worker 往復。
//!
//! 宣言の取得と操作は専用 worker で直列化する。表示中だけ取得し、破壊的操作は
//! 共通ダイアログで確認してから `confirmed` で再送する。

use std::collections::BTreeMap;

use gpui::{AppContext, Context, Entity};
use sf_protocol::editor_core::WorkspaceId;
use sf_protocol::extension_ui::{
    DialogOutcome, DialogRequest, DialogResult, DialogTone, HostPanel, PanelsActionOutcome,
    UiActionEvent, UiState,
};

use crate::ui::client_adapter::ClientWorker;
use sf_ui_kit::components::{PanelDialog, SearchInput};

use sf_workspace::client_state::PanelsSession;

use super::V2PanelsFeature;

/// 宣言の取得と操作を worker thread で行う。
pub(crate) struct PanelsWorker {
    session: PanelsSession,
    workspace: Option<WorkspaceId>,
}

impl PanelsWorker {
    pub(crate) fn new(session: PanelsSession, workspace: Option<WorkspaceId>) -> Self {
        Self { session, workspace }
    }

    fn refresh(&mut self) -> Result<Vec<HostPanel>, String> {
        self.session.refresh(self.workspace.as_ref());
        if let Some(error) = self.session.error() {
            return Err(error.to_owned());
        }
        Ok(self.session.panels().to_vec())
    }

    fn act(
        &mut self,
        extension_id: &str,
        event: &UiActionEvent,
        confirmed: bool,
    ) -> Result<PanelsActionOutcome, String> {
        self.session
            .act(self.workspace.as_ref(), extension_id, event, confirmed)
    }
}

/// 1 拡張分の表示状態。入力欄の Entity は描画時に作って保持する。
pub(super) struct PanelViewState {
    pub(super) extension_id: String,
    pub(super) panel: sf_protocol::extension_ui::PanelUi,
    pub(super) state: UiState,
    pub(super) inputs: BTreeMap<sf_protocol::extension_ui::UiNodeId, Entity<SearchInput>>,
    pub(super) error: Option<String>,
}

pub(super) struct PendingAction {
    pub(super) extension_id: String,
    pub(super) event: UiActionEvent,
}

impl V2PanelsFeature {
    pub(crate) fn new(worker: ClientWorker<PanelsWorker>) -> Self {
        Self {
            worker,
            panels: Vec::new(),
            busy: false,
            visible: false,
            workspace: None,
            pending: None,
            dialog: None,
            _dialog_subscription: None,
        }
    }

    /// パネルの表示状態を Shell から受け取る。表示中だけ取得する。
    pub(crate) fn set_visible(&mut self, visible: bool, cx: &mut Context<Self>) {
        if self.visible == visible {
            return;
        }
        self.visible = visible;
        if visible {
            self.refresh(cx);
        }
    }

    /// 表示中の Workspace を反映する。変われば宣言を取り直し、確認待ちの操作は捨てる。
    pub(crate) fn set_workspace(&mut self, workspace: Option<WorkspaceId>, cx: &mut Context<Self>) {
        if self.workspace == workspace {
            return;
        }
        self.workspace = workspace.clone();
        self.panels.clear();
        self.pending = None;
        self.dialog = None;
        self._dialog_subscription = None;
        // 進行中の取得は旧 Workspace のものなので、切り替えを worker に積んでから取り直す。
        let admitted = self.worker.submit(
            cx,
            move |worker| {
                worker.workspace = workspace;
                Ok(())
            },
            |feature, _: Result<(), String>, cx| {
                feature.busy = false;
                feature.refresh(cx);
            },
        );
        if let Err(error) = admitted {
            self.apply_error(error);
        }
        cx.notify();
    }

    /// 宣言を取り直す。非表示の間は要求を出さない。
    pub(crate) fn refresh(&mut self, cx: &mut Context<Self>) {
        if !self.visible {
            return;
        }
        if self.busy {
            return;
        }
        self.busy = true;
        let admitted = self.worker.submit(
            cx,
            |worker| worker.refresh(),
            |feature, result: Result<Vec<HostPanel>, String>, cx| {
                feature.busy = false;
                match result {
                    Ok(panels) => feature.apply_panels(panels),
                    Err(error) => feature.apply_error(error),
                }
                cx.notify();
            },
        );
        if let Err(error) = admitted {
            self.busy = false;
            self.apply_error(error);
            cx.notify();
        }
    }

    fn apply_panels(&mut self, panels: Vec<HostPanel>) {
        self.panels = panels
            .into_iter()
            .map(|panel| PanelViewState {
                extension_id: panel.extension_id,
                panel: panel.panel,
                state: panel.state,
                inputs: BTreeMap::new(),
                error: None,
            })
            .collect();
    }

    fn apply_error(&mut self, error: String) {
        for panel in &mut self.panels {
            panel.error = Some(error.clone());
        }
    }

    /// 宣言ツリーの描画器から返る操作を処理する。
    pub(super) fn on_panel_action(
        &mut self,
        extension_id: &str,
        event: UiActionEvent,
        cx: &mut Context<Self>,
    ) {
        let worker_extension = extension_id.to_owned();
        let worker_event = event.clone();
        let dialog_extension = extension_id.to_owned();
        let dialog_event = event.clone();
        let admitted = self.worker.submit(
            cx,
            move |worker| worker.act(&worker_extension, &worker_event, false),
            move |feature, result, cx| {
                feature.finish_action(&dialog_extension, &dialog_event, result, cx);
            },
        );
        if admitted.is_err() {
            self.apply_error("パネル操作を受け付けられません".to_owned());
            cx.notify();
        }
    }

    fn finish_action(
        &mut self,
        extension_id: &str,
        event: &UiActionEvent,
        result: Result<PanelsActionOutcome, String>,
        cx: &mut Context<Self>,
    ) {
        match result {
            Ok(PanelsActionOutcome::Called(_)) => self.refresh(cx),
            Ok(PanelsActionOutcome::NeedsConfirmation) => {
                self.confirm_destructive(extension_id, event, cx);
            }
            Err(error) => {
                self.apply_error(error);
                cx.notify();
            }
        }
    }

    /// 破壊的操作の確認を求める。ダイアログの確定で `confirmed` を送る。
    pub(super) fn confirm_destructive(
        &mut self,
        extension_id: &str,
        event: &UiActionEvent,
        cx: &mut Context<Self>,
    ) {
        let request = DialogRequest::new(
            format!("{}.confirm", event.node.as_str()),
            "破壊的な操作を実行しますか？",
            "実行",
        )
        .message(format!(
            "{} の操作は元に戻せません。",
            event.action.as_str()
        ))
        .cancel("戻る")
        .tone(DialogTone::Warning);
        if request.validate_ui().is_err() {
            return;
        }
        let dialog = cx.new(|cx| PanelDialog::new(request, cx));
        let subscription = cx.subscribe(&dialog, |this, _, result: &DialogResult, cx| {
            this.finish_dialog(result, cx)
        });
        self.dialog = Some(dialog);
        self._dialog_subscription = Some(subscription);
        self.pending = Some(PendingAction {
            extension_id: extension_id.to_owned(),
            event: event.clone(),
        });
        cx.notify();
    }

    fn finish_dialog(&mut self, result: &DialogResult, cx: &mut Context<Self>) {
        let pending = self.pending.take();
        self.dialog = None;
        self._dialog_subscription = None;
        if !matches!(result.outcome, DialogOutcome::Confirmed(_)) {
            cx.notify();
            return;
        }
        let Some(pending) = pending else {
            cx.notify();
            return;
        };
        let dialog_extension = pending.extension_id.clone();
        let dialog_event = pending.event.clone();
        let admitted = self.worker.submit(
            cx,
            move |worker| worker.act(&pending.extension_id, &pending.event, true),
            move |feature, result, cx| {
                feature.finish_action(&dialog_extension, &dialog_event, result, cx);
            },
        );
        if admitted.is_err() {
            self.apply_error("パネル操作を受け付けられません".to_owned());
            cx.notify();
        }
    }
}
