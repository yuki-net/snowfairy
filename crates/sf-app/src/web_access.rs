//! 接続中の Host の招待発行と端末管理。
//!
//! Web ページ自体は別プロセスの `snowfairy-web` が配信するため、ページの開始/停止は
//! ここには持たない。招待リンクは接続先を指定するだけで、URL の組み立ては Host が行う。

use std::path::Path;

use sf_workspace::client_state::{HostDevice, WebAccessControl};

/// Desktop から接続中の Host の招待発行と端末管理を行う操作の実装。
///
/// Local Host でも Remote Host でも同じ要求を送り、可否は Host が capability で決める。
pub(super) struct HostWebAccess(pub sf_host::BackendClient);

impl HostWebAccess {
    fn workspace(&self, root: &Path) -> Result<sf_protocol::wire::WorkspaceId, String> {
        self.0
            .register_workspace(root)
            .map_err(|error| error.to_string())
    }
}

impl WebAccessControl for HostWebAccess {
    fn addresses(&self, root: &Path) -> Result<Vec<String>, String> {
        self.0
            .web_addresses(self.workspace(root)?)
            .map_err(|error| error.to_string())
    }

    fn invite(&self, root: &Path, address: &str) -> Result<zeroize::Zeroizing<String>, String> {
        let workspace = self.workspace(root)?;
        self.0
            .issue_web_invitation(workspace, Some(address.trim().to_owned()))
            .map_err(|error| error.to_string())
    }

    fn devices(&self, root: &Path) -> Result<Vec<HostDevice>, String> {
        self.0
            .managed_devices(self.workspace(root)?)
            .map_err(|error| error.to_string())
    }

    fn revoke(&self, root: &Path, device_id: &str) -> Result<(), String> {
        match self
            .0
            .revoke_managed_device(self.workspace(root)?, device_id.to_owned())
        {
            Ok(true) => Ok(()),
            Ok(false) => Err("端末が見つかりません".into()),
            Err(error) => Err(error.to_string()),
        }
    }
}
