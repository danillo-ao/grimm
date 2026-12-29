use std::io::Write;
use std::process::{Command, Output, Stdio};

#[path = "../../../crates/grimm-core/tests/support/mod.rs"]
mod support;

use support::Repo;
use tempfile::TempDir;

struct Grimm {
    config: TempDir,
}

impl Grimm {
    fn run(&self, args: &[&str], input: &str) -> Output {
        let mut child = Command::new(env!("CARGO_BIN_EXE_grimm"))
            .args(args)
            .env("GRIMM_CONFIG_DIR", self.config.path())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        // A command that does not read its input may already be gone.
        let _ = child.stdin.take().unwrap().write_all(input.as_bytes());
        child.wait_with_output().unwrap()
    }

    fn ok(&self, args: &[&str]) -> String {
        let out = self.run(args, "");
        assert!(out.status.success(), "{args:?}: {}", String::from_utf8_lossy(&out.stderr));
        String::from_utf8(out.stdout).unwrap()
    }
}

#[test]
fn a_whole_merge_from_open_to_continue() {
    let (grimm, repo) = (Grimm { config: TempDir::new().unwrap() }, Repo::new());
    let missing = grimm.run(&["status"], "");
    assert!(!missing.status.success());
    assert!(String::from_utf8_lossy(&missing.stderr).contains("nenhum projeto ativo"));

    repo.merge_conflict("a.txt", b"1\n2\n3\n4\n5\n", Some(b"1\nN\n3\n4\n5\n"), Some(b"1\nD\n3\n4\nfim\n"));
    grimm.ok(&["open", repo.root().to_str().unwrap()]);
    assert!(grimm.ok(&["projects"]).starts_with("* "));
    assert!(grimm.ok(&["branches"]).contains("* main"));
    assert!(grimm.ok(&["conflicts"]).contains("main (nosso) e feature (deles)"));
    assert!(!grimm.run(&["continue"], "").status.success());

    // Giving up halfway writes nothing.
    assert!(!grimm.run(&["resolve", "a.txt"], "x\n").status.success());
    assert!(repo.read("a.txt").contains("<<<<<<<"));

    assert!(grimm.run(&["resolve", "a.txt"], "a\n").status.success());
    assert_eq!(repo.read("a.txt"), "1\nN\nD\n3\n4\nfim\n");
    assert_eq!(grimm.ok(&["continue"]), "Concluído.\n");
    assert!(grimm.ok(&["commits", "-n", "1"]).contains("Merge branch 'feature'"));
}
