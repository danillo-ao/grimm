mod support;

use grimm_core::Error;
use grimm_core::contexts::merge::application::Merges;
use grimm_core::contexts::merge::domain::{Obstacle, OperationKind, Side, SideState, Whitespace};
use grimm_core::contexts::merge::infrastructure::GitMergeRepository;
use support::Repo;

fn merges(repo: &Repo) -> Merges<GitMergeRepository> {
    Merges { repository: GitMergeRepository { root: repo.root().into() } }
}

fn text_conflict() -> Repo {
    let repo = Repo::new();
    repo.merge_conflict("src/a b.txt", b"1\n2\n3\n", Some(b"1\nnosso\n3\n"), Some(b"1\ndeles\n3\n"));
    repo
}

#[test]
fn spec_0003_ca_03_and_ca_05_modify_against_delete() {
    for (side, survives) in [(Side::Ours, false), (Side::Theirs, true)] {
        let repo = Repo::new();
        repo.merge_conflict("a.txt", b"1\n", None, Some(b"2\n"));
        let files = merges(&repo).session().unwrap().files;
        assert_eq!((files[0].ours, files[0].theirs), (SideState::Deleted, SideState::Modified));
        assert_eq!(files[0].obstacle, Some(Obstacle::MissingSide));

        merges(&repo).take("a.txt", side).unwrap();
        assert!(merges(&repo).session().unwrap().files.is_empty());
        assert_eq!(repo.root().join("a.txt").exists(), survives);
        assert_eq!(repo.git(&["ls-files"]), if survives { "a.txt" } else { "" });
    }
}

#[test]
fn spec_0003_ca_04_saving_resolves_in_the_index_and_on_disk() {
    let repo = text_conflict();
    let open = merges(&repo).open("src/a b.txt", Whitespace::Keep).unwrap();
    assert!(!open.resolved_on_disk);
    merges(&repo).save("src/a b.txt", "1\nos dois\n3\n", &open.revision).unwrap();
    assert!(merges(&repo).session().unwrap().files.is_empty());
    assert_eq!(repo.read("src/a b.txt"), "1\nos dois\n3\n");
    assert_eq!(repo.git(&["show", ":src/a b.txt"]), "1\nos dois\n3");
    assert_eq!(repo.git(&["diff", "--name-only"]), "");
}

#[test]
fn spec_0003_ca_06_a_file_changed_since_it_was_read_is_never_overwritten() {
    let repo = text_conflict();
    let open = merges(&repo).open("src/a b.txt", Whitespace::Keep).unwrap();
    repo.write("src/a b.txt", "editado em outro lugar\n");
    let result = merges(&repo).save("src/a b.txt", "x\n", &open.revision);
    assert!(matches!(result, Err(Error::StaleConflict(_))));
    assert_eq!(repo.read("src/a b.txt"), "editado em outro lugar\n");
    assert_eq!(merges(&repo).session().unwrap().files.len(), 1);
}

#[test]
fn spec_0003_ca_07_crlf_survives_with_and_without_autocrlf() {
    for autocrlf in ["false", "true"] {
        let repo = Repo::new();
        repo.git(&["config", "core.autocrlf", autocrlf]);
        repo.merge_conflict("a.txt", b"1\r\n2\r\n", Some(b"1\r\nn\r\n"), Some(b"1\r\nd\r\n"));
        let open = merges(&repo).open("a.txt", Whitespace::Keep).unwrap();
        assert_eq!(open.document.ours, "1\nn\n");
        merges(&repo).save("a.txt", "1\nfim\n", &open.revision).unwrap();
        assert_eq!(repo.read("a.txt"), "1\r\nfim\r\n", "autocrlf={autocrlf}");
        assert_eq!(repo.git(&["diff", "--name-only"]), "");
    }
}

