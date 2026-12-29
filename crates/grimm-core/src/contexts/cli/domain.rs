use std::path::PathBuf;

/// The `grimm` command the terminal finds (SPEC-0020).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Installation {
    /// Where the command is, or would be.
    pub path: PathBuf,
    pub state: State,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    /// This copy of the app came without the command.
    Unavailable,
    /// The package of the system installed it, and is who removes it.
    Packaged,
    Missing,
    Installed {
        /// The terminal looks for commands in its folder.
        on_path: bool,
    },
    /// Another version or another program has the name.
    Taken,
}
