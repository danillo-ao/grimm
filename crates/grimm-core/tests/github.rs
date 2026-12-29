//! Over a `gh` of our own, so that no real account is touched.
#![cfg(unix)]

use std::cell::RefCell;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use grimm_core::Error;
use grimm_core::contexts::github::application::Accounts;
use grimm_core::contexts::github::domain::Account;
use grimm_core::contexts::github::infrastructure::GhCli;
use tempfile::TempDir;

fn gh(dir: &TempDir, script: &str) -> GhCli {
    let program = dir.path().join("gh");
    fs::write(&program, format!("#!/bin/sh\n{script}\n")).unwrap();
    fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
    GhCli { program: program.into() }
}

#[test]
fn spec_0013_ca_09_the_active_account_is_the_connected_one() {
    let dir = TempDir::new().unwrap();
    let answer = |json: &str| gh(&dir, &format!("echo '{json}'")).current().unwrap();
    assert_eq!(answer(r#"{"hosts":{}}"#), None);
    let hosts = r#"{"hosts":{"github.com":[
        {"state":"success","active":false,"login":"outra"},
        {"state":"STATE","active":true,"login":"ana"}]}}"#;
    let ana = |confirmed| Some(Account { login: "ana".into(), confirmed });
    assert_eq!(answer(&hosts.replace("STATE", "success")), ana(true));
    assert_eq!(answer(&hosts.replace("STATE", "timeout")), ana(false));
}

#[test]
fn spec_0013_ca_09_connecting_shows_the_code_and_waits() {
    let dir = TempDir::new().unwrap();
    let code = RefCell::new(String::new());
    let connect = |script: &str| {
        let show = |c: &str| code.replace(c.into());
        gh(&dir, script).connect(&|c| drop(show(c)), &AtomicBool::new(false))
    };
    connect("echo '! One-time code (1A2B-C3D4) copied' >&2; sleep 0.2").unwrap();
    assert_eq!(*code.borrow(), "1A2B-C3D4");
    let refused = connect("echo 'code: 1A2B-C3D4' >&2; echo 'expired' >&2; exit 1");
    assert!(matches!(refused, Err(Error::Gh(message)) if message == "expired"));
}

#[test]
fn spec_0013_ca_09_cancelling_ends_the_request() {
    let dir = TempDir::new().unwrap();
    let (cancelled, start) = (AtomicBool::new(false), Instant::now());
    let gh = gh(&dir, "echo 'code: 1A2B-C3D4' >&2; exec sleep 30");
    gh.connect(&|_| cancelled.store(true, Ordering::Relaxed), &cancelled).unwrap();
    assert!(start.elapsed() < Duration::from_secs(10));
}

#[test]
fn problems_with_gh_say_what_to_do() {
    let dir = TempDir::new().unwrap();
    let missing = GhCli { program: dir.path().join("nada").into() };
    assert!(matches!(missing.current(), Err(Error::GhMissing)));
    let old = gh(&dir, "echo 'unknown flag: --json' >&2; exit 1");
    assert!(matches!(old.current(), Err(Error::GhOutdated)));
}

#[test]
fn spec_0016_ca_01_the_login_is_known_without_the_network() {
    let dir = TempDir::new().unwrap();
    let only = r#"[ "$*" = "config get user --host github.com" ] || exit 9; "#;
    assert_eq!(gh(&dir, &format!("{only}echo ana")).login().unwrap().as_deref(), Some("ana"));
    let none = "echo 'could not find key \"user\"' >&2; exit 1";
    assert_eq!(gh(&dir, none).login().unwrap(), None);
}

fn answering(dir: &TempDir, json: &str, status: i32) -> GhCli {
    let answer = dir.path().join("profile.json");
    fs::write(&answer, json).unwrap();
    gh(dir, &format!("cat '{}'; echo 'gh: recusado' >&2; exit {status}", answer.display()))
}

#[test]
fn spec_0016_ca_03_and_ca_06_the_kinds_add_up_and_what_was_refused_is_left_out() {
    let dir = TempDir::new().unwrap();
    // `gh` fails when an organization refuses its part, and still writes the answer.
    let profile = answering(&dir, include_str!("support/profile.json"), 1).profile("ana").unwrap();
    let found = &profile.contributions;
    let kinds = found.commits + found.pull_requests + found.reviews + found.issues + found.repositories;
    assert_eq!((found.total, kinds + found.private, found.private), (20, 20, 10));
    assert_eq!(found.weeks.iter().flatten().map(|d| d.count).sum::<u64>(), found.total);
    let days: Vec<_> = found.weeks.iter().flatten().map(|d| (d.weekday, d.level)).collect();
    assert_eq!(days, [(1, 1), (2, 0), (3, 0), (4, 2), (5, 0), (6, 4), (0, 2)]);
    assert_eq!(found.by_repository, [("ana/loja".to_owned(), 4)]);
    let names: Vec<_> = profile.showcase.iter().map(|r| r.name.as_str()).collect();
    assert_eq!(names, ["ana/loja", "ana/frete"]);
    assert_eq!((profile.bio.as_str(), profile.company.as_str()), ("Lojas e fretes", ""));
    assert_eq!((profile.since.as_str(), profile.repositories), ("2016", 1032));
}

#[test]
fn spec_0016_ca_05_a_failure_says_why() {
    let dir = TempDir::new().unwrap();
    for (json, status) in [("", 1), (r#"{"data":{"user":null}}"#, 1)] {
        let refused = answering(&dir, json, status).profile("ana");
        assert!(matches!(refused, Err(Error::Gh(message)) if message == "recusado"));
    }
}
