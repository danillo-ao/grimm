use super::domain::{MergeDocument, MergeSession, Side, SideCommits, Whitespace};
use crate::{Error, Result};

/// A document as it was read. `revision` must come back with the result (SPEC-0003 CA-06).
#[derive(Debug)]
pub struct OpenDocument {
    pub document: MergeDocument,
    pub revision: String,
    /// The file on disk has no markers left: it was probably resolved in another editor.
    pub resolved_on_disk: bool,
}

pub trait MergeRepository {
    fn session(&self) -> Result<MergeSession>;
    fn open(&self, path: &str, whitespace: Whitespace) -> Result<OpenDocument>;
    /// The commits of each side that changed `path`, newest first.
    fn commits(&self, path: &str) -> Result<SideCommits>;
    /// Puts `content` in the index and on disk, as the resolution of `path`.
    fn write(&self, path: &str, content: &str) -> Result<()>;
    fn take(&self, path: &str, side: Side) -> Result<()>;
    fn disk_has_markers(&self, path: &str) -> Result<bool>;
    fn stage_from_disk(&self, path: &str) -> Result<()>;
    /// Commits or advances the operation. Stopping at new conflicts is not an error.
    fn advance(&self, session: &MergeSession) -> Result<()>;
}

pub struct Merges<R> {
    pub repository: R,
}

impl<R: MergeRepository> Merges<R> {
    pub fn session(&self) -> Result<MergeSession> {
        self.repository.session()
    }

    pub fn open(&self, path: &str, whitespace: Whitespace) -> Result<OpenDocument> {
        self.repository.open(path, whitespace)
    }

    pub fn commits(&self, path: &str) -> Result<SideCommits> {
        self.repository.commits(path)
    }

    pub fn save(&self, path: &str, content: &str, revision: &str) -> Result<()> {
        let current = self.repository.open(path, Whitespace::Keep)?;
        if current.revision != revision {
            return Err(Error::StaleConflict(path.into()));
        }
        self.repository.write(path, &current.document.encode(content))
    }

    pub fn take(&self, path: &str, side: Side) -> Result<()> {
        self.repository.take(path, side)
    }

    pub fn accept_disk(&self, path: &str) -> Result<()> {
        if self.repository.disk_has_markers(path)? {
            return Err(Error::MarkersLeft(path.into()));
        }
        self.repository.stage_from_disk(path)
    }

    /// Returns the session after advancing: a rebase may have stopped at its next conflict.
    pub fn finish(&self) -> Result<MergeSession> {
        let session = self.repository.session()?;
        if !session.files.is_empty() {
            return Err(Error::ConflictsLeft(session.files.len()));
        }
        if session.operation.is_none() {
            return Err(Error::NothingToContinue);
        }
        self.repository.advance(&session)?;
        self.repository.session()
    }
}
