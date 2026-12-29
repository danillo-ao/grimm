//! The use cases of `grimm-core`, as the interface calls them. All of them block.

use std::path::Path;

use grimm_core::contexts::merge::application::{Merges, OpenDocument};
use grimm_core::contexts::merge::domain::{MergeSession, Side, SideCommits, Whitespace};
use grimm_core::contexts::merge::infrastructure::GitMergeRepository;
use grimm_core::contexts::repository::application::{Overview, overview};
use grimm_core::contexts::repository::infrastructure::GitRepository;
use grimm_core::contexts::workspace::domain::{Project, Workspace};
use grimm_core::contexts::workspace::infrastructure::user_workspaces;

pub const COMMIT_LIMIT: u32 = 200;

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

/// The merge use cases of `root`, refused when it stopped being the active project.
fn merges(root: &Path) -> Reply<Merges<GitMergeRepository>> {
    let project = user_workspaces().and_then(|w| w.require_active(root)).map_err(message)?;
    Ok(Merges { repository: GitMergeRepository { root: project.root } })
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

pub fn project_state(root: &Path) -> Reply<(Overview, MergeSession)> {
    let session = merges(root)?.session().map_err(message)?;
    let overview = overview(&GitRepository { root: root.into() }, COMMIT_LIMIT).map_err(message)?;
    Ok((overview, session))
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
