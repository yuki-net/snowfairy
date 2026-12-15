//! DocumentConnection の Web 実装。複製を更新して Command を送る。

use std::{
    ops::Range,
    path::{Path, PathBuf},
    sync::Arc,
};

use sf_protocol::document::{
    Document, DocumentCache, DocumentConnection, DocumentError, Encoding, ExternalChange, Revision,
};
use sf_protocol::ids::{DocumentId, WorkspaceId};
use sf_protocol::wire::Revision as ApiRevision;

use super::backend::{WebBackend, ensure_mutation_allowed};
use crate::client_state::web_replica::{DocumentState, cache_of, local_id};
use crate::client_state::web_switch::Command;

include!("document_connection.rs");