#[test]
fn spec_0003_ca_08_binary_files_only_accept_a_side() {
    let repo = Repo::new();
    repo.merge_conflict("logo.png", b"\x00base", Some(b"\x00nosso"), Some(b"\x00deles"));
    assert!(matches!(merges(&repo).open("logo.png", Whitespace::Keep), Err(Error::NotMergeable(_))));
    merges(&repo).take("logo.png", Side::Theirs).unwrap();
    assert_eq!(repo.read("logo.png"), "\0deles");
}

#[test]
fn spec_0023_ca_04_only_text_is_offered_to_the_editor() {
    let repo = Repo::new();
    // Base, ours and theirs. The editor reads the three.
    let files: [(&str, [&[u8]; 3]); 6] = [
        ("base.bin", [b"\x00base", b"nosso\n", b"deles\n"]),
        ("latin1.txt", [b"base\n", b"nosso\n", b"pre\xe7o\n"]),
        ("logo.png", [b"\x00base", b"\x00nosso", b"\x00deles"]),
        ("preço.txt", ["ação\n".as_bytes(), "opção\n".as_bytes(), "seção\n\n".as_bytes()]),
        ("texto.txt", [b"base\n", b"nosso\n", b"deles\n"]),
        ("vazio.txt", [b"base\n", b"", b"deles\n"]),
    ];
    let commit = |version: usize| {
        files.iter().for_each(|(path, versions)| repo.write(path, versions[version]));
        repo.commit("versão");
    };
    commit(0);
    repo.git(&["checkout", "-qb", "feature"]);
    commit(2);
    repo.git(&["checkout", "-q", "main"]);
    commit(1);
    assert!(!repo.try_git(&["merge", "feature"]).0);

    let listed = merges(&repo).session().unwrap().files;
    let found: Vec<_> = listed.iter().map(|file| (file.path.as_str(), file.obstacle)).collect();
    let expected = [
        ("base.bin", Some(Obstacle::Binary)),
        ("latin1.txt", Some(Obstacle::NotUtf8)),
        ("logo.png", Some(Obstacle::Binary)),
        ("preço.txt", None),
        ("texto.txt", None),
        ("vazio.txt", None),
    ];
    assert_eq!(found, expected);
    for (path, obstacle) in expected {
        assert_eq!(merges(&repo).open(path, Whitespace::Keep).is_ok(), obstacle.is_none(), "{path}");
    }

    // What the app suggests: merged elsewhere, the file is taken as it is, in its own encoding.
    assert!(matches!(merges(&repo).accept_disk("latin1.txt"), Err(Error::MarkersLeft(_))));
    repo.write("latin1.txt", b"nosso pre\xe7o\n");
    merges(&repo).accept_disk("latin1.txt").unwrap();
    assert_eq!(std::fs::read(repo.root().join("latin1.txt")).unwrap(), b"nosso pre\xe7o\n");
    assert!(merges(&repo).session().unwrap().files.iter().all(|file| file.path != "latin1.txt"));
}

#[test]
fn spec_0023_ca_05_links_and_submodules_say_what_they_are() {
    let repo = Repo::new();
    repo.write("a.txt", "a\n");
    repo.commit("base");
    let commit = repo.git(&["rev-parse", "HEAD"]);
    let blobs = ["1", "2", "3"].map(|text| {
        repo.write("blob", text);
        repo.git(&["hash-object", "-w", "blob"])
    });
    // Only the index matters, and Windows may not allow links.
    for (path, mode, hashes) in
        [("atual", "120000", blobs), ("modulo", "160000", [commit.clone(), "1".repeat(40), "2".repeat(40)])]
    {
        let stages: String =
            (1..).zip(hashes).map(|(stage, hash)| format!("{mode} {hash} {stage}\t{path}\n")).collect();
        repo.write("stages", stages);
        let input = std::fs::File::open(repo.root().join("stages")).unwrap();
        let mut git = std::process::Command::new("git");
        git.arg("-C").arg(repo.root()).args(["update-index", "--index-info"]).stdin(input);
        assert!(git.status().unwrap().success());
    }
    let listed = merges(&repo).session().unwrap().files;
    let found: Vec<_> = listed.iter().map(|file| (file.path.as_str(), file.obstacle)).collect();
    assert_eq!(found, [("atual", Some(Obstacle::Symlink)), ("modulo", Some(Obstacle::Submodule))]);
}

