use std::collections::HashMap;
use std::fs::File;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use super::application::{IndexWriter, RemoteFetcher, RepositoryReader, StashWriter};
use super::domain::{
    Activity, Branch, ChangeKind, Commit, CommitDetails, Comparison, Diff, Distance, FileChange, FileStat,
    Head, Remote, Stash, StashAction, Status, Tag, Upstream, hide_credentials,
};
use crate::git::{Git, fields};
use crate::{Error, Result};

pub struct GitRepository {
    pub root: PathBuf,
}

impl GitRepository {
    fn git(&self) -> Git<'_> {
        Git { root: &self.root }
    }

    fn has_commits(&self) -> Result<bool> {
        self.git().succeeds(&["rev-parse", "--verify", "--quiet", "HEAD"])
    }

    fn has_conflicts(&self) -> Result<bool> {
        Ok(!self.git().bytes(&["ls-files", "--unmerged"])?.is_empty())
    }

    fn log(&self, args: &[&str]) -> Result<Vec<Commit>> {
        let format = "--format=%h%x1f%p%x1f%an%x1f%ct%x1f%D%x1f%s";
        let output = self.git().text(&[&["log", "-z", "--no-show-signature", format], args].concat())?;
        Ok(output
            .split('\0')
            .filter_map(fields::<6>)
            .map(|[hash, parents, author, date, refs, subject]| Commit {
                hash: hash.into(),
                parents: parents.split_whitespace().map(Into::into).collect(),
                author: author.into(),
                date: date.parse().unwrap_or(0),
                refs: refs.split(", ").filter(|r| !r.is_empty()).map(Into::into).collect(),
                subject: subject.into(),
            })
            .collect())
    }

    /// The hash of the commit a person named, which is then safe to pass to any command.
    fn resolve(&self, revision: &str) -> Result<String> {
        let commit = format!("{revision}^{{commit}}");
        match self.git().line(&["rev-parse", "--verify", "--quiet", "--end-of-options", &commit]) {
            Err(Error::Git { .. }) => Err(Error::RevisionNotFound(revision.into())),
            found => found,
        }
    }

    /// `command` is what to compare, as `show` or `diff` take it. Without `paths`, every file enters.
    fn diff(&self, command: &[&str], paths: &[&str]) -> Result<Diff> {
        let read = |options: &[&str]| self.git().difference(&[command, options, &["--"], paths].concat());
        Ok(Diff {
            files: parse_files(&read(&["-z", "-M", "--raw", "--numstat"])?),
            patch: read(&["-M", "--patch", "--no-color", "--no-ext-diff", "--no-textconv"])?,
        })
    }

    /// Runs `command` on `paths`, which may be more than fit in a command line.
    fn on_paths(&self, command: &[&str], paths: &[&str]) -> Result<()> {
        let args = [command, &["--pathspec-from-file=-", "--pathspec-file-nul"]].concat();
        self.git().bytes_with_input(&args, paths.join("\0").as_bytes()).map(drop)
    }

    /// The file whose date is the one of the last fetch.
    fn fetch_head(&self) -> Result<PathBuf> {
        Ok(self.root.join(self.git().line(&["rev-parse", "--git-path", "FETCH_HEAD"])?))
    }

    /// The full name of the default branch.
    fn default_ref(&self) -> Result<Option<String>> {
        let origin_head = "refs/remotes/origin/HEAD";
        let known = [
            "refs/remotes/origin/main",
            "refs/remotes/origin/master",
            "refs/heads/main",
            "refs/heads/master",
        ];
        let command = ["for-each-ref", "--format=%(refname)%1f%(symref)", origin_head];
        let output = self.git().text(&[&command[..], &known].concat())?;
        let found: HashMap<_, _> = output.lines().filter_map(|l| l.split_once('\x1f')).collect();
        let head = found.get(origin_head).filter(|target| !target.is_empty());
        let default = head.copied().or_else(|| known.into_iter().find(|name| found.contains_key(name)));
        Ok(default.map(Into::into))
    }

    /// How far each branch is from `base`, by full name.
    fn distances(&self, base: &str) -> Result<HashMap<String, Distance>> {
        let format = format!("--format=%(refname) %(ahead-behind:{base})");
        match self.git().text(&["for-each-ref", &format, "refs/heads", "refs/remotes"]) {
            // Git before 2.41 does not know the field.
            Err(Error::Git { .. }) => self.distances_one_by_one(base),
            output => Ok(output?.lines().filter_map(parse_distance).collect()),
        }
    }

    fn distances_one_by_one(&self, base: &str) -> Result<HashMap<String, Distance>> {
        let names =
            self.git().text(&["for-each-ref", "--format=%(refname)", "refs/heads", "refs/remotes"])?;
        let mut distances = HashMap::new();
        for name in names.lines() {
            let sides = format!("{name}...{base}");
            let counts = self.git().line(&["rev-list", "--left-right", "--count", &sides])?;
            distances.extend(parse_distance(&format!("{name} {}", counts.replace('\t', " "))));
        }
        Ok(distances)
    }
}

