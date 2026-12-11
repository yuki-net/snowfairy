use std::path::{Path, PathBuf};
use std::sync::Arc;

use sf_protocol::document::{
    DocumentConnection, DocumentError, DocumentErrorKind, DocumentRepository,
};
use sf_protocol::editor_core::{DocumentId, WorkspaceId};
use sf_protocol::workspace::{FileEntry, WorkspaceError};
use sf_workspace::client_state::*;

use crate::state::{ConversationSession, EditorSession};

mod document_support;
mod support;

pub(crate) use document_support::*;
pub(crate) use support::*;

mod document_tests;
mod editor;
mod worktree;
