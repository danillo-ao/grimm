use std::collections::HashSet;

use super::domain::{
    Activity, Branch, Commit, CommitDetails, Comparison, Diff, FileChange, GraphRow, Insights, Remote, Stash,
    StashAction, Status, Summary, Tag, graph,
};
use crate::{Error, Result};

pub trait RepositoryReader {
    fn status(&self) -> Result<Status>;
    /// The outermost folders where nothing is tracked, sorted and ending in `/`.
    fn untracked_folders(&self) -> Result<Vec<String>>;
    /// What changed in a file: from the HEAD to the index when `staged`, and from there to the folder when not.
    fn change(&self, change: &FileChange, staged: bool) -> Result<Diff>;
    fn branches(&self) -> Result<Vec<Branch>>;
    fn commits(&self, limit: u32) -> Result<Vec<Commit>>;
    fn tags(&self) -> Result<Vec<Tag>>;
    fn remotes(&self) -> Result<Vec<Remote>>;
    fn stashes(&self) -> Result<Vec<Stash>>;
    /// The date and the author of every commit of the HEAD since `start`.
    fn history(&self, start: i64) -> Result<Vec<(i64, String)>>;
    /// The commits of every branch and tag, each child before its parents.
    fn all_commits(&self, limit: u32) -> Result<Vec<Commit>>;
    /// The branch the others are measured against (SPEC-0011).
    fn default_branch(&self) -> Result<Option<String>>;
    /// When something was last fetched into this repository.
    fn last_fetch(&self) -> Result<Option<i64>>;
    fn commit(&self, revision: &str) -> Result<CommitDetails>;
    /// `limit` is for the commits of each side.
    fn compare(&self, base: &str, branch: &str, limit: u32) -> Result<Comparison>;
    /// Every commit of the HEAD since `start` but the merges, with the files it changed.
    fn activity(&self, start: i64) -> Result<Vec<Activity>>;
    /// How many commits the HEAD reaches.
    fn count_commits(&self) -> Result<usize>;
    /// The files in the HEAD.
    fn files(&self) -> Result<Vec<String>>;
}

pub trait StashWriter {
    /// Puts every change away, untracked files included. An empty message leaves it to Git.
    fn save_stash(&self, message: &str) -> Result<()>;
    /// `name` is the current `stash@{n}`.
    fn run_stash(&self, name: &str, action: &StashAction) -> Result<()>;
}

pub trait IndexWriter {
    /// Makes the index have what the folder has in `paths`, deletions included.
    fn stage(&self, paths: &[&str]) -> Result<()>;
    /// Makes the index have what the HEAD has in `paths`. The folder stays as it is.
    fn unstage(&self, paths: &[&str]) -> Result<()>;
}

pub trait RemoteFetcher {
    /// Updates what is known of every remote, and nothing else. When it fails, the last fetch is still the
    /// one before.
    fn fetch(&self) -> Result<()>;
}

pub struct Overview {
    pub status: Status,
    pub untracked_folders: Vec<String>,
    pub branches: Vec<Branch>,
    pub commits: Vec<Commit>,
    pub tags: Vec<Tag>,
    pub remotes: Vec<Remote>,
    pub stashes: Vec<Stash>,
    pub default_branch: Option<String>,
    pub last_fetch: Option<i64>,
}

/// Everything the desktop app lists for the active project, in one read.
pub fn overview(repository: &impl RepositoryReader, commit_limit: u32) -> Result<Overview> {
    Ok(Overview {
        status: repository.status()?,
        untracked_folders: repository.untracked_folders()?,
        branches: repository.branches()?,
        commits: repository.commits(commit_limit)?,
        tags: repository.tags()?,
        remotes: repository.remotes()?,
        stashes: repository.stashes()?,
        default_branch: repository.default_branch()?,
        last_fetch: repository.last_fetch()?,
    })
}

pub fn tree(repository: &impl RepositoryReader, limit: u32) -> Result<Vec<GraphRow>> {
    Ok(graph(repository.all_commits(limit)?))
}

/// What the history says about the periods that finish at `end`.
pub fn insights(repository: &impl RepositoryReader, end: i64) -> Result<Insights> {
    let history = repository.activity(Insights::start(end))?;
    Ok(Insights::new(end, repository.count_commits()?, &history, &repository.files()?))
}

/// The numbers of the weeks that finish at `end`.
pub fn summary(repository: &impl RepositoryReader, overview: &Overview, end: i64) -> Result<Summary> {
    let history = repository.history(Summary::start(end))?;
    Ok(Summary::new(end, &history, &overview.branches, &overview.status.changes))
}

pub fn fetch(repository: &(impl RepositoryReader + RemoteFetcher)) -> Result<()> {
    if repository.remotes()?.is_empty() {
        return Err(Error::NoRemotes);
    }
    repository.fetch()
}

/// Takes `changes` out of the index, when `staged`, or puts them in it. A file that is no longer as it was
/// seen stays as it is (SPEC-0028).
pub fn move_changes(
    repository: &(impl RepositoryReader + IndexWriter),
    changes: &[FileChange],
    staged: bool,
) -> Result<()> {
    let now: HashSet<_> = repository.status()?.changes.into_iter().collect();
    let same = changes.iter().filter(|change| change.can_move(staged) && now.contains(change));
    let paths: Vec<_> = same.flat_map(|change| change.names(staged)).collect();
    if paths.is_empty() {
        return Ok(());
    }
    if staged { repository.unstage(&paths) } else { repository.stage(&paths) }
}

pub fn save_stash(repository: &(impl RepositoryReader + StashWriter), message: &str) -> Result<()> {
    if repository.status()?.changes.is_empty() {
        return Err(Error::NothingToStash);
    }
    repository.save_stash(message.trim())
}

/// Acts on the stash that has `hash`, whatever its name is by now (SPEC-0010 CA-04).
pub fn act_on_stash(
    repository: &(impl RepositoryReader + StashWriter),
    hash: &str,
    action: &StashAction,
) -> Result<()> {
    let stashes = repository.stashes()?;
    let stash = stashes.iter().find(|s| s.hash == hash).ok_or(Error::StashNotFound)?;
    repository.run_stash(&stash.name, action)
}