/// Parses `refs/heads/main 1 2`: the name, ahead and behind.
fn parse_distance(line: &str) -> Option<(String, Distance)> {
    let mut parts = line.rsplitn(3, ' ');
    let (behind, ahead) = (parts.next()?.parse().ok()?, parts.next()?.parse().ok()?);
    Some((parts.next()?.into(), Distance { ahead, behind }))
}

/// Parses `--numstat -z`, where a renamed file has its two names in records of their own.
fn parse_numstat<'a>(mut records: impl Iterator<Item = &'a str>) -> Vec<FileStat> {
    let mut files = Vec::new();
    while let Some(record) = records.next() {
        let Some((added, rest)) = record.split_once('\t') else { continue };
        let Some((removed, path)) = rest.split_once('\t') else { continue };
        let lines = added.parse().ok().zip(removed.parse().ok());
        let original_path = if path.is_empty() { records.next().map(Into::into) } else { None };
        let path = if path.is_empty() { records.next().unwrap_or_default() } else { path };
        files.push(FileStat { path: path.into(), original_path, lines });
    }
    files
}

/// Parses `--raw --numstat -z`: first the kind of every change, then its lines, in the same order.
fn parse_files(output: &str) -> Vec<(ChangeKind, FileStat)> {
    let mut records = output.split('\0').peekable();
    let mut kinds = Vec::new();
    while let Some(record) = records.next_if(|r| r.starts_with(':')) {
        let code = record.rsplit(' ').next().and_then(|status| status.chars().next()).unwrap_or('M');
        let kind = change(code).unwrap_or(ChangeKind::Modified);
        let paths = if matches!(kind, ChangeKind::Renamed | ChangeKind::Copied) { 2 } else { 1 };
        records.by_ref().take(paths).for_each(drop);
        kinds.push(kind);
    }
    kinds.into_iter().zip(parse_numstat(records)).collect()
}

fn change(code: char) -> Option<ChangeKind> {
    Some(match code {
        'A' => ChangeKind::Added,
        'M' => ChangeKind::Modified,
        'D' => ChangeKind::Deleted,
        'R' => ChangeKind::Renamed,
        'C' => ChangeKind::Copied,
        'T' => ChangeKind::TypeChanged,
        _ => return None,
    })
}

/// Parses `git status --porcelain=v2 --branch -z`.
fn parse_status(output: &str) -> Status {
    let (mut oid, mut branch) = ("", "");
    let mut changes = Vec::new();
    let mut records = output.split('\0');
    while let Some(record) = records.next() {
        let Some((kind, rest)) = record.split_once(' ') else { continue };
        // Fields before the path: 7 for ordinary, 8 for renamed, 9 for unmerged entries.
        let path_after = |n: usize| rest.splitn(n + 1, ' ').nth(n).unwrap_or_default().to_owned();
        let mut codes = rest.chars();
        let (x, y) = (codes.next().unwrap_or('.'), codes.next().unwrap_or('.'));
        match kind {
            "#" => match rest.split_once(' ') {
                Some(("branch.oid", value)) => oid = value,
                Some(("branch.head", value)) => branch = value,
                _ => {}
            },
            "1" => changes.push(FileChange {
                path: path_after(7),
                original_path: None,
                staged: change(x),
                unstaged: change(y),
            }),
            "2" => changes.push(FileChange {
                path: path_after(8),
                original_path: records.next().map(str::to_owned),
                staged: change(x),
                unstaged: change(y),
            }),
            "u" => changes.push(FileChange {
                path: path_after(9),
                original_path: None,
                staged: None,
                unstaged: Some(ChangeKind::Conflicted),
            }),
            "?" => changes.push(FileChange {
                path: rest.to_owned(),
                original_path: None,
                staged: None,
                unstaged: Some(ChangeKind::Untracked),
            }),
            _ => {}
        }
    }
    let head = match (oid, branch) {
        ("(initial)", name) => Head::Unborn(name.into()),
        (oid, "(detached)") => Head::Detached(oid.chars().take(8).collect()),
        (_, name) => Head::Branch(name.into()),
    };
    Status { head, changes }
}

