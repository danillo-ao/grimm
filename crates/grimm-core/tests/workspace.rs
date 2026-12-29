mod support;

use std::fs;

use grimm_core::Error;
use grimm_core::contexts::workspace::application::Workspaces;
use grimm_core::contexts::workspace::infrastructure::{GitLocator, JsonWorkspaceStore};
use support::Repo;
use tempfile::TempDir;

fn workspaces(dir: &TempDir) -> Workspaces<JsonWorkspaceStore, GitLocator> {
    Workspaces { store: JsonWorkspaceStore { dir: dir.path().join("grimm") }, locator: GitLocator }
}

#[test]
fn spec_0001_ca_01_opening_a_subfolder_opens_and_activates_the_root() {
    let (config, repo) = (TempDir::new().unwrap(), Repo::new());
    repo.write("src/deep/a.txt", "a");
    let app = workspaces(&config);
    app.open(&repo.root().join("src/deep")).unwrap();
    let active = workspaces(&config).active().unwrap();
    assert_eq!(fs::canonicalize(active.root).unwrap(), fs::canonicalize(repo.root()).unwrap());
}

#[test]
fn spec_0001_ca_03_a_folder_outside_a_repository_is_refused() {
    let (config, plain) = (TempDir::new().unwrap(), TempDir::new().unwrap());
    let app = workspaces(&config);
    assert!(matches!(app.open(plain.path()), Err(Error::NotARepository(_))));
    assert!(matches!(app.open(&plain.path().join("missing")), Err(Error::NotARepository(_))));
    assert!(app.list().unwrap().projects().is_empty());
}

#[test]
fn spec_0001_ca_07_a_corrupt_file_is_reported_and_kept() {
    let (config, repo) = (TempDir::new().unwrap(), Repo::new());
    let app = workspaces(&config);
    app.open(repo.root()).unwrap();
    let file = config.path().join("grimm/workspace.json");
    fs::write(&file, "{ broken").unwrap();
    assert!(matches!(app.open(repo.root()), Err(Error::CorruptWorkspace { .. })));
    assert_eq!(fs::read_to_string(file).unwrap(), "{ broken");
}

#[test]
fn acting_on_a_project_that_is_no_longer_active_is_refused() {
    let (config, a, b) = (TempDir::new().unwrap(), Repo::new(), Repo::new());
    let app = workspaces(&config);
    app.open(a.root()).unwrap();
    let first = app.active().unwrap();
    app.require_active(&first.root).unwrap();
    app.open(b.root()).unwrap();
    assert!(matches!(app.require_active(&first.root), Err(Error::ActiveProjectChanged)));
}
