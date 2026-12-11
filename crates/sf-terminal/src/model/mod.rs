//! Terminal 機能の純粋なデータ型。

pub use sf_protocol::terminal::RestoredTerminal;

/// 設定 UI が表示する Terminal profile の一覧。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TerminalProfileCatalog {
    pub profiles: Vec<(String, String)>,
    pub default: Option<String>,
}