/// Parses `%(upstream:track)`: empty, `[gone]` or `[ahead 1, behind 2]`.
fn parse_upstream(name: &str, track: &str) -> Option<Upstream> {
    if name.is_empty() {
        return None;
    }
    let track = track.trim_matches(['[', ']']);
    let count = |label: &str| {
        track.split(", ").find_map(|part| part.strip_prefix(label)?.trim().parse().ok()).unwrap_or(0)
    };
    Some(Upstream {
        name: name.into(),
        ahead: count("ahead"),
        behind: count("behind"),
        gone: track == "gone",
    })
}

impl RepositoryReader for GitRepository {
    fn status(&self) -> Result<Status> {
        let args = ["status", "--porcelain=v2", "--branch", "-z", "--untracked-files=all"];
        Ok(parse_status(&self.git().text(&args)?))
    }

    fn untracked_folders(&self) -> Result<Vec<String>> {
        let args =
            ["ls-files", "--others", "--exclude-standard", "--directory", "--no-empty-directory", "-z"];
        let output = self.git().text(&args)?;
        let mut folders: Vec<_> =
            output.split('\0').filter(|path| path.ends_with('/')).map(Into::into).collect();
        folders.sort();
        Ok(folders)
    }

    fn change(&self, change: &FileChange, staged: bool) -> Result<Diff> {
        let path = change.path.as_str();
        if !staged && change.unstaged == Some(ChangeKind::Untracked) {
            // Alone, `-` would be the standard input.
            let mut diff = self.diff(&["diff", "--no-index"], &["/dev/null", &format!("./{path}")])?;
            for (kind, stat) in &mut diff.files {
                *kind = ChangeKind::Untracked;
                *stat = FileStat { path: path.into(), original_path: None, lines: stat.lines };
            }
            return Ok(diff);
        }
        let paths: Vec<_> = change.names(staged).collect();
        self.diff(if staged { &["diff", "--cached"] } else { &["diff"] }, &paths)
    }

    fn branches(&self) -> Result<Vec<Branch>> {
        let format = "--format=%(HEAD)%1f%(refname)%1f%(symref)%1f%(upstream:short)%1f%(upstream:track)\
                      %1f%(objectname:short)%1f%(committerdate:unix)%1f%(subject)";
        let args = ["for-each-ref", "--sort=-committerdate", format, "refs/heads", "refs/remotes"];
        let output = self.git().text(&args)?;
        let base = self.default_ref()?;
        let bases = base.map_or(Ok(HashMap::new()), |base| self.distances(&base))?;
        let mut branches: Vec<_> = output
            .lines()
            .filter_map(fields::<8>)
            // `origin/HEAD` is an alias, not a branch.
            .filter(|f| f[2].is_empty())
            .filter_map(|[head, refname, _, upstream, track, hash, date, subject]| {
                let local = refname.strip_prefix("refs/heads/");
                Some(Branch {
                    name: local.or_else(|| refname.strip_prefix("refs/remotes/"))?.into(),
                    is_current: head == "*",
                    is_remote: local.is_none(),
                    upstream: parse_upstream(upstream, track),
                    base: bases.get(refname).copied(),
                    hash: hash.into(),
                    subject: subject.into(),
                    date: date.parse().unwrap_or(0),
                })
            })
            .collect();
        branches.sort_by_key(|b| (b.is_remote, !b.is_current));
        Ok(branches)
    }

    fn commits(&self, limit: u32) -> Result<Vec<Commit>> {
        if !self.has_commits()? {
            return Ok(Vec::new());
        }
        self.log(&[&format!("--max-count={limit}")])
    }

