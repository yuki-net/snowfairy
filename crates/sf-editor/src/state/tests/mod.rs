use std::path::{Path, PathBuf};
use std::sync::Arc;

use sf_app_core::client_state::*;
use sf_protocol::document::{
    DocumentConnection, DocumentError, DocumentErrorKind, DocumentRepository,
};
use sf_protocol::ids::{DocumentId, WorkspaceId};
use sf_protocol::workspace::{FileEntry, WorkspaceError};

use crate::state::{ConversationSession, EditorSession};

mod document_support;
mod support;

pub(crate) use document_support::*;
pub(crate) use support::*;

mod document_tests;
mod editor;
mod worktree;
