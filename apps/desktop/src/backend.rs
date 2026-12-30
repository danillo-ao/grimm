//! The use cases of `grimm-core`, as the interface calls them. All of them block.

use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

use chrono::{Days, Local, NaiveTime};
use grimm_core::Error;
use grimm_core::contexts::cli::application::{self as cli, CommandFolder};
use grimm_core::contexts::cli::domain::Installation;
use grimm_core::contexts::cli::infrastructure::user_folder;
use grimm_core::contexts::github::application::Accounts;
use grimm_core::contexts::github::domain::{Account, Profile};
use grimm_core::contexts::github::infrastructure::GhCli;
use grimm_core::contexts::merge::application::{Merges, OpenDocument};
use grimm_core::contexts::merge::domain::{MergeSession, Side, SideCommits, Whitespace};
use grimm_core::contexts::merge::infrastructure::GitMergeRepository;
use grimm_core::contexts::repository::application::{
    self as repository, Overview, RepositoryReader, act_on_stash, move_changes, overview, save_stash, summary,
};
use grimm_core::contexts::repository::domain::{
    CommitDetails, Comparison, Diff, FileChange, Insights, StashAction, Summary,
};
use grimm_core::contexts::repository::infrastructure::GitRepository;
use grimm_core::contexts::settings::application::SettingsStore;
use grimm_core::contexts::settings::domain::Settings;
use grimm_core::contexts::settings::infrastructure::user_settings;
use grimm_core::contexts::updates::application::{Releases, newer};
use grimm_core::contexts::updates::domain::Version;
use grimm_core::contexts::updates::infrastructure::user_releases;
use grimm_core::contexts::workspace::domain::{Project, Workspace};
use grimm_core::contexts::workspace::infrastructure::user_workspaces;

use crate::tree::Tree;

/// Of each side of a comparison.
pub const COMMIT_LIMIT: u32 = 200;
const TREE_LIMIT: u32 = 1000;

/// Errors reach the interface as the message the core wrote for the user.
pub type Reply<T> = Result<T, String>;

#[derive(Clone)]
pub struct ProjectView {
    pub project: Project,
    pub active: bool,
    /// The folder still exists on disk.
    pub available: bool,
}

fn message(e: impl ToString) -> String {
    e.to_string()
}

fn view(workspace: &Workspace) -> Vec<ProjectView> {
    let active = workspace.active().map(|p| &p.root);
    workspace
        .projects()
        .iter()
        .map(|p| ProjectView {
            project: p.clone(),
            active: active == Some(&p.root),
            available: p.root.exists(),
        })
        .collect()
}

/// Refuses `root` when it stopped being the active project.
fn active(root: &Path) -> Reply<PathBuf> {
    Ok(user_workspaces().and_then(|w| w.require_active(root)).map_err(message)?.root)
}

fn merges(root: &Path) -> Reply<Merges<GitMergeRepository>> {
    Ok(Merges { repository: GitMergeRepository { root: active(root)? } })
}

/// When today ends on this computer.
fn tomorrow() -> i64 {
    let now = Local::now();
    let midnight = (now.date_naive() + Days::new(1)).and_time(NaiveTime::MIN);
    // A clock change may skip midnight.
    midnight.and_local_timezone(Local).earliest().unwrap_or(now).timestamp()
}

pub fn projects() -> Reply<Vec<ProjectView>> {
    Ok(view(&user_workspaces().and_then(|w| w.list()).map_err(message)?))
}

pub fn open_project(path: &Path) -> Reply<Vec<ProjectView>> {
    Ok(view(&user_workspaces().and_then(|w| w.open(path)).map_err(message)?))
}

pub fn activate_project(root: &Path) -> Reply<Vec<ProjectView>> {
    Ok(view(&user_workspaces().and_then(|w| w.activate(&root.to_string_lossy())).map_err(message)?))
}

pub fn close_project(root: &Path) -> Reply<Vec<ProjectView>> {
    Ok(view(&user_workspaces().and_then(|w| w.close(&root.to_string_lossy())).map_err(message)?))
}

pub fn project_state(root: &Path, commit_limit: u32) -> Reply<(Overview, Summary, MergeSession)> {
    let session = merges(root)?.session().map_err(message)?;
    let repository = GitRepository { root: root.into() };
    let overview = overview(&repository, commit_limit).map_err(message)?;
    let summary = summary(&repository, &overview, tomorrow()).map_err(message)?;
    Ok((overview, summary, session))
}

pub fn tree(root: &Path) -> Reply<Tree> {
    let rows = repository::tree(&GitRepository { root: active(root)? }, TREE_LIMIT);
    rows.map(Tree::new).map_err(message)
}

