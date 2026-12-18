//! Workspace の切り替えと、失敗時の復帰。

use std::{cell::RefCell, rc::Rc};

use futures_channel::oneshot;
use sf_client::browser::BrowserConnection;
use sf_protocol::ids::WorkspaceId;
use sf_protocol::wire::{
    RequestBody, ResponseBody, WorkbenchGetRequest, WorkspaceCloseRequest, WorkspaceConnectRequest,
    WorkspaceId as ApiWorkspaceId, WorkspaceViewUnsubscribeRequest,
};
use sf_protocol::workspace::WorkspaceIdentity;

use super::cache::{cache_workspace, resync_workspace};
use super::session::{
    BACKEND, CACHE, DRAINING, PREVIOUS, PreviousWorkspace, SESSION_VIEW, SWITCHING, api_workspace,
    resync_session_view,
};
use super::transport::{fetch_tree, preload, request};
use crate::state::web_cache::CachedWorkspace;
use crate::state::web_replica::{Replica, versioned_workbench};

mod workspace_switching;
pub use workspace_switching::*;
