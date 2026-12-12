//! Terminal Session と拡張連携の状態。

pub mod terminal_extension;
mod terminal_session;

#[cfg(test)]
mod tests;

pub use terminal_session::{TerminalInputFailure, TerminalSession};

pub use sf_protocol::terminal::RestoredTerminal;
