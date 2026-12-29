use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::{Error, Result};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Project {
    pub name: String,
    pub root: PathBuf,
}

impl Project {
    pub fn at(root: PathBuf) -> Self {
        let name = root.file_name().unwrap_or(root.as_os_str()).to_string_lossy().into_owned();
        Self { name, root }
    }
}

/// Invariants: roots are unique, and the active root is always one of the projects.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Workspace {
    projects: Vec<Project>,
    active: Option<PathBuf>,
}

impl Workspace {
    /// Rebuilds a stored workspace, dropping whatever breaks the invariants.
    pub fn restore(projects: Vec<Project>, active: Option<PathBuf>) -> Self {
        let mut workspace = Self::default();
        for project in projects {
            workspace.open(project);
        }
        workspace.active = active.filter(|root| workspace.projects.iter().any(|p| &p.root == root));
        workspace
    }

    pub fn projects(&self) -> &[Project] {
        &self.projects
    }

    pub fn active(&self) -> Option<&Project> {
        let root = self.active.as_ref()?;
        self.projects.iter().find(|p| &p.root == root)
    }

    pub fn open(&mut self, project: Project) {
        self.active = Some(project.root.clone());
        if !self.projects.iter().any(|p| p.root == project.root) {
            self.projects.push(project);
        }
    }

    pub fn activate(&mut self, selector: &str) -> Result<()> {
        self.active = Some(self.find(selector)?.root.clone());
        Ok(())
    }

    pub fn close(&mut self, selector: &str) -> Result<()> {
        let root = self.find(selector)?.root.clone();
        self.projects.retain(|p| p.root != root);
        self.active.take_if(|active| *active == root);
        Ok(())
    }

    /// Finds a project by its root or, when unambiguous, by its name.
    pub fn find(&self, selector: &str) -> Result<&Project> {
        if let Some(project) = self.projects.iter().find(|p| p.root == Path::new(selector)) {
            return Ok(project);
        }
        let mut named = self.projects.iter().filter(|p| p.name == selector);
        match (named.next(), named.next()) {
            (Some(project), None) => Ok(project),
            (Some(_), Some(_)) => Err(Error::AmbiguousProject(selector.into())),
            (None, _) => Err(Error::ProjectNotFound(selector.into())),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn workspace(roots: &[&str]) -> Workspace {
        let mut w = Workspace::default();
        for root in roots {
            w.open(Project::at(root.into()));
        }
        w
    }

    #[test]
    fn spec_0001_ca_02_reopening_activates_without_duplicating() {
        let mut w = workspace(&["/a", "/b"]);
        w.open(Project::at("/a".into()));
        assert_eq!(w.projects().len(), 2);
        assert_eq!(w.active().unwrap().name, "a");
    }

    #[test]
    fn spec_0001_ca_04_selecting_leaves_exactly_one_active() {
        let mut w = workspace(&["/a", "/b"]);
        w.activate("a").unwrap();
        assert_eq!(w.active().unwrap().root, Path::new("/a"));
        assert!(w.activate("missing").is_err());
        assert_eq!(w.active().unwrap().root, Path::new("/a"));
    }

    #[test]
    fn spec_0001_ca_05_closing_the_active_project_leaves_none_active() {
        let mut w = workspace(&["/a", "/b"]);
        w.close("a").unwrap();
        assert_eq!(w.active().unwrap().name, "b");
        w.close("b").unwrap();
        assert_eq!(w.active(), None);
    }

    #[test]
    fn spec_0001_ca_06_ambiguous_names_need_the_folder() {
        let mut w = workspace(&["/x/app", "/y/app"]);
        assert!(matches!(w.activate("app"), Err(Error::AmbiguousProject(_))));
        w.activate("/x/app").unwrap();
        assert_eq!(w.active().unwrap().root, Path::new("/x/app"));
    }

    #[test]
    fn restoring_drops_an_active_root_that_is_not_listed() {
        let w = Workspace::restore(vec![Project::at("/a".into())], Some("/gone".into()));
        assert_eq!(w.active(), None);
    }
}