#[test]
fn spec_0003_ca_09_finishing_needs_every_conflict_resolved() {
    let repo = text_conflict();
    let app = merges(&repo);
    let session = app.session().unwrap();
    assert_eq!(session.operation, Some(OperationKind::Merge));
    assert_eq!((session.ours_label.as_str(), session.theirs_label.as_str()), ("main", "feature"));
    assert!(matches!(app.finish(), Err(Error::ConflictsLeft(1))));

    app.take("src/a b.txt", Side::Ours).unwrap();
    assert_eq!(app.finish().unwrap().operation, None);
    assert_eq!(repo.git(&["log", "-1", "--format=%s"]), "Merge branch 'feature'");
    assert!(matches!(app.finish(), Err(Error::NothingToContinue)));
}

#[test]
fn spec_0003_ca_10_a_rebase_names_the_target_and_the_moving_branch() {
    let repo = Repo::new();
    repo.diverge("a.txt", b"1\n", Some(b"main\n"), Some(b"feature 1\n"));
    repo.git(&["checkout", "-q", "feature"]);
    repo.write("a.txt", "feature 2\n");
    repo.commit("deles 2");
    assert!(!repo.try_git(&["rebase", "main"]).0);

    let app = merges(&repo);
    let session = app.session().unwrap();
    assert_eq!(session.operation, Some(OperationKind::Rebase));
    assert_eq!((session.ours_label.as_str(), session.theirs_label.as_str()), ("main", "feature"));
    assert_eq!(app.open("a.txt", Whitespace::Keep).unwrap().document.ours, "main\n");

    // The second commit conflicts too: finishing stops there instead of failing.
    let open = app.open("a.txt", Whitespace::Keep).unwrap();
    app.save("a.txt", "juntos\n", &open.revision).unwrap();
    assert_eq!(app.finish().unwrap().files.len(), 1);
    app.take("a.txt", Side::Theirs).unwrap();
    assert_eq!(app.finish().unwrap().operation, None);
    assert_eq!(repo.read("a.txt"), "feature 2\n");
}

#[test]
fn spec_0003_ca_11_the_file_on_disk_is_accepted_once_it_has_no_markers() {
    let repo = text_conflict();
    let app = merges(&repo);
    assert!(matches!(app.accept_disk("src/a b.txt"), Err(Error::MarkersLeft(_))));
    repo.write("src/a b.txt", "à mão\n");
    assert!(app.open("src/a b.txt", Whitespace::Keep).unwrap().resolved_on_disk);
    app.accept_disk("src/a b.txt").unwrap();
    assert_eq!(repo.git(&["show", ":src/a b.txt"]), "à mão");
    assert!(matches!(app.accept_disk("src/a b.txt"), Err(Error::NotConflicted(_))));
}

#[test]
fn spec_0007_ca_08_details_list_the_commits_of_each_side_that_changed_the_file() {
    let repo = Repo::new();
    repo.diverge("a.txt", b"1\n", Some(b"main\n"), Some(b"feature 1\n"));
    repo.write("b.txt", "x\n");
    repo.commit("nosso em outro arquivo");
    repo.git(&["checkout", "-q", "feature"]);
    repo.write("a.txt", "feature 2\n");
    repo.commit("deles 2");
    let app = merges(&repo);
    let subjects = || {
        let commits = app.commits("a.txt").unwrap();
        [commits.ours, commits.theirs].map(|side| side.into_iter().map(|c| c.subject).collect::<Vec<_>>())
    };
    assert_eq!(subjects(), [[""; 0]; 2]);

    assert!(!repo.try_git(&["merge", "main"]).0);
    assert_eq!(subjects(), [vec!["deles 2", "deles"], vec!["nosso"]]);

    repo.git(&["merge", "--abort"]);
    assert!(!repo.try_git(&["rebase", "main"]).0);
    assert_eq!(subjects(), [["nosso"], ["deles"]]);
}
