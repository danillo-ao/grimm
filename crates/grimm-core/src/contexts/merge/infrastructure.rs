use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use super::application::{MergeRepository, OpenDocument};
use super::domain::{
    ConflictedFile, MergeDocument, MergeSession, Obstacle, OperationKind, Side, SideCommit, SideCommits,
    SideState, Whitespace, has_conflict_markers,
};
use crate::git::{Git, fields};
use crate::{Error, Result};

pub struct GitMergeRepository {
    pub root: PathBuf,
}

#[derive(Clone, PartialEq, Eq)]
struct Blob {
    mode: String,
    hash: String,
}

impl Blob {
    fn is_regular_file(&self) -> bool {
        self.mode.starts_with("100")
    }
}

/// Index stages 1, 2 and 3 of an unmerged path.
#[derive(Default)]
struct Stages {
    base: Option<Blob>,
    ours: Option<Blob>,
    theirs: Option<Blob>,
}

impl Stages {
    fn blobs(&self) -> impl Iterator<Item = &Blob> {
        [&self.base, &self.ours, &self.theirs].into_iter().flatten()
    }

    /// Both sides, when each one is a regular file.
    fn texts(&self) -> Option<(&Blob, &Blob)> {
        self.ours
            .as_ref()
            .zip(self.theirs.as_ref())
            .filter(|(o, t)| o.is_regular_file() && t.is_regular_file())
    }

    /// What the kind of each side already rules out, before any content is read.
    fn obstacle(&self) -> Option<Obstacle> {
        let (Some(ours), Some(theirs)) = (&self.ours, &self.theirs) else {
            return Some(Obstacle::MissingSide);
        };
        let other = [ours, theirs].into_iter().find(|blob| !blob.is_regular_file())?;
        Some(if other.mode == "160000" { Obstacle::Submodule } else { Obstacle::Symlink })
    }

    /// The side that changed the mode wins.
    fn merged_mode<'a>(&'a self, ours: &'a Blob, theirs: &'a Blob) -> &'a str {
        match &self.base {
            Some(base) if base.mode == ours.mode => &theirs.mode,
            _ => &ours.mode,
        }
    }
}

/// Parses `git ls-files --unmerged -z`: `<mode> <hash> <stage>\t<path>`.
fn parse_unmerged(output: &str) -> BTreeMap<String, Stages> {
    let mut files: BTreeMap<String, Stages> = BTreeMap::new();
    for record in output.split('\0') {
        let Some((meta, path)) = record.split_once('\t') else { continue };
        let mut meta = meta.split(' ').map(str::to_owned);
        let (Some(mode), Some(hash), Some(stage)) = (meta.next(), meta.next(), meta.next()) else { continue };
        let stages = files.entry(path.to_owned()).or_default();
        let slot = match stage.as_str() {
            "1" => &mut stages.base,
            "2" => &mut stages.ours,
            _ => &mut stages.theirs,
        };
        *slot = Some(Blob { mode, hash });
    }
    files
}

/// What the editor can open: UTF-8 without a null byte.
fn as_text(bytes: &[u8]) -> std::result::Result<&str, Obstacle> {
    if bytes.contains(&0) {
        return Err(Obstacle::Binary);
    }
    std::str::from_utf8(bytes).map_err(|_| Obstacle::NotUtf8)
}

/// The hashes whose content is not text, from `git cat-file --batch`: `<hash> <type> <size>\n<content>\n`.
fn parse_unreadable(mut output: &[u8]) -> HashMap<String, Obstacle> {
    let mut unreadable = HashMap::new();
    while let Some(end) = output.iter().position(|byte| *byte == b'\n') {
        let header = String::from_utf8_lossy(&output[..end]).into_owned();
        output = &output[end + 1..];
        // A missing object has no size and no content. Opening the file says what Git thinks of it.
        let mut header = header.split(' ');
        let (Some(hash), Some(size)) = (header.next(), header.nth(1).and_then(|size| size.parse().ok()))
        else {
            continue;
        };
        let Some((content, rest)) = output.split_at_checked(size) else { break };
        if let Err(obstacle) = as_text(content) {
            unreadable.insert(hash.to_owned(), obstacle);
        }
        output = rest.get(1..).unwrap_or_default();
    }
    unreadable
}

