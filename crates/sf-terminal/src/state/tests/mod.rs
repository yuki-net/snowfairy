use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use sf_protocol::terminal::{
    TerminalBackend, TerminalError, TerminalEvent, TerminalId, TerminalInput, TerminalScreen,
    TerminalSize, TerminalSnapshot, TerminalStatus,
};

mod support;

use crate::state::{RestoredTerminal, TerminalSession};
use support::*;

mod terminal;