    fn tags(&self) -> Result<Vec<Tag>> {
        let format = "--format=%(refname:strip=2)%1f%(objectname:short)%1f%(*objectname:short)\
                      %1f%(creatordate:unix)%1f%(subject)";
        let output = self.git().text(&["for-each-ref", "--sort=-creatordate", format, "refs/tags"])?;
        Ok(output
            .lines()
            .filter_map(fields::<5>)
            .map(|[name, object, peeled, date, subject]| Tag {
                name: name.into(),
                commit: if peeled.is_empty() { object } else { peeled }.into(),
                date: date.parse().unwrap_or(0),
                subject: subject.into(),
            })
            .collect())
    }

    fn remotes(&self) -> Result<Vec<Remote>> {
        let names = self.git().text(&["remote"])?;
        names
            .lines()
            .map(|name| Ok(Remote::new(name, &self.git().line(&["remote", "get-url", name])?)))
            .collect()
    }

    fn stashes(&self) -> Result<Vec<Stash>> {
        let output = self.git().text(&["stash", "list", "-z", "--format=%gd%x1f%H%x1f%ct%x1f%gs"])?;
        Ok(output
            .split('\0')
            .filter_map(fields::<4>)
            .map(|[name, hash, date, message]| Stash {
                name: name.into(),
                hash: hash.into(),
                date: date.parse().unwrap_or(0),
                message: message.into(),
            })
            .collect())
    }

    fn history(&self, start: i64) -> Result<Vec<(i64, String)>> {
        if !self.has_commits()? {
            return Ok(Vec::new());
        }
        let since = format!("--max-age={start}");
        let output = self.git().text(&["log", "-z", "--no-show-signature", &since, "--format=%ct%x1f%an"])?;
        Ok(output
            .split('\0')
            .filter_map(fields::<2>)
            .filter_map(|[date, author]| Some((date.parse().ok()?, author.into())))
            .collect())
    }

    fn all_commits(&self, limit: u32) -> Result<Vec<Commit>> {
        let limit = format!("--max-count={limit}");
        let mut args = vec!["--date-order", &limit, "--branches", "--remotes", "--tags"];
        if self.has_commits()? {
            args.push("HEAD");
        }
        self.log(&args)
    }

    fn default_branch(&self) -> Result<Option<String>> {
        let short = |name: String| {
            let short = name.strip_prefix("refs/heads/").or_else(|| name.strip_prefix("refs/remotes/"));
            short.unwrap_or(&name).to_owned()
        };
        Ok(self.default_ref()?.map(short))
    }

    fn last_fetch(&self) -> Result<Option<i64>> {
        // Absent until the first fetch.
        let time = std::fs::metadata(self.fetch_head()?).and_then(|m| m.modified()).ok();
        Ok(time.and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map(|age| age.as_secs() as i64))
    }

    fn commit(&self, revision: &str) -> Result<CommitDetails> {
        let hash = self.resolve(revision)?;
        let commit = self.log(&["--max-count=1", &hash])?.pop();
        let mut commit = commit.ok_or_else(|| Error::RevisionNotFound(revision.into()))?;
        let format = ["log", "--max-count=1", "--no-show-signature", "--format=%ae%x1f%b", &hash];
        let output = self.git().text(&format)?;
        let (email, body) = output.split_once('\x1f').unwrap_or_default();
        commit.hash = hash;
        Ok(CommitDetails {
            email: email.into(),
            body: body.trim().into(),
            diff: self
                .diff(&["show", "--format=", "--root", "--diff-merges=first-parent", &commit.hash], &[])?,
            commit,
        })
    }

    fn compare(&self, base: &str, branch: &str, limit: u32) -> Result<Comparison> {
        let (base, branch) = (self.resolve(base)?, self.resolve(branch)?);
        let limit = format!("--max-count={limit}");
        Ok(Comparison {
            ahead: self.log(&[&limit, &format!("{base}..{branch}")])?,
            behind: self.log(&[&limit, &format!("{branch}..{base}")])?,
            diff: self.diff(&["diff", &format!("{base}...{branch}")], &[])?,
        })
    }

    fn activity(&self, start: i64) -> Result<Vec<Activity>> {
        if !self.has_commits()? {
            return Ok(Vec::new());
        }
        let since = format!("--max-age={start}");
        let args = [
            "log",
            "-z",
            "--no-show-signature",
            "--no-merges",
            "--root",
            "-M",
            "--numstat",
            "--date=format:%w %H",
        ];
        let output = self.git().text(&[&args[..], &[&since, "--format=%x1e%ct%x1f%ad%x1f%an"]].concat())?;
        Ok(output
            .split('\x1e')
            .filter_map(|record| {
                // Git leaves a blank line before the files.
                let (head, files) = record.split_once('\0')?;
                let [date, clock, author] = fields(head)?;
                let (weekday, hour) = clock.split_once(' ')?;
                Some(Activity {
                    author: author.into(),
                    date: date.parse().ok()?,
                    weekday: weekday.parse().ok()?,
                    hour: hour.parse().ok()?,
                    files: parse_numstat(files.trim_start_matches('\n').split('\0')),
                })
            })
            .collect())
    }

