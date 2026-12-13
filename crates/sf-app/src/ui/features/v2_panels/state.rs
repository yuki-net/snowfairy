//! v2 パネル機能の状態と接続の往復。
//!
//! 取得と操作は接続の Future を実行して反映する。表示中のパネルは宣言された間隔で、
//! それ以外は低い頻度で取り直し、上部バーの入口と後から起動した拡張を反映する。

use std::collections::BTreeMap;
use std::time::Duration;

use gpui::{Context, Entity, EventEmitter, Subscription, Task};
use sf_protocol::editor_core::{TaskId, WorkspaceId};
use sf_protocol::extension_ui::{HostPanel, PanelsError, PanelsFuture, UiActionEvent, UiNodeId};
use sf_ui_kit::components::{PanelDialog, PanelInputKey, ScrollState, SearchInput};
use sf_workspace::client_state::PanelsSession;

/// 前面に無いときの取り直し間隔。
const IDLE_REFRESH: Duration = Duration::from_secs(5);
/// 拡張が指定できる最短の取り直し間隔。
const MIN_REFRESH: Duration = Duration::from_millis(500);

/// 操作の結果として本体へ頼む作業環境の切り替え。
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum V2PanelsEvent {
    Open {
        workspace: WorkspaceId,
        environment: TaskId,
    },
    Close {
        workspace: WorkspaceId,
    },
    Discard {
        workspace: WorkspaceId,
        environment: TaskId,
    },
}

/// 提供元とルートノードで 1 つのパネルを指す。
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct PanelKey {
    pub(super) extension_id: String,
    pub(super) root: UiNodeId,
}

impl PanelKey {
    pub(super) fn of(panel: &HostPanel) -> Self {
        Self {
            extension_id: panel.extension_id.clone(),
            root: panel.panel.root.id.clone(),
        }
    }
}

pub(super) struct PendingAction {
    pub(super) extension_id: String,
    pub(super) event: UiActionEvent,
    pub(super) prompt: bool,
}

pub(crate) struct V2PanelsFeature {
    pub(super) session: PanelsSession,
    pub(super) workspace: Option<WorkspaceId>,
    /// Workspace が変わるたびに進め、古い応答を捨てる。
    pub(super) generation: u64,
    pub(super) panels: Vec<HostPanel>,
    /// 入力欄の Entity。繰返し項目では行ごとに別の Entity にする。
    pub(super) inputs: BTreeMap<(PanelKey, PanelInputKey), Entity<SearchInput>>,
    /// 入力欄の確定の購読。Entity と同じ寿命で持つ。
    pub(super) input_subscriptions: BTreeMap<(PanelKey, PanelInputKey), Subscription>,
    pub(super) error: Option<String>,
    busy: bool,
    refresh_again: bool,
    visible: bool,
    pub(super) selected: Option<PanelKey>,
    /// 上部バーから開いているパネル。
    pub(super) header_open: Option<PanelKey>,
    pub(super) scroll: ScrollState,
    pub(super) header_scroll: ScrollState,
    pub(super) pending: Option<PendingAction>,
    pub(super) dialog: Option<Entity<PanelDialog>>,
    pub(super) _dialog_subscription: Option<Subscription>,
    poll: Option<Task<()>>,
}

impl EventEmitter<V2PanelsEvent> for V2PanelsFeature {}

impl V2PanelsFeature {
    pub(crate) fn new(session: PanelsSession) -> Self {
        Self {
            session,
            workspace: None,
            generation: 0,
            panels: Vec::new(),
            inputs: BTreeMap::new(),
            input_subscriptions: BTreeMap::new(),
            error: None,
            busy: false,
            refresh_again: false,
            visible: false,
            selected: None,
            header_open: None,
            scroll: ScrollState::new(),
            header_scroll: ScrollState::new(),
            pending: None,
            dialog: None,
            _dialog_subscription: None,
            poll: None,
        }
    }

    /// 本体が画面全体へ重ねる確認ダイアログ。
    pub(crate) fn dialog(&self) -> Option<Entity<PanelDialog>> {
        self.dialog.clone()
    }

