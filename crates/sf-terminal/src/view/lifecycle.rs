//! Terminal のタブ個体を所有する機能側の実装。
//!
//! Shell はターミナル固有の分岐を持たない。`UiContribution::references_external_resource`
//! を宣言した View は、この [`ViewLifecycle`] をレジストリへ登録して
//! 「個体の生成・Session の開始と終了・表示状態の反映」を自分で行う。
//! タブの追加や Resource の差し替えは [`ViewRequest`] として Shell へ返す。

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

use gpui::{AnyView, App, Subscription};
use sf_protocol::extension_ui::ViewInstanceId;

use super::{TerminalFeature, TerminalFeatureEvent, TerminalProfileCatalog};
use sf_workspace::extension_ui::{ViewLifecycle, ViewNotifier, ViewRequest};

/// ターミナルタブを作るときのコンテキスト。Task 切替で更新する。
#[derive(Clone, Debug)]
pub struct TerminalContext {
    pub root: Option<std::path::PathBuf>,
    pub conversation: sf_protocol::editor_core::ConversationId,
}

/// ターミナルタブの実体を作るための情報。
///
/// タブごとに独立した Session を持つが、作業ディレクトリと Task は
/// ウィンドウで共有する。個体の生成と `set_context` が同じ値を参照するため、
/// Task 切替後に開いたタブも現在のコンテキストで起動する。
#[derive(Clone)]
pub struct TerminalTabSource {
    pub backend: std::sync::Arc<dyn sf_protocol::terminal::TerminalBackend>,
    pub context: Rc<RefCell<TerminalContext>>,
    /// Host から取得した profile 一覧を設定の供給元へ公開するため。
    pub settings: Rc<RefCell<TerminalProfileCatalog>>,
    pub extension_settings: Option<sf_workspace::client_state::ExtensionContributionSession>,
}

/// Terminal Feature がタブ個体と Session を所有する実装。
pub struct TerminalLifecycle {
    source: TerminalTabSource,
    /// この機能が作ったタブ実体。個体 ID ごとに1つだけ持つ。
    instances: BTreeMap<ViewInstanceId, gpui::Entity<TerminalFeature>>,
    subscriptions: BTreeMap<ViewInstanceId, Subscription>,
    /// 個体のイベントから受け取った Shell への要求。
    requests: Rc<RefCell<Vec<ViewRequest>>>,
    /// 要求が溜まったことを Shell へ知らせる入口。`start` で受け取る。
    notify: Option<ViewNotifier>,
    /// 変更通知を購読済みか。backend は receiver を1度しか返さない。
    changes_started: bool,
}

impl TerminalLifecycle {
    fn new(source: TerminalTabSource) -> Self {
        Self {
            source,
            instances: BTreeMap::new(),
            subscriptions: BTreeMap::new(),
            requests: Rc::new(RefCell::new(Vec::new())),
            notify: None,
            changes_started: false,
        }
    }

    /// この機能が今持っている全タブ実体。永続化と代表個体の取得に使う。
    pub fn entities(&self) -> Vec<gpui::Entity<TerminalFeature>> {
        self.instances.values().cloned().collect()
    }

    /// 共有コンテキストを差し替える。以降に開くタブにも同じ値を使う。
    pub fn set_context(&self, context: TerminalContext) {
        *self.source.context.borrow_mut() = context;
    }

    /// タブ実体のイベントを購読する。生成直後に1回だけ呼ぶ。
    fn subscribe(
        &mut self,
        instance: &ViewInstanceId,
        entity: &gpui::Entity<TerminalFeature>,
        cx: &mut App,
    ) {
        if self.subscriptions.contains_key(instance) {
            return;
        }
        let subscribed = instance.clone();
        let requests = self.requests.clone();
        let notify = self.notify.clone();
        let subscription = cx.subscribe(entity, move |_, event: &TerminalFeatureEvent, cx| {
            let mut requests = requests.borrow_mut();
            match event {
                TerminalFeatureEvent::Started(resource) => {
                    requests.push(ViewRequest::BindResource {
                        instance: subscribed.clone(),
                        resource: Some(resource.as_str().to_owned()),
                    });
                }
                TerminalFeatureEvent::NewTabRequested => {
                    requests.push(ViewRequest::OpenTab);
                }
            }
            drop(requests);
            // 要求を Shell が受け取れるよう、その場で再同期を促す。
            if let Some(notify) = &notify {
                notify(cx);
            }
        });
        self.subscriptions.insert(instance.clone(), subscription);
    }

    /// backend の変更通知を表示中の全タブへ配る。
    ///
    /// `changes()` は1度しか receiver を返さないため、ここで1本に集約する。
    fn start_changes(&mut self, notify: ViewNotifier, cx: &mut App) {
        if self.changes_started {
            return;
        }
        let Some(mut changes) = self.source.backend.changes() else {
            return;
        };
        self.changes_started = true;
        cx.spawn(async move |cx| {
            use futures_util::StreamExt;
            while changes.next().await.is_some() {
                let alive = cx.update(|cx| notify(cx));
                #[cfg(not(target_family = "wasm"))]
                if alive.is_err() {
                    break;
                }
                let _ = alive;
            }
        })
        .detach();
    }
}

include!("part2.rs");
