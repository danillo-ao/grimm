#[path = "support/releases.rs"]
mod releases;

use std::fs;

use grimm_core::Error;
use grimm_core::contexts::updates::application::{Releases as _, current, newer};
use grimm_core::contexts::updates::domain::Version;
use grimm_core::contexts::updates::infrastructure::GitHubReleases;
use releases::Releases;
use tempfile::TempDir;

#[test]
fn spec_0013_ca_03_only_a_later_release_is_news() {
    let dir = TempDir::new().unwrap();
    let at = |tag| {
        let server = Releases::serve(tag, None);
        newer(&GitHubReleases { url: server.url, dir: dir.path().into() })
    };
    assert_eq!(at(Some("v99.0.0")).unwrap(), Version::parse("99.0.0"));
    assert_eq!(at(Some("v0.0.1")).unwrap(), None);
    let same: &'static str = Box::leak(format!("v{}", current()).into_boxed_str());
    assert_eq!(at(Some(same)).unwrap(), None);
    assert!(matches!(at(None), Err(Error::NoReleases)));
}

#[test]
fn an_installer_replaces_the_older_one_and_is_only_fetched_once() {
    let dir = TempDir::new().unwrap();
    let server = Releases::serve(Some("v99.0.0"), Some("instalador"));
    let app = GitHubReleases { url: server.url.clone(), dir: dir.path().join("updates") };
    let version = |text| Version::parse(text).unwrap();
    let older = app.download(version("98.0.0")).unwrap();
    let installer = app.download(version("99.0.0")).unwrap();
    assert_eq!(fs::read_to_string(&installer).unwrap(), "instalador");
    assert!(!older.exists());
    let asked = server.requests();
    assert_eq!(app.download(version("99.0.0")).unwrap(), installer);
    assert_eq!(server.requests(), asked);
}

#[test]
fn a_failed_download_leaves_nothing_that_looks_like_an_installer() {
    let dir = TempDir::new().unwrap();
    let app = |url| GitHubReleases { url, dir: dir.path().into() };
    let version = Version::parse("99.0.0").unwrap();
    let server = Releases::serve(Some("v99.0.0"), None);
    assert!(matches!(app(server.url).download(version), Err(Error::NoInstaller(_))));
    // Nothing listens there.
    let offline = app("http://127.0.0.1:9/releases".into());
    assert!(matches!(offline.latest(), Err(Error::Network(_))));
    assert!(matches!(offline.download(version), Err(Error::Network(_))));
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 0);
}
