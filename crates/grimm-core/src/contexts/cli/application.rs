use super::domain::{Installation, State};
use crate::{Error, Result};

pub trait CommandFolder {
    fn find(&self) -> Result<Installation>;
    /// Without `replace`, fails if the name is taken.
    fn place(&self, replace: bool) -> Result<()>;
    fn remove(&self) -> Result<()>;
}

/// `replace` is the consent to lose what has the name today.
pub fn install(folder: &impl CommandFolder, replace: bool) -> Result<Installation> {
    let found = folder.find()?;
    match found.state {
        State::Unavailable => return Err(Error::CommandMissing),
        State::Taken if !replace => return Err(Error::CommandTaken(found.path)),
        State::Missing | State::Taken => folder.place(replace)?,
        State::Packaged | State::Installed { .. } => {}
    }
    folder.find()
}

/// Only removes what this app installed.
pub fn uninstall(folder: &impl CommandFolder) -> Result<Installation> {
    if let State::Installed { .. } = folder.find()?.state {
        folder.remove()?;
    }
    folder.find()
}
