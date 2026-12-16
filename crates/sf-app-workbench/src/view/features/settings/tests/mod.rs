use super::*;
use crate::view::features::settings_coordinator::SettingsCoordinator;
use gpui::px;
use sf_app_core::client_state::{HostDevice, WebAccessControl};
use sf_protocol::extension_ui::ThemeId;
use sf_protocol::settings::{
    SettingValue, SettingsDocument, SettingsError, SettingsRepository, SettingsScope, SyntaxTheme,
};
use sf_ui_kit::theme;
use std::path::PathBuf;
use std::sync::Arc;

struct MemorySettings;

impl SettingsRepository for MemorySettings {
    fn load(&self) -> Result<SettingsDocument, SettingsError> {
        Ok(SettingsDocument::empty(SettingsScope::User))
    }
    fn save(&self, _: &SettingsDocument) -> Result<(), SettingsError> {
        Ok(())
    }
}

fn wait_for_settings(cx: &mut gpui::TestAppContext) {
    let coordinator = cx.update(|cx| SettingsCoordinator::shared(cx));
    let deadline = crate::view::time::Instant::now() + std::time::Duration::from_secs(3);
    while cx.update(|cx| !coordinator.read(cx).test_is_idle()) {
        assert!(
            crate::view::time::Instant::now() < deadline,
            "settings queue did not drain"
        );
        cx.executor()
            .advance_clock(std::time::Duration::from_millis(20));
        cx.run_until_parked();
        std::thread::yield_now();
    }
}
/// 招待は渡された接続先を含むリンクを返す。受け取った接続先を記録する。
#[derive(Default)]
struct TestWeb(std::sync::Mutex<Vec<String>>);
impl WebAccessControl for TestWeb {
    fn addresses(&self, _: &std::path::Path) -> Result<Vec<String>, String> {
        Ok(vec![
            "100.64.1.2:4787".to_owned(),
            "127.0.0.1:4787".to_owned(),
        ])
    }
    fn invite(
        &self,
        _: &std::path::Path,
        address: &str,
    ) -> Result<zeroize::Zeroizing<String>, String> {
        self.0.lock().unwrap().push(address.to_owned());
        Ok(zeroize::Zeroizing::new(format!(
            "snowfairy://connect?host={address}&token={}&sha256={}",
            "ab".repeat(32),
            "0".repeat(64)
        )))
    }
    fn devices(&self, _: &std::path::Path) -> Result<Vec<HostDevice>, String> {
        Ok(Vec::new())
    }
    fn revoke(&self, _: &std::path::Path, _: &str) -> Result<(), String> {
        Ok(())
    }
}
mod availability;
mod control_rows;
mod extensions_a;
mod extensions_b;
mod nav_tree;
mod responsive;
mod shared;
mod update_connection;
mod web;
