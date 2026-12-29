//! Runs the programs of the system other than `git` (ADR 0005).

use std::ffi::OsStr;
use std::process::{Command, Stdio};

/// Keeps Windows from opening a console.
pub fn hide_window(command: &mut Command) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    #[cfg(not(windows))]
    let _ = command;
}

pub fn command(program: impl AsRef<OsStr>) -> Command {
    let mut command = Command::new(program);
    command.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    // An app opened by the Finder does not get the PATH of the shell.
    #[cfg(unix)]
    {
        let mut path = std::env::var_os("PATH").unwrap_or_else(|| "/usr/bin:/bin".into());
        path.push(":/opt/homebrew/bin:/usr/local/bin:/home/linuxbrew/.linuxbrew/bin");
        command.env("PATH", path);
    }
    hide_window(&mut command);
    command
}
