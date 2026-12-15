//! 拡張の実行。導入済み拡張を worker・実行ターゲット・PTY へつなぎ、Host の操作へ振り分ける。
//!
//! 目録・package・署名は `sf-host-extensions` が持つ。ここはそれを使って拡張を動かす側で、
//! `sf-host` だけが使う。

mod adapter;
mod model;

#[cfg(windows)]
pub use adapter::extension_pty;
pub use adapter::{
    extension_events, extension_panels, extension_targets, extension_v2, extensions,
};
pub use model::{dispatch_policy, extension_paths};
