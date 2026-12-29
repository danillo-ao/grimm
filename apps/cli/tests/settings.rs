use std::io::Write;
use std::process::{Command, Output, Stdio};

#[path = "../../../crates/grimm-core/tests/support/releases.rs"]
mod releases;
#[path = "../../../crates/grimm-core/tests/support/mod.rs"]
mod support;

use releases::Releases;
use support::Repo;
use tempfile::TempDir;

fn run(config: &TempDir, releases: &str, args: &[&str], input: &str) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_grimm"))
        .args(args)
        .env("GRIMM_CONFIG_DIR", config.path())
        .env("GRIMM_RELEASES_URL", releases)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    // A command that does not read its input may already be gone.
    let _ = child.stdin.take().unwrap().write_all(input.as_bytes());
    child.wait_with_output().unwrap()
}

fn ok(config: &TempDir, args: &[&str]) -> String {
    let out = run(config, "", args, "");
    assert!(out.status.success(), "{args:?}: {}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8(out.stdout).unwrap()
}

#[test]
fn spec_0013_ca_08_the_settings_change_what_the_commands_do() {
    let (config, repo) = (TempDir::new().unwrap(), Repo::new());
    // Theirs only changes the indentation of a line that ours changes too.
    repo.merge_conflict("a.txt", b"1\nx\n3\n", Some(b"1\ny\n3\n"), Some(b"1\n  x\n3\n"));
    ok(&config, &["open", repo.root().to_str().unwrap()]);
    let commits = |args: &[&str]| ok(&config, &[&["commits"], args].concat()).lines().count();
    assert_eq!(commits(&[]), 2);
    assert_eq!(ok(&config, &["config"]), "commits     50\nwhitespace  keep\n");
    assert_eq!(
        ok(&config, &["config", "--commits", "1", "--whitespace", "trim"]),
        "commits     1\nwhitespace  trim\n"
    );
    assert_eq!((commits(&[]), commits(&["-n", "2"])), (1, 2));
    for refused in [["--commits", "0"], ["--whitespace", "talvez"]] {
        assert!(!run(&config, "", &["config", refused[0], refused[1]], "").status.success());
    }

    // Without spacing at the ends, only ours changed the line: there is nothing to ask.
    let resolved = run(&config, "", &["resolve", "a.txt"], "");
    assert!(resolved.status.success(), "{}", String::from_utf8_lossy(&resolved.stderr));
    assert_eq!(repo.read("a.txt"), "1\ny\n3\n");
}

#[test]
fn spec_0013_ca_03_update_tells_what_there_is() {
    let config = TempDir::new().unwrap();
    let update = |tag| run(&config, &Releases::serve(tag, None).url, &["update"], "");
    let news = String::from_utf8(update(Some("v99.0.0")).stdout).unwrap();
    assert!(news.contains("Versão 99.0.0 disponível") && news.contains("/releases/tag/v99.0.0"), "{news}");
    assert!(String::from_utf8(update(Some("v0.0.1")).stdout).unwrap().contains("é a versão mais recente"));
    let none = update(None);
    assert!(!none.status.success());
    assert!(String::from_utf8_lossy(&none.stderr).contains("nenhuma versão do Grimm foi publicada"));
}
