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

#[test]
fn spec_0010_ca_08_stashes_are_named_by_number_or_by_reference() {
    let (grimm, repo) = (Grimm { config: TempDir::new().unwrap() }, Repo::new());
    repo.write("a", "1");
    repo.commit("um");
    grimm.ok(&["open", repo.root().to_str().unwrap()]);
    for (content, message) in [("2", "primeiro"), ("3", "segundo")] {
        repo.write("a", content);
        assert!(grimm.ok(&["stash", "save", "-m", message]).contains(message));
    }
    assert_eq!(repo.read("a"), "1");
    let missing = grimm.run(&["stash", "drop", "7"], "");
    assert!(!missing.status.success());
    assert!(String::from_utf8_lossy(&missing.stderr).contains("não existe mais"));
    assert!(!grimm.run(&["stash", "drop"], "").status.success());

    assert!(!grimm.ok(&["stash", "drop", "stash@{0}"]).contains("segundo"));
    assert_eq!(grimm.ok(&["stash", "pop", "0"]), "Nenhum stash.\n");
    assert_eq!(repo.read("a"), "2");
}

#[test]
fn spec_0011_the_tree_the_details_and_the_distances_are_printed() {
    let (grimm, repo) = (Grimm { config: TempDir::new().unwrap() }, Repo::new());
    repo.diverge("a", b"1\n", Some(b"2\n"), Some(b"1\n3\n"));
    repo.git(&["merge", "-q", "-s", "ours", "--no-edit", "feature"]);
    repo.write("a", "4\n");
    repo.commit("depois");
    repo.git(&["branch", "-q", "nova", "feature"]);
    repo.git(&["branch", "-q", "--set-upstream-to=main", "nova"]);
    repo.git(&["checkout", "-q", "nova"]);
    grimm.ok(&["open", repo.root().to_str().unwrap()]);

    let tree = grimm.ok(&["tree"]);
    let lanes: Vec<_> = tree.lines().map(|l| l.split("  ").next().unwrap().trim_end()).collect();
    assert_eq!((lanes[0], lanes[1], lanes[4]), ("●", "●─┐", "●─┘"), "{tree}");
    let sides = [lanes[2], lanes[3]];
    assert!(sides == ["● │", "│ ●"] || sides == ["│ ●", "● │"], "{tree}");

    assert!(grimm.ok(&["status"]).contains("main: 3 atrás"));
    let branches = grimm.ok(&["branches"]);
    assert!(branches.contains("integrada, 3 atrás") && branches.contains("padrão"), "{branches}");
    let shown = grimm.ok(&["show", "feature"]);
    assert!(shown.contains("Autor  Ana <ana@example.com>") && shown.contains("+1"), "{shown}");
    let compared = grimm.ok(&["compare", "main", "feature"]);
    assert!(compared.contains("Só em main: 3") && compared.contains("Só em feature: 0"), "{compared}");
    assert!(grimm.ok(&["compare", "nova"]).contains("Só em main: 3"));
    assert!(grimm.ok(&["insights"]).starts_with("2 commits e 1 arquivos no HEAD"));
    assert!(!grimm.run(&["fetch"], "").status.success());
    repo.git(&["remote", "add", "origin", repo.root().to_str().unwrap()]);
    assert!(grimm.ok(&["fetch"]).contains("última busca em"));
    let missing = grimm.run(&["show", "nada"], "");
    assert!(String::from_utf8_lossy(&missing.stderr).contains("não é um commit nem uma branch"));
}
