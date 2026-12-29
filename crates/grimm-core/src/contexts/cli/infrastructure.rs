use std::env;
use std::fs;
use std::io::{self, ErrorKind};
#[cfg(unix)]
use std::os::unix::fs::symlink;
#[cfg(windows)]
use std::os::windows::fs::symlink_file as symlink;
use std::path::{Path, PathBuf};

use super::application::CommandFolder;
use super::domain::{Installation, State};
use crate::program::command;
use crate::{Error, Result, config};

pub struct SystemFolder {
    /// The CLI that came with the app.
    pub bundled: PathBuf,
    pub target: PathBuf,
    /// Points to the CLI of the app, instead of copying it.
    pub link: bool,
}

impl SystemFolder {
    fn folder(&self) -> &Path {
        self.target.parent().unwrap_or(Path::new("."))
    }

    fn is_ours(&self) -> Result<bool> {
        if self.link {
            return Ok(fs::read_link(&self.target).is_ok_and(|to| to == self.bundled));
        }
        let bundled = fs::read(&self.bundled)?;
        Ok(fs::read(&self.target).is_ok_and(|found| found == bundled))
    }

    fn write(&self, replace: bool) -> io::Result<()> {
        fs::create_dir_all(self.folder())?;
        // It only gets its name once it is whole.
        let temp = if self.link {
            tempfile::Builder::new()
                .make_in(self.folder(), |path| symlink(&self.bundled, path))?
                .into_temp_path()
        } else {
            let temp = tempfile::NamedTempFile::new_in(self.folder())?.into_temp_path();
            fs::copy(&self.bundled, &temp)?;
            temp
        };
        let placed = if replace { temp.persist(&self.target) } else { temp.persist_noclobber(&self.target) };
        placed.map_err(|e| e.error)
    }

    /// macOS asks for the password, and giving up on it changes nothing.
    fn as_administrator(&self, shell: &str) -> Result<()> {
        let script = administrator_script(shell);
        let out = command("/usr/bin/osascript")
            .args(["-e", &script])
            .args([&self.bundled, &self.target])
            .arg(self.folder())
            .output()?;
        let message = String::from_utf8_lossy(&out.stderr).trim().to_owned();
        if out.status.success() || message.ends_with("(-128)") {
            return Ok(());
        }
        Err(io::Error::other(message).into())
    }
}

/// Receives the CLI of the app, the command and its folder, so that no path is read as code.
fn administrator_script(shell: &str) -> String {
    let shell = shell.replace('"', "\\\"");
    format!(
        "on run {{bundled, target, folder}}\n\
         do shell script \"bundled=\" & quoted form of bundled & \" target=\" & quoted form of target \
         & \" folder=\" & quoted form of folder & \"; {shell}\" \
         with prompt \"O Grimm vai mudar o comando grimm do terminal.\" with administrator privileges\n\
         end run"
    )
}

/// `ln` alone does not replace anything, and `rm` without `-r` does not erase a folder.
fn link_shell(replace: bool) -> String {
    let clear = if replace { r#"rm -f "$target" && "# } else { "" };
    format!(r#"mkdir -p "$folder" && {clear}ln -s "$bundled" "$target""#)
}

/// `/usr/local/bin` usually belongs to the administrator.
fn needs_administrator(result: &io::Result<()>) -> bool {
    cfg!(target_os = "macos") && result.as_ref().is_err_and(|e| e.kind() == ErrorKind::PermissionDenied)
}

impl CommandFolder for SystemFolder {
    fn find(&self) -> Result<Installation> {
        let state = if !self.bundled.is_file() {
            State::Unavailable
        } else if self.target == self.bundled {
            State::Packaged
        } else {
            match fs::symlink_metadata(&self.target) {
                Err(e) if e.kind() == ErrorKind::NotFound => State::Missing,
                Err(e) => return Err(e.into()),
                Ok(_) if self.is_ours()? => State::Installed { on_path: on_path(self.folder()) },
                Ok(_) => State::Taken,
            }
        };
        Ok(Installation { path: self.target.clone(), state })
    }

    fn place(&self, replace: bool) -> Result<()> {
        // Where macOS runs an app that was not moved after the download. It is gone when the app closes.
        if self.bundled.components().any(|part| part.as_os_str() == "AppTranslocation") {
            return Err(Error::TemporaryApp);
        }
        let written = self.write(replace);
        if needs_administrator(&written) {
            return self.as_administrator(&link_shell(replace));
        }
        Ok(written?)
    }

    fn remove(&self) -> Result<()> {
        let removed = fs::remove_file(&self.target);
        if needs_administrator(&removed) {
            return self.as_administrator(r#"rm -f "$target""#);
        }
        Ok(removed?)
    }
}

fn on_path(folder: &Path) -> bool {
    // An app opened by the Finder does not get the PATH of the shell, which always has this one.
    (cfg!(target_os = "macos") && folder == Path::new("/usr/local/bin"))
        || env::var_os("PATH").is_some_and(|path| env::split_paths(&path).any(|entry| entry == folder))
}

/// The command of whoever uses this computer.
pub fn user_folder() -> Result<SystemFolder> {
    let name = format!("grimm{}", env::consts::EXE_SUFFIX);
    let bundled = env::current_exe()?.with_file_name(&name);
    let folder = if let Some(dir) = config::override_dir() {
        Some(dir.join("bin"))
    } else if cfg!(target_os = "macos") {
        Some("/usr/local/bin".into())
    } else if cfg!(windows) {
        // Windows keeps this folder in the PATH of every account.
        dirs::data_local_dir().map(|dir| dir.join("Microsoft").join("WindowsApps"))
    } else if bundled.starts_with("/usr") {
        bundled.parent().map(Path::to_owned)
    } else {
        dirs::executable_dir()
    };
    let folder = folder
        .ok_or_else(|| io::Error::new(ErrorKind::NotFound, "pasta para o comando grimm não encontrada"))?;
    Ok(SystemFolder { bundled, target: folder.join(name), link: cfg!(target_os = "macos") })
}

#[cfg(all(test, target_os = "macos"))]
mod tests {
    use super::*;

    /// The same script, without the password.
    #[test]
    fn spec_0020_ca_02_the_administrator_only_replaces_with_consent() {
        let dir = tempfile::TempDir::new().unwrap();
        let bundled = dir.path().join("Meu 'app\" $HOME");
        let folder = dir.path().join("nova pasta/bin");
        let target = folder.join("grimm");
        fs::write(&bundled, "").unwrap();
        let run = |replace| {
            let script = administrator_script(&link_shell(replace));
            let script = script.replace(" with administrator privileges", "");
            let args = [&bundled, &target, &folder];
            command("/usr/bin/osascript").args(["-e", &script]).args(args).status().unwrap().success()
        };
        assert!(run(false));
        assert_eq!(fs::read_link(&target).unwrap(), bundled);

        fs::remove_file(&target).unwrap();
        fs::write(&target, "de outro").unwrap();
        assert!(!run(false));
        assert_eq!(fs::read_to_string(&target).unwrap(), "de outro");
        assert!(run(true));
        assert_eq!(fs::read_link(&target).unwrap(), bundled);
    }
}
