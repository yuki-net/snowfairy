//! Client worker が UI へ渡す snapshot と、GPUI の Context への橋渡し。

use gpui::Context;
use sf_protocol::document::DocumentCache;
use sf_protocol::ids::{ConversationId, DocumentId, WorkspaceId};
use sf_protocol::workspace::FileEntry;
use std::path::PathBuf;

use sf_app_core::client_state::{ConversationRecord, ConversationViewState, DocumentTab};

#[derive(Clone)]
pub struct ClientSnapshot {
    pub sequence: u64,
    pub synchronization_error: Option<String>,
    pub document_owners: std::collections::HashMap<DocumentId, u64>,
    pub tabs: Vec<DocumentTab>,
    pub documents: Vec<DocumentCache>,
    pub active: Option<DocumentId>,
    pub workspace: Option<WorkspaceId>,
    pub root: Option<PathBuf>,
    pub workspace_name: String,
    pub files: Vec<FileEntry>,
    pub conversations: Vec<ConversationRecord>,
    pub projects: Vec<sf_app_core::client_state::Project>,
    pub project_error: Option<String>,
    pub conversation: ConversationId,
    pub view: ConversationViewState,
    pub edit_epoch: EditEpoch,
    pub workspace_view: sf_app_core::client_state::WorkspaceViewState,
}

pub use crate::view::runtime::client_worker::{ClientWorker, EditChain, EditEpoch, ResponseGate};

impl<State: Send + 'static> ClientWorker<State> {
    pub fn submit<Entity: 'static, Output: Send + 'static>(
        &self,
        cx: &mut Context<Entity>,
        operation: impl FnOnce(&mut State) -> Result<Output, String> + Send + 'static,
        complete: impl FnOnce(&mut Entity, Result<Output, String>, &mut Context<Entity>) + 'static,
    ) -> Result<(), String> {
        let receiver = self.try_request(operation)?;
        // worker thread の結果をブロックせずに待つ。16ms 間隔のポーリングは行わない。
        let reply = cx
            .background_executor()
            .spawn(async move { receiver.recv() });
        cx.spawn(async move |this, cx| {
            let result = match reply.await {
                Ok(result) => result,
                Err(_) => Err("Client workerが終了しました".to_owned()),
            };
            let _ = this.update(cx, |entity, cx| complete(entity, result, cx));
        })
        .detach();
        Ok(())
    }
}
