use std::path::{Path, PathBuf};

use super::domain::{Project, Workspace};
use crate::{Error, Result};

pub trait WorkspaceStore {
    fn load(&self) -> Result<Workspace>;
    /// Loads, changes and saves under a lock; nothing is saved when `change` fails.
    fn update(&self, change: &mut dyn FnMut(&mut Workspace) -> Result<()>) -> Result<Workspace>;
}

pub trait RepositoryLocator {
    /// Root of the repository that contains `path`.
    fn root_of(&self, path: &Path) -> Result<PathBuf>;
}

pub struct Workspaces<S, L> {
    pub store: S,
    pub locator: L,
}

impl<S: WorkspaceStore, L: RepositoryLocator> Workspaces<S, L> {
    pub fn list(&self) -> Result<Workspace> {
        self.store.load()
    }

    pub fn open(&self, path: &Path) -> Result<Workspace> {
        let root = self.locator.root_of(path)?;
        self.store.update(&mut |w| {
            w.open(Project::at(root.clone()));
            Ok(())
        })
    }

    pub fn activate(&self, selector: &str) -> Result<Workspace> {
        self.store.update(&mut |w| w.activate(&self.resolve(w, selector)))
    }

    pub fn close(&self, selector: &str) -> Result<Workspace> {
        self.store.update(&mut |w| w.close(&self.resolve(w, selector)))
    }

    pub fn active(&self) -> Result<Project> {
        self.list()?.active().cloned().ok_or(Error::NoActiveProject)
    }

    /// Guards a caller that read `root` earlier against acting on a project that is no longer active.
    pub fn require_active(&self, root: &Path) -> Result<Project> {
        let active = self.active()?;
        if active.root == root { Ok(active) } else { Err(Error::ActiveProjectChanged) }
    }

    /// Lets a selector be any folder inside a project, such as `.`.
    fn resolve(&self, workspace: &Workspace, selector: &str) -> String {
        match workspace.find(selector) {
            Err(Error::ProjectNotFound(_)) => self
                .locator
                .root_of(Path::new(selector))
                .map_or(selector.to_owned(), |root| root.to_string_lossy().into_owned()),
            _ => selector.to_owned(),
        }
    }
}
