//! アプリ側の更新処理。install layout を検出できた実行だけ有効にする。

/// 更新処理の共有 handle。UI は Controller だけを呼び、状態は Watch を購読する。
#[derive(Clone)]
pub struct UpdaterHandle {
    pub(crate) controller: std::sync::Arc<dyn client_state::UpdateController>,
    pub(crate) watch: client_state::UpdateWatch,
    pub(crate) interval: std::time::Duration,
    /// 設定の変更の通知。方針が変わったときだけ再確認する。
    pub(crate) settings_changed: Option<std::sync::Arc<dyn Fn() + Send + Sync>>,
}

impl UpdaterHandle {
    pub fn new(
        controller: std::sync::Arc<dyn client_state::UpdateController>,
        watch: client_state::UpdateWatch,
        interval: std::time::Duration,
    ) -> Self {
        Self {
            controller,
            watch,
            interval,
            settings_changed: None,
        }
    }

    pub fn with_settings_changed(mut self, changed: impl Fn() + Send + Sync + 'static) -> Self {
        self.settings_changed = Some(std::sync::Arc::new(changed));
        self
    }

    pub fn notify_settings_changed(&self) {
        if let Some(changed) = &self.settings_changed {
            changed();
        }
    }
}
