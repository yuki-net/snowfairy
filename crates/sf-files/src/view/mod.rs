//! ファイルツリーとリソース管理の表示。

pub mod files;
pub mod resource_manager;

pub use files::descriptor as files_descriptor;
pub use resource_manager::descriptor as resource_descriptor;
