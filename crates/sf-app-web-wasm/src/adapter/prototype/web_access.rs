use std::{
    path::Path,
    sync::{Mutex, MutexGuard},
};

use sf_app_core::state::{HostDevice, WebAccessControl};
use zeroize::Zeroizing;

const INVITE_URL: &str = "snowfairy://192.168.1.24:7878?invite=8f3c2a1d";

/// デモ用の接続端末と招待リンクを固定値で返します。
#[derive(Default)]
pub(crate) struct MockWebAccess {
    revoked: Mutex<Vec<String>>,
}

impl MockWebAccess {
    fn revoked(&self) -> MutexGuard<'_, Vec<String>> {
        self.revoked
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

impl WebAccessControl for MockWebAccess {
    fn addresses(&self, _: &Path) -> Result<Vec<String>, String> {
        Ok(vec!["192.168.1.24".into(), "100.64.0.3".into()])
    }

    fn invite(&self, _: &Path, _: &str) -> Result<Zeroizing<String>, String> {
        Ok(Zeroizing::new(INVITE_URL.into()))
    }

    fn current_invite(&self, _: &Path) -> Result<Option<String>, String> {
        Ok(Some(INVITE_URL.into()))
    }

    fn devices(&self, _: &Path) -> Result<Vec<HostDevice>, String> {
        let revoked = self.revoked();
        let device = |id: &str, name: &str, kind: &str, status: &str| HostDevice {
            id: id.into(),
            client_id: id.into(),
            name: name.into(),
            kind: kind.into(),
            status: status.into(),
            last_seen_at: 0,
            is_current: false,
        };
        Ok([
            device(
                "web",
                "Snowfairy Web",
                "web",
                "Chrome · Last seen: 2 weeks ago",
            ),
            device(
                "desktop",
                "Snowfairy",
                "desktop",
                "Windows 11 · Last seen: 4 weeks ago",
            ),
            device(
                "mobile",
                "Snowfairy",
                "mobile",
                "iOS 27.2.1 · Last seen: 4 weeks ago",
            ),
        ]
        .into_iter()
        .filter(|device| !revoked.contains(&device.id))
        .collect())
    }

    fn revoke(&self, _: &Path, device_id: &str) -> Result<(), String> {
        self.revoked().push(device_id.to_owned());
        Ok(())
    }
}
