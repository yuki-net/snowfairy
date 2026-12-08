//! v2 拡張が提供する実行ターゲット（`sf.target.*`）の Host 側レジストリと振り分け。
//!
//! Host は実行ターゲットを 2 種類持つ。Host 自身のローカル実行（[`LOCAL_TARGET_ID`]）と、
//! v2 拡張が `sf.target.*` で提供するターゲットである。Client から見た操作の意味は
//! どちらでも同じで、選択中のターゲットに応じて Host が振り分ける（[`TargetRoute`]）。
//!
//! 拡張同士は直接依存しない。`sf-ext-agents` のような別の拡張が `sf.target.*` を
//! 呼んだ場合、Host が提供元の拡張へ中継する（[`TargetHostRoutes`]）。
//!
//! 接続の寿命は [`TargetRouter`] が握る。v2 拡張の接続が閉じたら
//! [`TargetRouter::purge_closed`] がそのターゲットを台帳から落とす。落とし忘れると、
//! 既に存在しない環境が選択肢に残り、実行時にだけ失敗する。

mod connection;
pub(crate) mod exec;
pub(crate) mod ops;
mod registry;
mod router;
mod routes;
mod terminal;
pub(crate) mod wire;

#[cfg(test)]
pub(crate) mod mock;
#[cfg(test)]
mod tests;

pub use connection::JsonRpcTargetTransport;
pub use exec::ExecSessions;
pub use registry::{TargetEntry, TargetRegistry, TargetSelection};
pub use router::{TargetRoute, TargetRouter, TargetTransport};
pub use routes::TargetHostRoutes;
pub use terminal::TargetTerminalHost;

/// Host 自身が実行するターゲットの ID。ローカル実行の既定値。
pub const LOCAL_TARGET_ID: &str = "local";

/// ローカル実行を表す [`TargetEntry`]。Client の一覧に必ず先頭で出す。
pub fn local_target_entry() -> TargetEntry {
    use protocol_extension_api::v2::target::{TargetDescriptor, TargetStatus};

    TargetEntry {
        extension: None,
        target: TargetDescriptor {
            target_id: LOCAL_TARGET_ID.to_owned(),
            label: "local".to_owned(),
            kind: "local".to_owned(),
            status: TargetStatus::Ready,
        },
    }
}
