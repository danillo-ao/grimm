use std::fs;
use std::path::PathBuf;

use super::application::SettingsStore;
use super::domain::Settings;
use crate::{Error, Result, config};

pub struct JsonSettingsStore {
    pub dir: PathBuf,
}

impl JsonSettingsStore {
    fn file(&self) -> PathBuf {
        self.dir.join("settings.json")
    }
}

impl SettingsStore for JsonSettingsStore {
    fn load(&self) -> Result<Settings> {
        let file = self.file();
        config::read(&file, |reason| Error::CorruptSettings { path: file.clone(), reason })
    }

    fn save(&self, settings: &Settings) -> Result<()> {
        self.load()?;
        fs::create_dir_all(&self.dir)?;
        config::write(&self.file(), settings)
    }
}

/// The settings shared by the CLI and the desktop app.
pub fn user_settings() -> Result<JsonSettingsStore> {
    Ok(JsonSettingsStore { dir: config::dir()? })
}