    /// パネルの表示状態を Shell から受け取る。表示し始めたら取り直す。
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
        self.workspace = workspace;
        self.generation += 1;
        self.panels.clear();
        self.inputs.clear();
        self.input_subscriptions.clear();
        self.error = None;
        self.busy = false;
        self.refresh_again = false;
        self.header_open = None;
        self.close_dialog();
        self.poll = None;
        if self.workspace.is_some() {
            self.refresh(cx);
        }
        cx.notify();
    }

    /// 上部バーの入口の開閉。
    pub(super) fn toggle_header(&mut self, key: PanelKey, cx: &mut Context<Self>) {
        self.header_open = (self.header_open.as_ref() != Some(&key)).then_some(key);
        if self.header_open.is_some() {
            self.refresh(cx);
        }
        cx.notify();
    }

    pub(super) fn close_header(&mut self, cx: &mut Context<Self>) {
        if self.header_open.take().is_some() {
            cx.notify();
        }
    }

    /// 宣言を取り直す。取得中の要求があれば、完了後にもう一度取る。
    pub(crate) fn refresh(&mut self, cx: &mut Context<Self>) {
        if self.busy {
            self.refresh_again = true;
            return;
        }
        self.busy = true;
        self.poll = None;
        let generation = self.generation;
        let future = self.session.list(self.workspace.as_ref());
        run(future, cx, move |feature, result, cx| {
            if feature.generation != generation {
                return;
            }
            feature.busy = false;
            feature.apply_panels(result, cx);
            if std::mem::take(&mut feature.refresh_again) {
                feature.refresh(cx);
            } else {
                feature.schedule_refresh(cx);
            }
        });
    }

    /// 変化がない取得では再描画しない。
    fn apply_panels(
        &mut self,
        result: Result<Vec<HostPanel>, PanelsError>,
        cx: &mut Context<Self>,
    ) {
        match result {
            Ok(panels) if panels != self.panels => {
                self.panels = panels;
                let keys: Vec<_> = self.panels.iter().map(PanelKey::of).collect();
                self.inputs.retain(|(key, _), _| keys.contains(key));
                self.input_subscriptions
                    .retain(|(key, _), _| keys.contains(key));
                cx.notify();
            }
            Ok(_) => {}
            Err(error) => {
                let error = Some(error.to_string());
                if self.error != error {
                    self.error = error;
                    cx.notify();
                }
            }
        }
    }

    fn refresh_interval(&self) -> Duration {
        if !self.visible && self.header_open.is_none() {
            return IDLE_REFRESH;
        }
        self.panels
            .iter()
            .filter_map(|panel| panel.refresh_after_ms)
            .min()
            .map_or(IDLE_REFRESH, |millis| {
                Duration::from_millis(millis).max(MIN_REFRESH)
            })
    }

    fn schedule_refresh(&mut self, cx: &mut Context<Self>) {
        let interval = self.refresh_interval();
        self.poll = Some(cx.spawn(async move |this, cx| {
            #[cfg(not(target_family = "wasm"))]
            cx.background_executor().timer(interval).await;
            #[cfg(target_family = "wasm")]
            {
                let _ = &cx;
                crate::ui::timer::Timer::after(interval).await;
            }
            let _ = this.update(cx, |feature, cx| feature.refresh(cx));
        }));
    }
}

/// 接続の Future を実行し、結果を Feature へ戻す。Desktop は待ちが worker を
/// 塞がないよう background で、ブラウザーは event loop で実行する。
pub(super) fn run<T: Send + 'static>(
    future: PanelsFuture<T>,
    cx: &mut Context<V2PanelsFeature>,
    done: impl FnOnce(&mut V2PanelsFeature, Result<T, PanelsError>, &mut Context<V2PanelsFeature>)
    + 'static,
) {
    #[cfg(not(target_family = "wasm"))]
    let future = cx.background_executor().spawn(future);
    cx.spawn(async move |this, cx| {
        let result = future.await;
        let _ = this.update(cx, |feature, cx| done(feature, result, cx));
    })
    .detach();
}