impl GitMergeRepository {
    fn git(&self) -> Git<'_> {
        Git { root: &self.root }
    }

    fn unmerged(&self) -> Result<BTreeMap<String, Stages>> {
        Ok(parse_unmerged(&self.git().text(&["ls-files", "--unmerged", "-z"])?))
    }

    fn stages(&self, path: &str) -> Result<Stages> {
        self.unmerged()?.remove(path).ok_or_else(|| Error::NotConflicted(path.into()))
    }

    fn blob_text(&self, blob: Option<&Blob>, path: &str) -> Result<String> {
        let Some(blob) = blob else { return Ok(String::new()) };
        let bytes = self.git().bytes(&["cat-file", "blob", &blob.hash])?;
        as_text(&bytes).map(str::to_owned).map_err(|_| Error::NotMergeable(path.into()))
    }

    /// The versions the editor would refuse, by hash, among files that are regular on both sides. Read in
    /// one go: a merge can stop at hundreds of files.
    fn unreadable<'a>(&self, files: impl Iterator<Item = &'a Stages>) -> Result<HashMap<String, Obstacle>> {
        let hashes: String = files
            .filter(|s| s.obstacle().is_none())
            .flat_map(Stages::blobs)
            .map(|b| format!("{}\n", b.hash))
            .collect();
        if hashes.is_empty() {
            return Ok(HashMap::new());
        }
        let output = self.git().bytes_with_input(&["cat-file", "--batch", "--buffer"], hashes.as_bytes())?;
        Ok(parse_unreadable(&output))
    }

    fn on_disk(&self, path: &str) -> Result<Option<Vec<u8>>> {
        match fs::read(self.root.join(path)) {
            Ok(bytes) => Ok(Some(bytes)),
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e.into()),
        }
    }

    fn log(&self, args: &[&str]) -> Result<Vec<SideCommit>> {
        let format = ["log", "-z", "--no-show-signature", "--format=%h%x1f%an%x1f%ct%x1f%s"];
        let output = self.git().text(&[&format, args].concat())?;
        Ok(output
            .split('\0')
            .filter_map(fields::<4>)
            .map(|[hash, author, date, subject]| SideCommit {
                hash: hash.into(),
                author: author.into(),
                date: date.parse().unwrap_or(0),
                subject: subject.into(),
            })
            .collect())
    }

    fn stage(&self, mode: &str, hash: &str, path: &str) -> Result<()> {
        let info = format!("{mode},{hash},{path}");
        self.git().bytes(&["update-index", "--add", "--cacheinfo", &info])?;
        self.git().bytes(&["checkout-index", "--force", "--", path])?;
        Ok(())
    }

    /// A branch that points at `commit`, else its short hash.
    fn name_of(&self, commit: &str) -> Result<String> {
        let points_at = format!("--points-at={commit}");
        let args = [
            "for-each-ref",
            "--count=1",
            "--format=%(refname:short)",
            &points_at,
            "refs/heads",
            "refs/remotes",
        ];
        let name = self.git().line(&args)?;
        if name.is_empty() { self.git().line(&["rev-parse", "--short", commit]) } else { Ok(name) }
    }

    fn head_name(&self) -> Result<String> {
        let branch = self.git().line(&["branch", "--show-current"])?;
        if branch.is_empty() { self.name_of("HEAD") } else { Ok(branch) }
    }

    fn operation(&self) -> Result<(Option<OperationKind>, String, String)> {
        let dir = self.git().git_dir()?;
        let read = |file: &Path| fs::read_to_string(dir.join(file)).map(|s| s.trim().to_owned()).ok();
        for state in ["rebase-merge", "rebase-apply"].map(Path::new) {
            if let (Some(onto), Some(head)) = (read(&state.join("onto")), read(&state.join("head-name"))) {
                let theirs = head.strip_prefix("refs/heads/").unwrap_or(&head).to_owned();
                return Ok((Some(OperationKind::Rebase), self.name_of(&onto)?, theirs));
            }
        }
        for (file, kind) in [
            ("MERGE_HEAD", OperationKind::Merge),
            ("CHERRY_PICK_HEAD", OperationKind::CherryPick),
            ("REVERT_HEAD", OperationKind::Revert),
        ] {
            // An octopus merge lists one head per line; Git only leaves conflicts for the last.
            if let Some(commit) = read(Path::new(file)).as_deref().and_then(|s| s.lines().last()) {
                return Ok((Some(kind), self.head_name()?, self.name_of(commit)?));
            }
        }
        Ok((None, self.head_name()?, "alterações aplicadas".into()))
    }
}

