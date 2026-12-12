use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, atomic::Ordering};

use client_terminal_state::{RestoredTerminal, TerminalSession};
use sf_protocol::document::{
    DocumentConnection, DocumentError, DocumentErrorKind, DocumentRepository,
};
use sf_protocol::editor_core::{DocumentId, WorkspaceId};
use sf_protocol::settings::{SettingsError, SettingsRepository, SettingsScope};
use sf_protocol::terminal::{
    TerminalBackend, TerminalError, TerminalEvent, TerminalId, TerminalInput, TerminalScreen,
    TerminalSize, TerminalSnapshot, TerminalStatus,
};
use sf_protocol::workspace::{FileEntry, WorkspaceError};

use crate::*;

mod document_support;
mod support;
mod terminal_support;

use document_support::*;
use support::*;
use terminal_support::*;

#[path = "document_tests.rs"]
mod document_tests;
mod editor;
mod settings;
mod terminal;
mod worktree;
