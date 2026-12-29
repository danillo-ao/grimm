#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Head {
    Branch(String),
    Detached(String),
    Unborn(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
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

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileChange {
    pub path: String,
    pub original_path: Option<String>,
    pub staged: Option<ChangeKind>,
    pub unstaged: Option<ChangeKind>,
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

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Branch {
    pub name: String,
    pub is_current: bool,
    pub is_remote: bool,
    pub upstream: Option<Upstream>,
    pub hash: String,
    pub subject: String,
    /// Unix seconds, like every date in this module.
    pub date: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Commit {
    pub hash: String,
    pub author: String,
    pub date: i64,
    pub refs: Vec<String>,
    pub subject: String,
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
    pub name: String,
    pub date: i64,
    pub message: String,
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

#[cfg(test)]
mod tests {
    use super::*;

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
