use std::sync::{Arc, Mutex, atomic::Ordering};

use sf_protocol::settings::{SettingsError, SettingsRepository, SettingsScope};

use crate::client_state::SettingsSession;

mod settings;

pub(crate) struct FailingSettingsRepository(
    pub(crate) Mutex<sf_protocol::settings::SettingsDocument>,
);

impl SettingsRepository for FailingSettingsRepository {
    fn load(&self) -> Result<sf_protocol::settings::SettingsDocument, SettingsError> {
        Ok(self.0.lock().unwrap().clone())
    }

    fn save(&self, _: &sf_protocol::settings::SettingsDocument) -> Result<(), SettingsError> {
        Err(SettingsError::new("settings storage unavailable"))
    }
}
