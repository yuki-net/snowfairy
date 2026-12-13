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
use sf_ui_kit::components::{PanelDialog, PanelInputKey, SearchInput};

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
    pub(super) inputs: BTreeMap<PanelInputKey, Entity<SearchInput>>,
    /// 入力欄の確定を購読する。Entity と同じ寿命で持つ。
    pub(super) input_subscriptions: Vec<gpui::Subscription>,
    pub(super) error: Option<String>,
}

pub(super) struct PendingAction {
    pub(super) extension_id: String,
    pub(super) event: UiActionEvent,
    /// 操作を受け付けたときの Workspace 世代。
    pub(super) generation: u64,
}

impl V2PanelsFeature {
    pub(crate) fn new(worker: ClientWorker<PanelsWorker>) -> Self {
        Self {
            worker,
            panels: Vec::new(),
            busy: false,
            visible: false,
            workspace: None,
            generation: 0,
            fetch_error: None,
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
        // 切り替え前に出した要求の結果を、この先の表示へ混ぜない。
        self.generation = self.generation.wrapping_add(1);
        self.panels.clear();
        self.fetch_error = None;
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
        let generation = self.generation;
        let admitted = self.worker.submit(
            cx,
            |worker| worker.refresh(),
            move |feature, result: Result<Vec<HostPanel>, String>, cx| {
                if generation != feature.generation {
                    // 切り替え前の Workspace の結果。今の取得は別の要求が持つ。
                    return;
                }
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
        self.fetch_error = None;
        self.panels = panels
            .into_iter()
            .map(|panel| PanelViewState {
                extension_id: panel.extension_id,
                panel: panel.panel,
                state: panel.state,
                inputs: BTreeMap::new(),
                input_subscriptions: Vec::new(),
                error: None,
            })
            .collect();
    }

    fn apply_error(&mut self, error: String) {
        self.fetch_error = Some(error.clone());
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
        let generation = self.generation;
        let worker_extension = extension_id.to_owned();
        let worker_event = event.clone();
        let dialog_extension = extension_id.to_owned();
        let dialog_event = event.clone();
        let admitted = self.worker.submit(
            cx,
            move |worker| worker.act(&worker_extension, &worker_event, false),
            move |feature, result, cx| {
                feature.finish_action(&dialog_extension, &dialog_event, generation, result, cx);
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
        generation: u64,
        result: Result<PanelsActionOutcome, String>,
        cx: &mut Context<Self>,
    ) {
        if generation != self.generation {
            // 切り替え前の Workspace への操作。別の Workspace では実行しない。
            return;
        }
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
        // ダイアログの ID は元ノード ID から作らない。共通の上限（128 バイト）に
        // 内部の接頭辞と接尾辞を足すと、長いノード ID で検証に落ちる。
        let request =
            DialogRequest::new("v2-panels.confirm", "破壊的な操作を実行しますか？", "実行")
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
            generation: self.generation,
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
        if pending.generation != self.generation {
            // 確認している間に Workspace が変わった。別の Workspace では実行しない。
            cx.notify();
            return;
        }
        let dialog_extension = pending.extension_id.clone();
        let dialog_event = pending.event.clone();
        let generation = pending.generation;
        let admitted = self.worker.submit(
            cx,
            move |worker| worker.act(&pending.extension_id, &pending.event, true),
            move |feature, result, cx| {
                feature.finish_action(&dialog_extension, &dialog_event, generation, result, cx);
            },
        );
        if admitted.is_err() {
            self.apply_error("パネル操作を受け付けられません".to_owned());
            cx.notify();
        }
    }
}
