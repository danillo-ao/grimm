use std::path::PathBuf;

use super::application::RepositoryReader;
use super::domain::{Branch, ChangeKind, Commit, FileChange, Head, Remote, Stash, Status, Tag, Upstream};
use crate::Result;
use crate::git::{Git, fields};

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

    fn branches(&self) -> Result<Vec<Branch>> {
        let format = "--format=%(HEAD)%1f%(refname)%1f%(symref)%1f%(upstream:short)%1f%(upstream:track)\
                      %1f%(objectname:short)%1f%(committerdate:unix)%1f%(subject)";
        let args = ["for-each-ref", "--sort=-committerdate", format, "refs/heads", "refs/remotes"];
        let output = self.git().text(&args)?;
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
        let limit = format!("--max-count={limit}");
        let format = "--format=%h%x1f%an%x1f%ct%x1f%D%x1f%s";
        let output = self.git().text(&["log", "-z", "--no-show-signature", &limit, format])?;
        Ok(output
            .split('\0')
            .filter_map(fields::<5>)
            .map(|[hash, author, date, refs, subject]| Commit {
                hash: hash.into(),
                author: author.into(),
                date: date.parse().unwrap_or(0),
                refs: refs.split(", ").filter(|r| !r.is_empty()).map(Into::into).collect(),
                subject: subject.into(),
            })
            .collect())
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
        let output = self.git().text(&["stash", "list", "-z", "--format=%gd%x1f%ct%x1f%gs"])?;
        Ok(output
            .split('\0')
            .filter_map(fields::<3>)
            .map(|[name, date, message]| Stash {
                name: name.into(),
                date: date.parse().unwrap_or(0),
                message: message.into(),
            })
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spec_0002_ca_02_upstream_distance_is_parsed() {
        let up = parse_upstream("origin/main", "[ahead 2, behind 3]").unwrap();
        assert_eq!((up.ahead, up.behind, up.gone), (2, 3, false));
        assert!(parse_upstream("origin/x", "[gone]").unwrap().gone);
        assert_eq!(parse_upstream("", ""), None);
    }
}
