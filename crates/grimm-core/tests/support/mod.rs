use std::fs;
use std::path::Path;
use std::process::Command;

use tempfile::TempDir;

/// A real repository in a temporary folder, isolated from the developer's Git configuration.
pub struct Repo {
    pub dir: TempDir,
}

#[allow(dead_code)]
impl Repo {
    pub fn new() -> Self {
        let repo = Self { dir: TempDir::new().unwrap() };
        repo.git(&["init", "-q", "-b", "main"]);
        for (key, value) in [
            ("user.name", "Ana"),
            ("user.email", "ana@example.com"),
            ("commit.gpgsign", "false"),
            ("tag.gpgsign", "false"),
            ("core.autocrlf", "false"),
            ("core.hooksPath", "none"),
        ] {
            repo.git(&["config", key, value]);
        }
        repo
    }

    pub fn root(&self) -> &Path {
        self.dir.path()
    }

    pub fn try_git(&self, args: &[&str]) -> (bool, String) {
        let out = Command::new("git").arg("-C").arg(self.root()).args(args).output().unwrap();
        (out.status.success(), String::from_utf8_lossy(&out.stdout).trim_end().to_owned())
    }

    pub fn git(&self, args: &[&str]) -> String {
        let (ok, out) = self.try_git(args);
        assert!(ok, "git {args:?} failed");
        out
    }

    pub fn write(&self, path: &str, content: impl AsRef<[u8]>) {
        let file = self.root().join(path);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, content).unwrap();
    }

    pub fn read(&self, path: &str) -> String {
        fs::read_to_string(self.root().join(path)).unwrap()
    }

    pub fn commit(&self, message: &str) {
        self.git(&["add", "-A"]);
        self.git(&["commit", "-q", "-m", message]);
    }

    /// `main` and `feature` diverge on `path`, starting from `base`. `None` deletes the file.
    pub fn diverge(&self, path: &str, base: &[u8], ours: Option<&[u8]>, theirs: Option<&[u8]>) {
        let set = |content: Option<&[u8]>, message: &str| {
            match content {
                Some(bytes) => self.write(path, bytes),
                None => fs::remove_file(self.root().join(path)).unwrap(),
            }
            self.commit(message);
        };
        self.write(path, base);
        self.commit("base");
        self.git(&["checkout", "-q", "-b", "feature"]);
        set(theirs, "deles");
        self.git(&["checkout", "-q", "main"]);
        set(ours, "nosso");
    }

    pub fn merge_conflict(&self, path: &str, base: &[u8], ours: Option<&[u8]>, theirs: Option<&[u8]>) {
        self.diverge(path, base, ours, theirs);
        assert!(!self.try_git(&["merge", "feature"]).0, "the merge should conflict");
    }
}
