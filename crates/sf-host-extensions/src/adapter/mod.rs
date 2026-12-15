//! 目録・導入記録・package・署名の永続化と検証。

pub(crate) mod catalog;
pub mod extension_events;
pub mod extension_panels;
#[cfg(windows)]
pub mod extension_pty;
pub mod extension_targets;
pub mod extension_v2;
pub mod extensions;
pub(crate) mod journal;
pub(crate) mod package;
pub(crate) mod permissions;
pub(crate) mod signature;