impl MergeRepository for GitMergeRepository {
    fn session(&self) -> Result<MergeSession> {
        let (operation, ours_label, theirs_label) = self.operation()?;
        let unmerged = self.unmerged()?;
        let unreadable = self.unreadable(unmerged.values())?;
        let files = unmerged
            .into_iter()
            .map(|(path, stages)| ConflictedFile {
                path,
                ours: SideState::from_stages(stages.base.is_some(), stages.ours.is_some()),
                theirs: SideState::from_stages(stages.base.is_some(), stages.theirs.is_some()),
                obstacle: stages
                    .obstacle()
                    .or_else(|| stages.blobs().find_map(|b| unreadable.get(&b.hash).copied())),
            })
            .collect();
        Ok(MergeSession { operation, ours_label, theirs_label, files })
    }

    fn open(&self, path: &str, whitespace: Whitespace) -> Result<OpenDocument> {
        let stages = self.stages(path)?;
        let (ours, theirs) = stages.texts().ok_or_else(|| Error::NotMergeable(path.into()))?;
        let document = MergeDocument::new(
            &self.blob_text(stages.base.as_ref(), path)?,
            &self.blob_text(Some(ours), path)?,
            &self.blob_text(Some(theirs), path)?,
            whitespace,
        );
        let disk = self.on_disk(path)?;
        let disk_hash = match &disk {
            Some(bytes) => self.git().with_input(&["hash-object", "--stdin"], bytes)?,
            None => String::new(),
        };
        let base_hash = stages.base.as_ref().map_or("", |b| &b.hash);
        Ok(OpenDocument {
            document,
            revision: [base_hash, &ours.hash, &theirs.hash, &disk_hash].join(":"),
            resolved_on_disk: disk.is_some_and(|bytes| !has_conflict_markers(&bytes)),
        })
    }

    fn commits(&self, path: &str) -> Result<SideCommits> {
        let (operation, ..) = self.operation()?;
        let incoming = match operation {
            Some(OperationKind::Merge) => "MERGE_HEAD",
            Some(OperationKind::Rebase) => "REBASE_HEAD",
            Some(OperationKind::CherryPick) => "CHERRY_PICK_HEAD",
            Some(OperationKind::Revert) => "REVERT_HEAD",
            None => return Ok(SideCommits { ours: Vec::new(), theirs: Vec::new() }),
        };
        let theirs = match operation {
            Some(OperationKind::Merge) => self.log(&["HEAD..MERGE_HEAD", "--", path])?,
            // The other operations bring in one commit at a time.
            _ => self.log(&["--no-walk", incoming, "--"])?,
        };
        Ok(SideCommits { ours: self.log(&[&format!("{incoming}..HEAD"), "--", path])?, theirs })
    }

    fn write(&self, path: &str, content: &str) -> Result<()> {
        let stages = self.stages(path)?;
        let (ours, theirs) = stages.texts().ok_or_else(|| Error::NotMergeable(path.into()))?;
        let path_filter = format!("--path={path}");
        let hash =
            self.git().with_input(&["hash-object", "-w", "--stdin", &path_filter], content.as_bytes())?;
        self.stage(stages.merged_mode(ours, theirs), &hash, path)
    }

    fn take(&self, path: &str, side: Side) -> Result<()> {
        let stages = self.stages(path)?;
        let blob = match side {
            Side::Ours => stages.ours,
            Side::Theirs => stages.theirs,
        };
        match blob {
            Some(blob) => self.stage(&blob.mode, &blob.hash, path),
            None => self.git().bytes(&["rm", "--force", "--quiet", "--", path]).map(drop),
        }
    }

    fn disk_has_markers(&self, path: &str) -> Result<bool> {
        self.stages(path)?;
        Ok(self.on_disk(path)?.is_some_and(|bytes| has_conflict_markers(&bytes)))
    }

    fn stage_from_disk(&self, path: &str) -> Result<()> {
        // `--all` also records a file deleted on disk.
        self.git().bytes(&["add", "--all", "--", path]).map(drop)
    }

    fn advance(&self, session: &MergeSession) -> Result<()> {
        let Some(kind) = session.operation else { return Err(Error::NothingToContinue) };
        match self.git().bytes(&[kind.git_command(), "--continue"]) {
            Err(Error::Git { .. }) if !self.unmerged()?.is_empty() => Ok(()),
            result => result.map(drop),
        }
    }
}
