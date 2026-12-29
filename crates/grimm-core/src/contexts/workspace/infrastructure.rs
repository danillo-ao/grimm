use std::fs::{self, File};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::application::{RepositoryLocator, WorkspaceStore, Workspaces};
use super::domain::{Project, Workspace};
use crate::git::Git;
use crate::{Error, Result, config};

#[derive(Default, Serialize, Deserialize)]
struct StoredWorkspace {
    projects: Vec<Project>,
    active: Option<PathBuf>,
}

pub struct JsonWorkspaceStore {
    pub dir: PathBuf,
}

impl JsonWorkspaceStore {
    fn file(&self) -> PathBuf {
        self.dir.join("workspace.json")
    }
}

impl WorkspaceStore for JsonWorkspaceStore {
    fn load(&self) -> Result<Workspace> {
        let file = self.file();
        let stored: StoredWorkspace =
            config::read(&file, |reason| Error::CorruptWorkspace { path: file.clone(), reason })?;
        Ok(Workspace::restore(stored.projects, stored.active))
    }

    fn update(&self, change: &mut dyn FnMut(&mut Workspace) -> Result<()>) -> Result<Workspace> {
        fs::create_dir_all(&self.dir)?;
        let lock = File::create(self.dir.join("workspace.lock"))?;
        lock.lock()?;
        let mut workspace = self.load()?;
        change(&mut workspace)?;
        let stored = StoredWorkspace {
            projects: workspace.projects().to_vec(),
            active: workspace.active().map(|p| p.root.clone()),
        };
        config::write(&self.file(), &stored)?;
        Ok(workspace)
    }
}

pub struct GitLocator;

impl RepositoryLocator for GitLocator {
    fn root_of(&self, path: &Path) -> Result<PathBuf> {
        match (Git { root: path }).line(&["rev-parse", "--show-toplevel"]) {
            Ok(root) => Ok(root.into()),
            // Other reasons, such as `safe.directory`, need Git's own explanation.
            Err(Error::Git { message, .. })
                if message.contains("not a git repository") || message.contains("cannot change to") =>
            {
                Err(Error::NotARepository(path.into()))
            }
            Err(e) => Err(e),
        }
    }
}

/// The workspace shared by the CLI and the desktop app.
pub fn user_workspaces() -> Result<Workspaces<JsonWorkspaceStore, GitLocator>> {
    Ok(Workspaces { store: JsonWorkspaceStore { dir: config::dir()? }, locator: GitLocator })
}
