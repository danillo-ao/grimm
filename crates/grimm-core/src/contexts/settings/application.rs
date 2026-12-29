use super::domain::Settings;
use crate::Result;

pub trait SettingsStore {
    fn load(&self) -> Result<Settings>;
    /// Refuses to replace settings that cannot be read.
    fn save(&self, settings: &Settings) -> Result<()>;
}