pub fn insights(root: &Path) -> Reply<Insights> {
    repository::insights(&GitRepository { root: active(root)? }, tomorrow()).map_err(message)
}

pub fn commit(root: &Path, hash: &str) -> Reply<CommitDetails> {
    GitRepository { root: active(root)? }.commit(hash).map_err(message)
}

pub fn change(root: &Path, change: &FileChange, staged: bool) -> Reply<Diff> {
    GitRepository { root: active(root)? }.change(change, staged).map_err(message)
}

pub fn move_files(root: &Path, changes: &[FileChange], staged: bool) -> Reply<()> {
    move_changes(&GitRepository { root: active(root)? }, changes, staged).map_err(message)
}

pub fn compare(root: &Path, base: &str, branch: &str) -> Reply<Comparison> {
    GitRepository { root: active(root)? }.compare(base, branch, COMMIT_LIMIT).map_err(message)
}

pub fn fetch(root: &Path) -> Reply<()> {
    repository::fetch(&GitRepository { root: active(root)? }).map_err(message)
}

pub fn save_changes(root: &Path, name: &str) -> Reply<()> {
    save_stash(&GitRepository { root: active(root)? }, name).map_err(message)
}

pub fn run_stash(root: &Path, hash: &str, action: &StashAction) -> Reply<()> {
    act_on_stash(&GitRepository { root: active(root)? }, hash, action).map_err(message)
}

pub fn open_conflict(root: &Path, path: &str, whitespace: Whitespace) -> Reply<OpenDocument> {
    merges(root)?.open(path, whitespace).map_err(message)
}

pub fn side_commits(root: &Path, path: &str) -> Reply<SideCommits> {
    merges(root)?.commits(path).map_err(message)
}

pub fn save_conflict(root: &Path, path: &str, content: &str, revision: &str) -> Reply<()> {
    merges(root)?.save(path, content, revision).map_err(message)
}

pub fn take_side(root: &Path, path: &str, side: Side) -> Reply<()> {
    merges(root)?.take(path, side).map_err(message)
}

pub fn accept_disk(root: &Path, path: &str) -> Reply<()> {
    merges(root)?.accept_disk(path).map_err(message)
}

pub fn finish_operation(root: &Path) -> Reply<()> {
    merges(root)?.finish().map(drop).map_err(message)
}

pub fn settings() -> Reply<Settings> {
    user_settings().and_then(|s| s.load()).map_err(message)
}

pub fn save_settings(settings: &Settings) -> Reply<()> {
    user_settings().and_then(|s| s.save(settings)).map_err(message)
}

pub fn command() -> Reply<Installation> {
    user_folder().and_then(|f| f.find()).map_err(message)
}

pub fn install_command(replace: bool) -> Reply<Installation> {
    user_folder().and_then(|f| cli::install(&f, replace)).map_err(message)
}

pub fn uninstall_command() -> Reply<Installation> {
    user_folder().and_then(|f| cli::uninstall(&f)).map_err(message)
}

pub fn newer_version() -> Reply<Option<Version>> {
    user_releases().and_then(|r| newer(&r)).map_err(message)
}

pub fn download_update(version: Version) -> Reply<PathBuf> {
    user_releases().and_then(|r| r.download(version)).map_err(message)
}

pub fn open_installer(installer: &Path) -> Reply<()> {
    user_releases().and_then(|r| r.open(installer)).map_err(message)
}

pub fn release_page(version: Version) -> Reply<String> {
    Ok(user_releases().map_err(message)?.page(version))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GitHub {
    /// The GitHub CLI is not installed.
    Missing,
    Disconnected,
    Connected(Account),
}

pub fn github() -> Reply<GitHub> {
    match GhCli::default().current() {
        Ok(account) => Ok(account.map_or(GitHub::Disconnected, GitHub::Connected)),
        Err(Error::GhMissing) => Ok(GitHub::Missing),
        Err(e) => Err(message(e)),
    }
}

/// No account and no GitHub CLI are the same here: there is no profile to show.
pub fn github_login() -> Option<String> {
    GhCli::default().login().ok().flatten()
}

pub fn github_profile(login: &str) -> Reply<Profile> {
    GhCli::default().profile(login).map_err(message)
}

pub fn connect_github(show: &dyn Fn(&str), cancelled: &AtomicBool) -> Reply<GitHub> {
    GhCli::default().connect(show, cancelled).map_err(message)?;
    github()
}

pub fn disconnect_github(login: &str) -> Reply<GitHub> {
    GhCli::default().disconnect(login).map_err(message)?;
    github()
}
