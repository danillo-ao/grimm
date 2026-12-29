use std::sync::atomic::AtomicBool;

use super::domain::{Account, Profile};
use crate::Result;

/// The person's connection to GitHub. No credential goes through here.
pub trait Accounts {
    fn current(&self) -> Result<Option<Account>>;
    /// The login of the connected account, without asking GitHub.
    fn login(&self) -> Result<Option<String>>;
    fn profile(&self, login: &str) -> Result<Profile>;
    /// Gives `show` the code to type on `DEVICE_PAGE` and waits for it, or for `cancelled`.
    fn connect(&self, show: &dyn Fn(&str), cancelled: &AtomicBool) -> Result<()>;
    fn disconnect(&self, login: &str) -> Result<()>;
}
