use std::env::consts::ARCH;
use std::ffi::OsStr;
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::process::Command;

use super::application::Releases;
use super::domain::{Package, Version};
use crate::program::{command, hide_window};
use crate::{Error, Result, config};

const RELEASES: &str = "https://github.com/danillo-ao/grimm/releases";

pub struct GitHubReleases {
    /// The page that lists the releases.
    pub url: String,
    /// Only for installers: the older ones are erased from it.
    pub dir: PathBuf,
}

fn package() -> Package {
    if cfg!(target_os = "macos") {
        Package::Dmg
    } else if cfg!(windows) {
        Package::Setup
    } else if std::env::var_os("APPIMAGE").is_some() {
        Package::AppImage
    } else {
        Package::Deb
    }
}

impl GitHubReleases {
    pub fn page(&self, version: Version) -> String {
        format!("{}/tag/v{version}", self.url)
    }

    /// `None` when the address does not exist.
    fn curl(&self, args: &[&OsStr]) -> Result<Option<String>> {
        // Installers are not signed: a redirect must not leave HTTPS.
        let protocols = if self.url.starts_with("https:") { "=https" } else { "=http,https" };
        let out = command("curl")
            .args(["-sS", "--fail", "--connect-timeout", "10", "--speed-limit", "1", "--speed-time", "30"])
            .args(["--proto", protocols, "--proto-redir", protocols])
            .args(args)
            .output()
            .map_err(|e| if e.kind() == ErrorKind::NotFound { Error::CurlMissing } else { e.into() })?;
        if out.status.success() {
            return Ok(Some(String::from_utf8_lossy(&out.stdout).into_owned()));
        }
        let message = String::from_utf8_lossy(&out.stderr).trim().to_owned();
        if message.ends_with("error: 404") { Ok(None) } else { Err(Error::Network(message)) }
    }

    /// Hands the installer to the system.
    pub fn open(&self, installer: &Path) -> Result<()> {
        let mut command = if cfg!(target_os = "macos") {
            Command::new("open")
        } else if cfg!(windows) {
            Command::new("explorer")
        } else {
            Command::new("xdg-open")
        };
        // An AppImage is the app itself, and goes where the person keeps it.
        let folder = installer.extension() == Some(OsStr::new("AppImage"));
        command.arg(if folder { installer.parent().unwrap_or(installer) } else { installer });
        hide_window(&mut command);
        command.spawn()?;
        Ok(())
    }
}

impl Releases for GitHubReleases {
    /// Reads where the page of the latest release leads, which has no limit of requests as the API has.
    fn latest(&self) -> Result<Version> {
        let latest = format!("{}/latest", self.url);
        let args = ["--head", "--max-time", "30", "-w", "\\n%{redirect_url}", &latest].map(OsStr::new);
        let answer = self.curl(&args)?.ok_or(Error::NoReleases)?;
        let page = answer.lines().last().unwrap_or_default();
        page.rsplit_once("/tag/").and_then(|(_, tag)| Version::parse(tag)).ok_or(Error::NoReleases)
    }

    fn download(&self, version: Version) -> Result<PathBuf> {
        let name = package().file_name(version, ARCH);
        let installer = self.dir.join(&name);
        // It only gets this name once it is whole.
        if installer.exists() {
            return Ok(installer);
        }
        fs::create_dir_all(&self.dir)?;
        let older: Vec<_> = fs::read_dir(&self.dir)?.flatten().map(|entry| entry.path()).collect();
        let temp = tempfile::NamedTempFile::new_in(&self.dir)?.into_temp_path();
        let url = format!("{}/download/v{version}/{name}", self.url);
        self.curl(&["-L".as_ref(), "-o".as_ref(), temp.as_os_str(), url.as_ref()])?
            .ok_or_else(|| Error::NoInstaller(version.to_string()))?;
        #[cfg(unix)]
        if package() == Package::AppImage {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&temp, fs::Permissions::from_mode(0o755))?;
        }
        temp.persist(&installer).map_err(|e| e.error)?;
        for file in older {
            // One that is still open stays until the next time.
            let _ = fs::remove_file(file);
        }
        Ok(installer)
    }
}

pub fn user_releases() -> Result<GitHubReleases> {
    let dir = match config::override_dir() {
        Some(dir) => dir.join("updates"),
        None => dirs::cache_dir().map_or_else(config::dir, |d| Ok(d.join("grimm")))?.join("updates"),
    };
    let url = std::env::var("GRIMM_RELEASES_URL").unwrap_or_else(|_| RELEASES.into());
    Ok(GitHubReleases { url, dir })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spec_0021_ca_01_releases_are_searched_where_they_are_published() {
        let makefile = include_str!("../../../../../Makefile");
        let published = makefile.lines().find_map(|line| line.strip_prefix("RELEASE_REPO ?= ")).unwrap();
        assert_eq!(RELEASES, format!("https://github.com/{published}/releases"));
    }
}
