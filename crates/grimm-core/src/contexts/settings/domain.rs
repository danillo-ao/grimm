use serde::{Deserialize, Serialize};

/// What the person chose, for the CLI and the desktop app. Anything not saved is the default.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub updates: UpdatePolicy,
    pub start: StartSection,
    /// Reads the project again when the window gets the focus back.
    pub reload_on_focus: bool,
    pub commit_limit: u32,
    pub cli: CliSettings,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct CliSettings {
    pub commit_limit: u32,
    pub whitespace: Whitespace,
}

/// What the desktop app does on its own about new versions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum UpdatePolicy {
    Download,
    Notify,
    Manual,
}

/// Where a project without conflicts opens.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum StartSection {
    Changes,
    Summary,
    Commits,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Whitespace {
    Keep,
    Trim,
    Ignore,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            updates: UpdatePolicy::Notify,
            start: StartSection::Changes,
            reload_on_focus: true,
            commit_limit: 200,
            cli: CliSettings::default(),
        }
    }
}

impl Default for CliSettings {
    fn default() -> Self {
        Self { commit_limit: 50, whitespace: Whitespace::Keep }
    }
}
