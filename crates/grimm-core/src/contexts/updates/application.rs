use std::path::PathBuf;

use super::domain::Version;
use crate::Result;

pub trait Releases {
    fn latest(&self) -> Result<Version>;
    /// Where the installer of this system was left.
    fn download(&self, version: Version) -> Result<PathBuf>;
}

/// The version that is running.
pub fn current() -> Version {
    Version::parse(env!("CARGO_PKG_VERSION")).expect("the package has a plain version")
}

pub fn newer(releases: &impl Releases) -> Result<Option<Version>> {
    Ok(Some(releases.latest()?).filter(|latest| *latest > current()))
}
