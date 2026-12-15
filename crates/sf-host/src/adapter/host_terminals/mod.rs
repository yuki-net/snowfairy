//! Host が所有する Terminal の Client 向け接続。
//!
//! in-process Host は同じ process の `TerminalService` を直接呼び、リモート接続は
//! `RequestBody::Terminal` を送る。要求は Workspace と Workspace 相対 path だけを
//! 運び、応答の snapshot は Client 側の path へ戻してから UI へ渡す。
//!
//! 画面の出力は要求への応答ではなく `terminal.output` event として届く。この接続は
//! Workspace を購読し、届いた変化を Terminal ごとに溜めて `drain` で UI に渡す。
//! 購読が切れたら繋ぎ直し、`attach` の snapshot から表示を復帰させる。

use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::Duration,
};

use sf_protocol::wire::{
    RequestBody, ResponseBody, TerminalEvent, TerminalId, TerminalInput, TerminalProfileId,
    TerminalProfiles, TerminalRequest, TerminalResponse, TerminalSnapshot, WorkspaceId,
    WorkspaceRelativePath,
};
use sf_terminal::adapter::TerminalService;

use crate::{BackendClient, BackendHost, adapter::features::Connections};

use push::{Pushed, rebase_snapshot, unexpected};

/// in-process Host の Terminal を操作する呼び出し元。Desktop は 1 process で共有する。
const EMBEDDED: &str = "embedded";
/// 購読を繋ぎ直すまでの間隔。
const RESUBSCRIBE_DELAY: Duration = Duration::from_millis(500);

struct Located {
    workspace: WorkspaceId,
    /// Client から見た Workspace root。応答の snapshot をこの下へ戻す。
    root: PathBuf,
    relative: Option<WorkspaceRelativePath>,
}

pub(super) struct HostTerminals {
    host: BackendClient,
    connections: Connections,
    embedded: Option<Arc<TerminalService>>,
    pushed: Arc<Pushed>,
    /// 購読を始めた Workspace。同じ Workspace を二重に購読しない。
    subscribed: Mutex<BTreeSet<String>>,
    changes: Mutex<Option<futures_channel::mpsc::UnboundedReceiver<()>>>,
    /// 購読スレッドの寿命。この値が落ちたらスレッドは終了する。
    _lifetime: Arc<()>,
}

impl HostTerminals {
    pub fn new(host: BackendClient) -> Self {
        let embedded = host.embedded_host().map(BackendHost::terminals_service);
        let (notify, receiver) = futures_channel::mpsc::unbounded();
        Self {
            connections: Connections::new(host.clone()),
            host,
            embedded,
            pushed: Arc::new(Pushed {
                sessions: Mutex::new(BTreeMap::new()),
                outputs: Mutex::new(BTreeMap::new()),
                notify,
            }),
            subscribed: Mutex::new(BTreeSet::new()),
            changes: Mutex::new(Some(receiver)),
            _lifetime: Arc::new(()),
        }
    }

    /// `cwd` から Workspace と Workspace 相対 path を解決する。
    fn locate(&self, cwd: &Path) -> Result<Located, sf_protocol::terminal::TerminalError> {
        let cwd = self
            .host
            .normalize_path(cwd)
            .map_err(|error| sf_protocol::terminal::TerminalError::new(error.to_string()))?;
        let roots = self
            .host
            .roots()
            .map_err(|error| sf_protocol::terminal::TerminalError::new(error.to_string()))?;
        let found = roots
            .into_iter()
            .filter(|(root, _)| cwd.starts_with(root))
            .max_by_key(|(root, _)| root.components().count());
        let (root, workspace) = match found {
            Some((root, workspace)) => (root, workspace),
            None => self
                .host
                .workspace_for_directory(&cwd)
                .map_err(|error| sf_protocol::terminal::TerminalError::new(error.to_string()))?,
        };
        let relative = cwd
            .strip_prefix(&root)
            .ok()
            .and_then(|path| WorkspaceRelativePath::from_path(path).ok());
        Ok(Located {
            workspace,
            root,
            relative,
        })
    }

    fn remember(
        &self,
        id: &TerminalId,
        located: &Located,
    ) -> Result<(), sf_protocol::terminal::TerminalError> {
        let mut sessions =
            self.pushed.sessions.lock().map_err(|_| {
                sf_protocol::terminal::TerminalError::new("Terminal state lock failed")
            })?;
        sessions.insert(
            id.as_str().to_owned(),
            Located {
                workspace: located.workspace.clone(),
                root: located.root.clone(),
                relative: None,
            },
        );
        Ok(())
    }

    fn session(&self, id: &TerminalId) -> Result<Located, sf_protocol::terminal::TerminalError> {
        self.pushed
            .sessions
            .lock()
            .map_err(|_| sf_protocol::terminal::TerminalError::new("Terminal state lock failed"))?
            .get(id.as_str())
            .map(|located| Located {
                workspace: located.workspace.clone(),
                root: located.root.clone(),
                relative: None,
            })
            .ok_or_else(|| sf_protocol::terminal::TerminalError::new("Terminal is not attached"))
    }

    fn request(
        &self,
        workspace: &WorkspaceId,
        request: TerminalRequest,
    ) -> Result<TerminalResponse, sf_protocol::terminal::TerminalError> {
        let client = self
            .connections
            .connect(workspace.clone())
            .map_err(sf_protocol::terminal::TerminalError::new)?;
        match client
            .request(RequestBody::Terminal(request))
            .map_err(|error| sf_protocol::terminal::TerminalError::new(error.to_string()))?
        {
            ResponseBody::Terminal(response) => Ok(response),
            ResponseBody::Error(error) => Err(sf_protocol::terminal::TerminalError::new(
                error
                    .detail
                    .unwrap_or_else(|| error.code.as_str().to_owned()),
            )),
            _ => Err(unexpected()),
        }
    }
}

impl HostTerminals {
    fn complete(
        &self,
        request: TerminalRequest,
    ) -> Result<(), sf_protocol::terminal::TerminalError> {
        let workspace = request.workspace_id().clone();
        match self.request(&workspace, request)? {
            TerminalResponse::Completed => Ok(()),
            _ => Err(unexpected()),
        }
    }
}

mod backend;
mod push;
mod remote;
#[cfg(test)]
mod tests;

pub(crate) use remote::dispatch;
