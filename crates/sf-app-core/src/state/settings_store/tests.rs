use super::*;
use sf_protocol::settings::{HostId, ProjectId};
use sf_protocol::settings::{TERMINAL_FONT_SIZE, UI_THEME};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

struct MemoryRepository {
    document: Mutex<SettingsDocument>,
    fail: AtomicBool,
    saves: AtomicUsize,
    on_save: Option<Box<dyn Fn() + Send + Sync>>,
}

impl MemoryRepository {
    fn new(scope: SettingsScope) -> Self {
        Self {
            document: Mutex::new(SettingsDocument::empty(scope)),
            fail: AtomicBool::new(false),
            saves: AtomicUsize::new(0),
            on_save: None,
        }
    }

    fn failing(scope: SettingsScope) -> Self {
        let repository = Self::new(scope);
        repository.fail.store(true, Ordering::SeqCst);
        repository
    }
}

impl SettingsRepository for MemoryRepository {
    fn load(&self) -> Result<SettingsDocument, SettingsError> {
        Ok(self.document.lock().unwrap().clone())
    }

    fn save(&self, document: &SettingsDocument) -> Result<(), SettingsError> {
        if self.fail.load(Ordering::SeqCst) {
            return Err(SettingsError::new("settings storage unavailable"));
        }
        if let Some(callback) = &self.on_save {
            callback();
        }
        self.saves.fetch_add(1, Ordering::SeqCst);
        *self.document.lock().unwrap() = document.clone();
        Ok(())
    }
}

fn model(context: SettingsContext) -> (SettingsModel, Arc<MemoryRepository>) {
    let model = SettingsModel::new(context);
    let repository = Arc::new(MemoryRepository::new(SettingsScope::User));
    model
        .attach(SettingsScope::User, repository.clone())
        .unwrap();
    (model, repository)
}

include!("extension_settings_tests.rs");