    fn count_commits(&self) -> Result<usize> {
        if !self.has_commits()? {
            return Ok(0);
        }
        Ok(self.git().line(&["rev-list", "--count", "HEAD"])?.parse().unwrap_or(0))
    }

    fn files(&self) -> Result<Vec<String>> {
        if !self.has_commits()? {
            return Ok(Vec::new());
        }
        let output = self.git().text(&["ls-tree", "-r", "-z", "--name-only", "HEAD"])?;
        Ok(output.split('\0').filter(|name| !name.is_empty()).map(Into::into).collect())
    }
}

impl StashWriter for GitRepository {
    fn save_stash(&self, message: &str) -> Result<()> {
        let message = format!("--message={message}");
        let args = ["stash", "push", "--quiet", "--include-untracked", &message];
        // Without a message, Git names the stash after the commit it started from.
        let named = message.len() > "--message=".len();
        self.git().bytes(if named { &args } else { &args[..4] }).map(drop)
    }

    fn run_stash(&self, name: &str, action: &StashAction) -> Result<()> {
        let args: &[&str] = match action {
            StashAction::Apply => &["stash", "apply", "--quiet", name],
            StashAction::Pop => &["stash", "pop", "--quiet", name],
            StashAction::Branch(branch) => {
                if !self.git().succeeds(&["check-ref-format", "--branch", branch])? {
                    return Err(Error::InvalidBranchName(branch.clone()));
                }
                &["stash", "branch", branch, name]
            }
            StashAction::Drop => &["stash", "drop", "--quiet", name],
        };
        let conflicted = self.has_conflicts()?;
        match self.git().bytes(args) {
            Err(Error::Git { .. }) if !conflicted && self.has_conflicts()? => Err(Error::StashConflicts),
            result => result.map(drop),
        }
    }
}

impl IndexWriter for GitRepository {
    fn stage(&self, paths: &[&str]) -> Result<()> {
        self.on_paths(&["add", "--all"], paths)
    }

    fn unstage(&self, paths: &[&str]) -> Result<()> {
        // Unlike `restore --staged`, it works before the first commit.
        self.on_paths(&["reset", "--quiet"], paths)
    }
}

impl RemoteFetcher for GitRepository {
    fn fetch(&self) -> Result<()> {
        // Git touches FETCH_HEAD even when it fails, and its date is the one of the last fetch.
        match self.git().bytes(&["fetch", "--all", "--quiet", "--no-write-fetch-head"]) {
            Err(Error::Git { command, message }) => {
                return Err(Error::Git { command, message: hide_credentials(&message) });
            }
            result => drop(result?),
        }
        let file = File::options().create(true).append(true).open(self.fetch_head()?)?;
        Ok(file.set_modified(SystemTime::now())?)
    }
}

#[cfg(test)]
#[path = "../../../tests/support/mod.rs"]
mod support;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spec_0011_ca_05_an_old_git_measures_the_same_distances() {
        let repo = support::Repo::new();
        repo.diverge("a", b"1", Some(b"2"), Some(b"3"));
        repo.write("b", "4");
        repo.commit("mais um");
        let repository = GitRepository { root: repo.root().into() };
        let distances = repository.distances_one_by_one("refs/heads/main").unwrap();
        assert_eq!(distances["refs/heads/feature"], Distance { ahead: 1, behind: 2 });
        assert_eq!(repository.distances("refs/heads/main").unwrap(), distances);
    }

    #[test]
    fn spec_0002_ca_02_upstream_distance_is_parsed() {
        let up = parse_upstream("origin/main", "[ahead 2, behind 3]").unwrap();
        assert_eq!((up.ahead, up.behind, up.gone), (2, 3, false));
        assert!(parse_upstream("origin/x", "[gone]").unwrap().gone);
        assert_eq!(parse_upstream("", ""), None);
    }
}
