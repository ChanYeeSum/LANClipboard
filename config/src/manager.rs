//! Configuration manager (simplified, synchronous)
//!
//! Handles loading/saving settings from/to JSON file.

use shared::{Error, Result};
use std::path::PathBuf;
use std::sync::{Arc, RwLock};

use crate::settings::AppSettings;

pub struct ConfigManager {
    settings: RwLock<AppSettings>,
    #[allow(dead_code)]
    config_path: PathBuf,
}

impl ConfigManager {
    pub fn new() -> Result<Arc<Self>> {
        // Placeholder path
        let config_path = PathBuf::from("/tmp/lanclipboard/settings.json");
        let settings = AppSettings::default();
        Ok(Arc::new(Self {
            settings: RwLock::new(settings),
            config_path,
        }))
    }

    pub fn get(&self) -> Result<AppSettings> {
        let settings = self.settings.read().map_err(|e| Error::Config(e.to_string()))?;
        Ok(settings.clone())
    }

    pub fn update<F>(&self, updater: F) -> Result<()>
    where
        F: FnOnce(&mut AppSettings),
    {
        {
            let mut settings = self.settings.write().map_err(|e| Error::Config(e.to_string()))?;
            updater(&mut settings);
        }
        // TODO: save to file
        Ok(())
    }
}
