use std::fs::{self, File};
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::application::{RepositoryLocator, WorkspaceStore, Workspaces};
use super::domain::{Project, Workspace};
use crate::git::Git;
use crate::{Error, Result};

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
        let bytes = match fs::read(self.file()) {
            Ok(bytes) => bytes,
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Workspace::default()),
            Err(e) => return Err(e.into()),
        };
        let stored: StoredWorkspace = serde_json::from_slice(&bytes)
            .map_err(|e| Error::CorruptWorkspace { path: self.file(), reason: e.to_string() })?;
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
        let mut temp = tempfile::NamedTempFile::new_in(&self.dir)?;
        temp.write_all(&serde_json::to_vec_pretty(&stored).map_err(std::io::Error::from)?)?;
        temp.persist(self.file()).map_err(|e| e.error)?;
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
    let dir = std::env::var_os("GRIMM_CONFIG_DIR")
        .map(PathBuf::from)
        .or_else(|| dirs::config_dir().map(|d| d.join("grimm")))
        .ok_or_else(|| std::io::Error::new(ErrorKind::NotFound, "pasta de configuração não encontrada"))?;
    Ok(Workspaces { store: JsonWorkspaceStore { dir }, locator: GitLocator })
}
