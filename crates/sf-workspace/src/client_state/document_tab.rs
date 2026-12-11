//! Shell のタブが表示する開いている文書。

use std::path::PathBuf;

use sf_protocol::document::{Encoding, ExternalChange};
use sf_protocol::editor_core::DocumentId;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DocumentTab {
    pub id: DocumentId,
    pub display_name: String,
    pub path: Option<PathBuf>,
    pub dirty: bool,
    pub external_change: ExternalChange,
    pub encoding: Encoding,
    pub active: bool,
}
