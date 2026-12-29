use super::domain::{Branch, Commit, Remote, Stash, Status, Tag};
use crate::Result;

pub trait RepositoryReader {
    fn status(&self) -> Result<Status>;
    fn branches(&self) -> Result<Vec<Branch>>;
    fn commits(&self, limit: u32) -> Result<Vec<Commit>>;
    fn tags(&self) -> Result<Vec<Tag>>;
    fn remotes(&self) -> Result<Vec<Remote>>;
    fn stashes(&self) -> Result<Vec<Stash>>;
}

pub struct Overview {
    pub status: Status,
    pub branches: Vec<Branch>,
    pub commits: Vec<Commit>,
    pub tags: Vec<Tag>,
    pub remotes: Vec<Remote>,
    pub stashes: Vec<Stash>,
}

/// Everything the desktop app lists for the active project, in one read.
pub fn overview(repository: &impl RepositoryReader, commit_limit: u32) -> Result<Overview> {
    Ok(Overview {
        status: repository.status()?,
        branches: repository.branches()?,
        commits: repository.commits(commit_limit)?,
        tags: repository.tags()?,
        remotes: repository.remotes()?,
        stashes: repository.stashes()?,
    })
}
