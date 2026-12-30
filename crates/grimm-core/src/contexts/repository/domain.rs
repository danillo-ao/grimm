mod graph;
mod insights;

pub use graph::{GraphRow, graph};
pub use insights::{Activity, Contributor, Insights, PERIODS};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Head {
    Branch(String),
    Detached(String),
    Unborn(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ChangeKind {
    Added,
    Modified,
    Deleted,
    Renamed,
    Copied,
    TypeChanged,
    Untracked,
    Conflicted,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct FileChange {
    pub path: String,
    pub original_path: Option<String>,
    pub staged: Option<ChangeKind>,
    pub unstaged: Option<ChangeKind>,
}

impl FileChange {
    /// The one kind that sums the file up: what is staged says more than what came after it.
    pub fn kind(&self) -> Option<ChangeKind> {
        self.staged.or(self.unstaged)
    }

    /// Another repository, whose files Git does not read.
    pub fn is_repository(&self) -> bool {
        self.path.ends_with('/')
    }

    /// Whether it can leave the index, when `staged`, or go into it. A conflict cannot: Git would take it
    /// as resolved.
    pub fn can_move(&self, staged: bool) -> bool {
        let part = if staged { self.staged } else { self.unstaged };
        part.is_some_and(|kind| kind != ChangeKind::Conflicted) && !self.is_repository()
    }

    /// Whether moving it throws away a version that is only in the index (SPEC-0028).
    pub fn loses_index(&self, staged: bool) -> bool {
        self.staged.is_some()
            && if staged { self.unstaged.is_some() } else { self.unstaged == Some(ChangeKind::Deleted) }
    }

    /// The names of a part. Without the one it had, a renamed file would look like a new one.
    pub fn names(&self, staged: bool) -> impl Iterator<Item = &str> {
        let kind = if staged { self.staged } else { self.unstaged };
        let before = self.original_path.as_deref().filter(|_| kind == Some(ChangeKind::Renamed));
        before.into_iter().chain([self.path.as_str()])
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Status {
    pub head: Head,
    pub changes: Vec<FileChange>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Upstream {
    pub name: String,
    pub ahead: u32,
    pub behind: u32,
    /// The upstream is configured but no longer exists on the remote.
    pub gone: bool,
}

/// How far a branch is from another one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Distance {
    /// Commits only this branch has.
    pub ahead: u32,
    /// Commits only the other one has.
    pub behind: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Branch {
    pub name: String,
    pub is_current: bool,
    pub is_remote: bool,
    pub upstream: Option<Upstream>,
    /// How far it is from the default branch, when there is one.
    pub base: Option<Distance>,
    pub hash: String,
    pub subject: String,
    /// Unix seconds, like every date in this module.
    pub date: i64,
}

impl Branch {
    /// The full name, which no tag can be taken for.
    pub fn reference(&self) -> String {
        format!("refs/{}/{}", if self.is_remote { "remotes" } else { "heads" }, self.name)
    }

    /// Whether it is the default branch, or the local one with the same name (SPEC-0018).
    pub fn is_default(&self, default: &str) -> bool {
        self.name == default || (!self.is_remote && default.strip_prefix("origin/") == Some(&self.name))
    }

    /// Nobody has committed to it for longer than the last of `BRANCH_AGES` (SPEC-0018).
    pub fn is_stale(&self, now: i64) -> bool {
        self.date < now - BRANCH_AGES[BRANCH_AGES.len() - 1] * DAY
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Commit {
    pub hash: String,
    /// More than one in a merge, none in a first commit.
    pub parents: Vec<String>,
    pub author: String,
    pub date: i64,
    pub refs: Vec<String>,
    pub subject: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileStat {
    pub path: String,
    pub original_path: Option<String>,
    /// Lines added and removed. A binary file has none.
    pub lines: Option<(u32, u32)>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diff {
    pub files: Vec<(ChangeKind, FileStat)>,
    /// As `git diff` writes it.
    pub patch: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommitDetails {
    /// With the whole hash.
    pub commit: Commit,
    pub email: String,
    /// What the message says after the subject.
    pub body: String,
    /// Against the first parent, or against nothing.
    pub diff: Diff,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Comparison {
    /// Commits only the branch has.
    pub ahead: Vec<Commit>,
    /// Commits only the base has.
    pub behind: Vec<Commit>,
    /// What the branch changed since the common ancestor.
    pub diff: Diff,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tag {
    pub name: String,
    /// The commit, even when the tag is an annotated object.
    pub commit: String,
    pub date: i64,
    pub subject: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Remote {
    pub name: String,
    pub url: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stash {
    /// `stash@{n}`, which passes to another stash when one enters or leaves.
    pub name: String,
    /// Tells the stash apart whatever its name is now.
    pub hash: String,
    pub date: i64,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StashAction {
    /// Brings the changes back and keeps the stash.
    Apply,
    /// Brings the changes back and removes the stash.
    Pop,
    /// The same as `Pop`, in a new branch that starts where the stash was made.
    Branch(String),
    Drop,
}

const DAY: i64 = 24 * 60 * 60;
const WEEK: i64 = 7 * DAY;
/// How many weeks `Summary` looks back.
pub const WEEKS: usize = 12;
/// The ages, in days, that split the branches of `Summary`. The last group is older than all.
pub const BRANCH_AGES: [i64; 3] = [7, 30, 90];

/// The project in numbers (SPEC-0009).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Summary {
    /// Unix seconds of the end of the last week, exclusive.
    pub end: i64,
    /// Commits of each week, the oldest first.
    pub weeks: [usize; WEEKS],
    /// Who made those commits, the most frequent first.
    pub authors: Vec<(String, usize)>,
    pub branches: [usize; BRANCH_AGES.len() + 1],
    /// Changed files of each kind, the most frequent first.
    pub changes: Vec<(ChangeKind, usize)>,
}

impl Summary {
    /// When the first week starts.
    pub fn start(end: i64) -> i64 {
        end - WEEKS as i64 * WEEK
    }

    /// `history` has the date and the author of each commit.
    pub fn new(end: i64, history: &[(i64, String)], branches: &[Branch], changes: &[FileChange]) -> Self {
        let mut weeks = [0; WEEKS];
        let mut authors = Vec::new();
        for (date, author) in history.iter().filter(|(date, _)| (Self::start(end)..end).contains(date)) {
            weeks[((date - Self::start(end)) / WEEK) as usize] += 1;
            count(&mut authors, author.clone());
        }
        authors.sort_by(|(a, m), (b, n)| n.cmp(m).then_with(|| a.cmp(b)));
        let mut ages = [0; BRANCH_AGES.len() + 1];
        for branch in branches {
            ages[BRANCH_AGES.iter().filter(|days| branch.date < end - *days * DAY).count()] += 1;
        }
        let mut kinds = Vec::new();
        for kind in changes.iter().filter_map(FileChange::kind) {
            count(&mut kinds, kind);
        }
        kinds.sort_by_key(|(_, n)| std::cmp::Reverse(*n));
        Self { end, weeks, authors, branches: ages, changes: kinds }
    }

    /// The first and the last second of a week.
    pub fn week(&self, index: usize) -> (i64, i64) {
        let start = Self::start(self.end) + index as i64 * WEEK;
        (start, start + WEEK - 1)
    }
}

fn count<T: PartialEq>(counts: &mut Vec<(T, usize)>, value: T) {
    match counts.iter_mut().find(|(seen, _)| *seen == value) {
        Some((_, n)) => *n += 1,
        None => counts.push((value, 1)),
    }
}

impl Remote {
    pub fn new(name: &str, url: &str) -> Self {
        Self { name: name.into(), url: without_credentials(url) }
    }
}

/// Drops `user:password@` or `token@` from URLs with a scheme. `ssh` keeps its user, which is not a secret.
fn without_credentials(url: &str) -> String {
    let Some((scheme, rest)) = url.split_once("://") else {
        return url.into();
    };
    let (authority, path) = rest.split_at(rest.find('/').unwrap_or(rest.len()));
    match authority.rsplit_once('@') {
        Some((user, host)) if scheme == "ssh" => {
            let user = user.split(':').next().unwrap_or_default();
            format!("{scheme}://{user}@{host}{path}")
        }
        Some((_, host)) => format!("{scheme}://{host}{path}"),
        None => url.into(),
    }
}

/// Hides the credentials of every URL in what Git says.
pub fn hide_credentials(text: &str) -> String {
    text.split_inclusive(char::is_whitespace).map(without_credentials).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spec_0011_ca_12_no_credential_is_left_in_a_message() {
        let said =
            "fatal: could not read Password for 'https://ghp_x@github.com': terminal\nssh://git:s@h/a b@c";
        let shown = "fatal: could not read Password for 'https://github.com': terminal\nssh://git@h/a b@c";
        assert_eq!(hide_credentials(said), shown);
    }

    #[test]
    fn spec_0028_ca_02_and_ca_05_what_can_move_and_what_would_be_lost() {
        use ChangeKind::{Added, Conflicted, Deleted, Modified, Untracked};
        let change = |path: &str, staged, unstaged| FileChange {
            path: path.into(),
            original_path: None,
            staged,
            unstaged,
        };
        // Each answer is for taking out of the index and then for putting in it.
        for (change, moves, loses) in [
            (change("a", Some(Modified), None), [true, false], [false, false]),
            (change("a", None, Some(Modified)), [false, true], [false, false]),
            (change("a", None, Some(Deleted)), [false, true], [false, false]),
            (change("a", None, Some(Untracked)), [false, true], [false, false]),
            (change("a", Some(Modified), Some(Modified)), [true, true], [true, false]),
            (change("a", Some(Added), Some(Deleted)), [true, true], [true, true]),
            (change("a", None, Some(Conflicted)), [false, false], [false, false]),
            (change("a/", None, Some(Untracked)), [false, false], [false, false]),
        ] {
            assert_eq!([true, false].map(|staged| change.can_move(staged)), moves, "{change:?}");
            assert_eq!([true, false].map(|staged| change.loses_index(staged)), loses, "{change:?}");
        }
    }

    #[test]
    fn spec_0009_ca_02_and_ca_03_commits_fall_in_their_week_and_authors_are_ranked() {
        let end = 100 * WEEK;
        let start = Summary::start(end);
        let by = |date: i64, author: &str| (date, author.to_owned());
        let history = [
            by(end, "futuro"),
            by(end - 1, "Bia"),
            by(end - WEEK, "Caio"),
            by(end - WEEK - 1, "Ana"),
            by(start, "Caio"),
            by(start - 1, "antes"),
        ];
        let summary = Summary::new(end, &history, &[], &[]);
        assert_eq!(summary.weeks, [1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 2]);
        let authors: Vec<_> = summary.authors.iter().map(|(name, n)| (name.as_str(), *n)).collect();
        assert_eq!(authors, [("Caio", 2), ("Ana", 1), ("Bia", 1)]);
        assert_eq!(summary.week(WEEKS - 1), (end - WEEK, end - 1));
    }

    #[test]
    fn spec_0009_ca_04_each_branch_has_one_age_and_each_file_one_kind() {
        let end = 1000 * DAY;
        let branch = |days: i64| Branch {
            name: String::new(),
            is_current: false,
            is_remote: false,
            upstream: None,
            base: None,
            hash: String::new(),
            subject: String::new(),
            date: end - days * DAY,
        };
        let change =
            |staged, unstaged| FileChange { path: String::new(), original_path: None, staged, unstaged };
        let (added, modified) = (Some(ChangeKind::Added), Some(ChangeKind::Modified));
        let branches = [-1, 7, 8, 30, 31, 90, 91, 400].map(branch);
        let changes = [change(added, modified), change(None, modified), change(modified, None)];
        let summary = Summary::new(end, &[], &branches, &changes);
        assert_eq!(summary.branches, [2, 2, 2, 2]);
        assert_eq!(summary.changes, [(ChangeKind::Modified, 2), (ChangeKind::Added, 1)]);
    }

    #[test]
    fn spec_0018_ca_01_the_local_branch_with_the_name_of_the_default_is_the_default_too() {
        let branch = |name: &str, is_remote: bool| Branch {
            name: name.into(),
            is_current: false,
            is_remote,
            upstream: None,
            base: None,
            hash: String::new(),
            subject: String::new(),
            date: 0,
        };
        assert!(branch("origin/main", true).is_default("origin/main"));
        assert!(branch("main", false).is_default("origin/main"));
        assert!(branch("main", false).is_default("main"));
        assert!(!branch("fork/main", true).is_default("origin/main"));
        assert!(!branch("feature", false).is_default("origin/main"));
    }

    #[test]
    fn spec_0002_ca_05_remote_urls_never_carry_credentials() {
        for (url, shown) in [
            ("https://user:p@ss@host/a@b.git", "https://host/a@b.git"),
            ("https://token@github.com/a/b.git", "https://github.com/a/b.git"),
            ("ssh://git:pw@host:22/a.git", "ssh://git@host:22/a.git"),
            ("git@github.com:a/b.git", "git@github.com:a/b.git"),
            ("/srv/a.git", "/srv/a.git"),
        ] {
            assert_eq!(Remote::new("origin", url).url, shown);
        }
    }
}
