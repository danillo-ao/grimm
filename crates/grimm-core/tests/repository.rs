mod support;

use std::fs::File;
use std::time::{Duration, UNIX_EPOCH};

use grimm_core::Error;
use grimm_core::contexts::repository::application::{
    RepositoryReader, act_on_stash, fetch, insights, move_changes, overview, save_stash, summary, tree,
};
use grimm_core::contexts::repository::domain::{
    ChangeKind, Commit, Diff, Distance, FileStat, Head, StashAction,
};
use grimm_core::contexts::repository::infrastructure::GitRepository;
use support::Repo;

fn reader(repo: &Repo) -> GitRepository {
    GitRepository { root: repo.root().into() }
}

#[test]
fn spec_0002_ca_01_changes_split_index_and_folder_and_keep_names() {
    let repo = Repo::new();
    repo.write("antigo nome.txt", "um conteúdo longo o bastante\npara o Git reconhecer\n");
    repo.write("a.txt", "a\n");
    repo.commit("base");
    repo.git(&["mv", "antigo nome.txt", "ação nova.txt"]);
    repo.write("a.txt", "b\n");
    repo.git(&["add", "a.txt"]);
    repo.write("a.txt", "c\n");
    repo.write("dir/novo.txt", "x");

    let changes = reader(&repo).status().unwrap().changes;
    let find = |path: &str| changes.iter().find(|c| c.path == path).unwrap();
    let both = find("a.txt");
    assert_eq!((both.staged, both.unstaged), (Some(ChangeKind::Modified), Some(ChangeKind::Modified)));
    let renamed = find("ação nova.txt");
    assert_eq!(renamed.staged, Some(ChangeKind::Renamed));
    assert_eq!(renamed.original_path.as_deref(), Some("antigo nome.txt"));
    assert_eq!(find("dir/novo.txt").unstaged, Some(ChangeKind::Untracked));
    assert_eq!(changes.len(), 3);
}

/// Reads one part of a file that changed.
fn part(repo: &Repo, path: &str, staged: bool) -> Diff {
    let changes = reader(repo).status().unwrap().changes;
    let change = changes.iter().find(|c| c.path == path).unwrap();
    reader(repo).change(change, staged).unwrap()
}

#[test]
fn spec_0027_ca_02_only_a_folder_with_nothing_tracked_is_new() {
    let repo = Repo::new();
    assert!(reader(&repo).untracked_folders().unwrap().is_empty());
    repo.write(".gitignore", "*.log\n");
    repo.write("src/a", "1");
    repo.commit("base");
    repo.write("src/b", "2");
    repo.write("src/ação nova/c", "3");
    repo.write("gerado/fundo/d", "4");
    repo.write("gerado/e", "5");
    repo.write("ignorada/f.log", "6");
    assert_eq!(reader(&repo).untracked_folders().unwrap(), ["gerado/", "src/ação nova/"]);
}

#[test]
fn spec_0027_ca_04_each_part_of_a_file_has_its_own_diff() {
    let repo = Repo::new();
    // Before the first commit there is no HEAD to compare with.
    for before in ["", "um\n"] {
        repo.write("a", "dois\n");
        repo.git(&["add", "a"]);
        repo.write("a", "três\n");
        repo.write("outro", format!("{before}x"));
        let (staged, unstaged) = (part(&repo, "a", true), part(&repo, "a", false));
        assert_eq!((staged.files.len(), unstaged.files.len()), (1, 1));
        assert!(staged.patch.contains("+dois\n") && !staged.patch.contains("três"));
        assert!(unstaged.patch.contains("-dois\n+três\n"));
        repo.write("a", "um\n");
        repo.commit("base");
    }
}

#[test]
fn spec_0027_ca_05_every_kind_of_change_has_a_diff() {
    let repo = Repo::new();
    repo.write("velho nome", "um conteúdo longo o bastante\npara o Git reconhecer\n");
    repo.write("some", "x\n");
    repo.commit("base");
    repo.git(&["mv", "velho nome", "ação"]);
    std::fs::remove_file(repo.root().join("some")).unwrap();
    repo.write("-", "traço\n");
    repo.write("pasta/*.txt", "1\n2\n");
    repo.write("bin", [0, 1, 2]);
    repo.write("vazio", "");

    let renamed = part(&repo, "ação", true).files;
    assert_eq!(renamed.len(), 1);
    assert_eq!(
        (renamed[0].0, renamed[0].1.original_path.as_deref()),
        (ChangeKind::Renamed, Some("velho nome"))
    );
    let deleted = part(&repo, "some", false).files;
    assert_eq!((deleted[0].0, deleted[0].1.lines), (ChangeKind::Deleted, Some((0, 1))));
    for (path, lines) in
        [("-", Some((1, 0))), ("pasta/*.txt", Some((2, 0))), ("bin", None), ("vazio", Some((0, 0)))]
    {
        let diff = part(&repo, path, false);
        let stat = FileStat { path: path.into(), original_path: None, lines };
        assert_eq!(diff.files, [(ChangeKind::Untracked, stat)]);
        assert!(diff.patch.starts_with("diff --git "));
    }

    let changes = reader(&repo).status().unwrap().changes;
    let gone = changes.iter().find(|c| c.path == "vazio").unwrap();
    std::fs::remove_file(repo.root().join("vazio")).unwrap();
    assert!(matches!(reader(&repo).change(gone, false), Err(Error::Git { .. })));
}

/// Moves everything that is in the index, or that is not.
fn move_all(repo: &Repo, staged: bool) {
    let changes = reader(repo).status().unwrap().changes;
    move_changes(&reader(repo), &changes, staged).unwrap();
}

#[test]
fn spec_0028_ca_01_every_kind_of_change_goes_in_and_out_of_the_index() {
    let repo = Repo::new();
    repo.write("*.txt", "1\n");
    repo.write("-", "2\n");
    move_all(&repo, false);
    assert_eq!(repo.git(&["status", "--short"]), "A  *.txt\nA  -");
    // There is no HEAD to go back to.
    move_all(&repo, true);
    assert_eq!(repo.git(&["status", "--short"]), "?? *.txt\n?? -");

    repo.write("velho nome", "um conteúdo longo o bastante\npara o Git reconhecer\n");
    repo.commit("base");
    std::fs::rename(repo.root().join("velho nome"), repo.root().join("outro")).unwrap();
    std::fs::remove_file(repo.root().join("-")).unwrap();
    repo.write("*.txt", "3\n");
    move_all(&repo, false);
    let staged = "M  *.txt\nD  -\nR  \"velho nome\" -> outro";
    assert_eq!(repo.git(&["status", "--short"]), staged);
    move_all(&repo, true);
    let left = repo.git(&["status", "--porcelain=v2"]);
    assert!(!left.lines().any(|l| l.starts_with('2')) && repo.git(&["diff", "--cached"]).is_empty());
    assert_eq!((repo.read("*.txt").as_str(), repo.read("outro").lines().count()), ("3\n", 2));
    assert!(!repo.root().join("velho nome").exists() && !repo.root().join("-").exists());
}

#[test]
fn spec_0028_ca_02_a_conflict_and_another_repository_never_enter() {
    let repo = Repo::new();
    repo.merge_conflict("a", b"1", Some(b"2"), Some(b"3"));
    repo.git(&["init", "-q", "dentro"]);
    repo.write("dentro/x", "1");
    repo.write("novo", "1");
    move_all(&repo, false);
    assert_eq!(repo.git(&["status", "--short"]), "UU a\nA  novo\n?? dentro/");
}

#[test]
fn spec_0028_ca_03_a_file_that_changed_since_it_was_seen_stays() {
    let repo = Repo::new();
    repo.write("a", "1");
    repo.write("b", "1");
    repo.commit("base");
    repo.write("a", "2");
    repo.write("b", "2");
    repo.git(&["add", "-A"]);
    let seen = reader(&repo).status().unwrap().changes;
    // Taking it out now would lose what is in the index, and nobody was asked.
    repo.write("a", "3");
    move_changes(&reader(&repo), &seen, true).unwrap();
    assert_eq!(repo.git(&["status", "--short"]), "MM a\n M b");
}

#[test]
fn spec_0028_ca_04_thousands_of_files_go_at_once() {
    let repo = Repo::new();
    // More than the longest command line of Windows and of macOS.
    let folder = "pasta".repeat(40);
    for file in 0..6000 {
        repo.write(&format!("{folder}/{file}"), "");
    }
    move_all(&repo, false);
    let changes = reader(&repo).status().unwrap().changes;
    assert_eq!(changes.iter().filter(|c| c.staged == Some(ChangeKind::Added)).count(), 6000);
}

#[test]
fn spec_0002_ca_02_branches_know_the_current_one_and_the_distance_to_upstream() {
    let (origin, repo) = (Repo::new(), Repo::new());
    origin.write("a", "1");
    origin.commit("um");
    repo.git(&["remote", "add", "origin", origin.root().to_str().unwrap()]);
    repo.git(&["fetch", "-q", "origin"]);
    repo.git(&["checkout", "-q", "-b", "work", "--track", "origin/main"]);
    repo.git(&["remote", "set-head", "origin", "main"]);
    repo.write("b", "2");
    repo.commit("dois");

    let branches = reader(&repo).branches().unwrap();
    assert_eq!(branches.iter().map(|b| &b.name).collect::<Vec<_>>(), ["work", "origin/main"]);
    assert!(branches[0].is_current && branches[1].is_remote);
    let upstream = branches[0].upstream.as_ref().unwrap();
    assert_eq!((upstream.name.as_str(), upstream.ahead, upstream.behind), ("origin/main", 1, 0));
}

#[test]
fn spec_0002_ca_03_and_ca_04_commits_are_newest_first_and_tags_point_at_commits() {
    let repo = Repo::new();
    for message in ["um", "dois", "três"] {
        repo.write("a", message);
        repo.commit(message);
    }
    repo.git(&["tag", "-a", "v1", "-m", "primeira"]);

    let commits = reader(&repo).commits(2).unwrap();
    assert_eq!(commits.iter().map(|c| c.subject.as_str()).collect::<Vec<_>>(), ["três", "dois"]);
    assert_eq!(commits[0].refs, ["HEAD -> main", "tag: v1"]);
    let tags = reader(&repo).tags().unwrap();
    assert_eq!(tags[0].commit, commits[0].hash);
}

#[test]
fn spec_0002_ca_06_stashes_are_newest_first() {
    let repo = Repo::new();
    repo.write("a", "1");
    repo.commit("um");
    for message in ["primeiro", "segundo"] {
        repo.write("a", message);
        repo.git(&["stash", "push", "-q", "-m", message]);
    }
    let stashes = reader(&repo).stashes().unwrap();
    assert_eq!(stashes[0].name, "stash@{0}");
    assert!(stashes[0].message.ends_with("segundo"));
}

#[test]
fn spec_0002_ca_07_a_repository_without_commits_is_listed() {
    let repo = Repo::new();
    let all = overview(&reader(&repo), 10).unwrap();
    assert_eq!(all.status.head, Head::Unborn("main".into()));
    assert!(all.commits.is_empty() && all.branches.is_empty() && all.stashes.is_empty());
}

#[test]
fn spec_0009_ca_05_a_repository_without_commits_has_a_summary() {
    let repo = Repo::new();
    repo.write("a", "1");
    let repository = reader(&repo);
    let summary = summary(&repository, &overview(&repository, 10).unwrap(), i64::from(u32::MAX)).unwrap();
    assert!(summary.weeks.iter().all(|n| *n == 0) && summary.authors.is_empty());
    assert_eq!(summary.changes, [(ChangeKind::Untracked, 1)]);
}

#[test]
fn spec_0009_ca_02_the_summary_counts_every_commit_of_the_period() {
    let repo = Repo::new();
    for message in ["um", "dois", "três"] {
        repo.write("a", message);
        repo.commit(message);
    }
    let repository = reader(&repo);
    let overview = overview(&repository, 1).unwrap();
    let last = overview.commits[0].date;
    let near = summary(&repository, &overview, last + 1).unwrap();
    assert_eq!((near.weeks[11], near.authors), (3, vec![("Ana".into(), 3)]));
    let later = summary(&repository, &overview, last + 365 * 24 * 60 * 60).unwrap();
    assert!(later.authors.is_empty());
}

/// `a` committed as "1", then a stash with "2" in it and an untracked file.
fn stashed() -> Repo {
    let repo = Repo::new();
    repo.write("a", "1\n");
    repo.commit("um");
    repo.write("a", "2\n");
    repo.write("pasta/novo.txt", "novo");
    save_stash(&reader(&repo), "-m com traço").unwrap();
    repo
}

fn names(repo: &Repo) -> Vec<String> {
    reader(repo).stashes().unwrap().into_iter().map(|s| s.message).collect()
}

#[test]
fn spec_0010_ca_01_and_ca_02_a_stash_takes_everything_and_brings_it_back() {
    let repo = stashed();
    let repository = reader(&repo);
    assert!(repository.status().unwrap().changes.is_empty());
    assert!(!repo.root().join("pasta/novo.txt").exists());
    assert_eq!(names(&repo), ["On main: -m com traço"]);

    let hash = repository.stashes().unwrap()[0].hash.clone();
    act_on_stash(&repository, &hash, &StashAction::Apply).unwrap();
    assert_eq!((repo.read("a").as_str(), repo.read("pasta/novo.txt").as_str()), ("2\n", "novo"));
    assert_eq!(names(&repo).len(), 1);

    repo.git(&["checkout", "-q", "a"]);
    std::fs::remove_file(repo.root().join("pasta/novo.txt")).unwrap();
    act_on_stash(&repository, &hash, &StashAction::Pop).unwrap();
    assert_eq!((repo.read("a").as_str(), repo.read("pasta/novo.txt").as_str()), ("2\n", "novo"));
    assert!(names(&repo).is_empty());
}

#[test]
fn spec_0010_ca_03_a_stash_becomes_a_branch() {
    let repo = stashed();
    let repository = reader(&repo);
    let hash = repository.stashes().unwrap()[0].hash.clone();
    for name in ["com espaço", "-f", ""] {
        let result = act_on_stash(&repository, &hash, &StashAction::Branch(name.into()));
        assert!(matches!(result, Err(Error::InvalidBranchName(_))), "{name}");
    }
    assert_eq!((repo.read("a").as_str(), names(&repo).len()), ("1\n", 1));

    act_on_stash(&repository, &hash, &StashAction::Branch("volta".into())).unwrap();
    assert_eq!(repository.status().unwrap().head, Head::Branch("volta".into()));
    assert_eq!((repo.read("a").as_str(), names(&repo).len()), ("2\n", 0));
}

#[test]
fn spec_0010_ca_04_an_action_never_reaches_another_stash() {
    let repo = stashed();
    let repository = reader(&repo);
    let old = repository.stashes().unwrap()[0].hash.clone();
    repo.write("a", "3\n");
    save_stash(&repository, "outro").unwrap();

    act_on_stash(&repository, &old, &StashAction::Drop).unwrap();
    assert_eq!(names(&repo), ["On main: outro"]);
    assert!(matches!(act_on_stash(&repository, &old, &StashAction::Drop), Err(Error::StashNotFound)));
    assert_eq!(names(&repo), ["On main: outro"]);
}

#[test]
fn spec_0010_ca_05_a_conflict_keeps_the_stash() {
    let repo = stashed();
    repo.write("a", "outra\n");
    repo.commit("dois");
    let repository = reader(&repo);
    let hash = repository.stashes().unwrap()[0].hash.clone();
    assert!(matches!(act_on_stash(&repository, &hash, &StashAction::Pop), Err(Error::StashConflicts)));
    assert_eq!(names(&repo).len(), 1);
    let changes = repository.status().unwrap().changes;
    assert!(changes.iter().any(|c| c.path == "a" && c.unstaged == Some(ChangeKind::Conflicted)));
    // A second try is refused by Git, and is not taken for a new conflict.
    assert!(matches!(act_on_stash(&repository, &hash, &StashAction::Pop), Err(Error::Git { .. })));
}

#[test]
fn spec_0010_ca_06_nothing_to_save_is_an_error() {
    let repo = Repo::new();
    repo.write("a", "1");
    repo.commit("um");
    assert!(matches!(save_stash(&reader(&repo), "vazio"), Err(Error::NothingToStash)));
    assert!(names(&repo).is_empty());
}

fn subjects(commits: &[Commit]) -> Vec<&str> {
    commits.iter().map(|c| c.subject.as_str()).collect()
}

/// `main` with "base" and "nosso", and `feature` with "base" and "deles".
fn diverged() -> Repo {
    let repo = Repo::new();
    repo.diverge("a", b"1\n", Some(b"2\n"), Some(b"1\n3\n"));
    repo
}

#[test]
fn spec_0011_ca_01_the_tree_has_every_branch_and_no_stash() {
    let repo = diverged();
    repo.write("a", "guardado");
    repo.git(&["stash", "push", "-q"]);
    repo.git(&["checkout", "-q", "--detach"]);
    repo.write("b", "solto");
    repo.commit("solto");

    let rows = tree(&reader(&repo), 10).unwrap();
    let place = |subject: &str| rows.iter().position(|r| r.commit.subject == subject).unwrap();
    assert_eq!(rows.len(), 4);
    assert!(place("solto") < place("nosso") && place("nosso") < place("base"));
    assert!(place("deles") < place("base"));
    assert_eq!(rows[3].above.len(), 2);
}

#[test]
fn spec_0011_ca_03_the_details_name_every_change() {
    let repo = Repo::new();
    repo.write("velho nome.txt", "um conteúdo longo o bastante\npara o Git reconhecer\n");
    repo.write("some.txt", "x\n");
    repo.commit("base");
    repo.git(&["mv", "velho nome.txt", "ação.txt"]);
    repo.git(&["rm", "-q", "some.txt"]);
    repo.write(":tab\there.txt", "1\n2\n");
    repo.write("bin", [0, 1, 2]);
    repo.commit("Assunto\n\nCorpo com\nduas linhas");

    let details = reader(&repo).commit("main").unwrap();
    assert_eq!(
        (details.commit.subject.as_str(), details.body.as_str()),
        ("Assunto", "Corpo com\nduas linhas")
    );
    assert_eq!((details.commit.hash.len(), details.email.as_str()), (40, "ana@example.com"));
    assert_eq!(details.commit.parents, [repo.git(&["rev-parse", "--short", "HEAD~1"])]);
    let find = |path: &str| details.diff.files.iter().find(|(_, f)| f.path == path).unwrap();
    assert_eq!(details.diff.files.len(), 4);
    assert_eq!(find("ação.txt").0, ChangeKind::Renamed);
    assert_eq!(find("ação.txt").1.original_path.as_deref(), Some("velho nome.txt"));
    assert_eq!((find("some.txt").0, find("some.txt").1.lines), (ChangeKind::Deleted, Some((0, 1))));
    assert_eq!((find(":tab\there.txt").0, find(":tab\there.txt").1.lines), (ChangeKind::Added, Some((2, 0))));
    assert_eq!((find("bin").0, find("bin").1.lines), (ChangeKind::Added, None));
    assert!(details.diff.patch.contains("+2\n"));
}

#[test]
fn spec_0011_ca_04_a_merge_shows_what_it_brought_and_a_first_commit_everything() {
    let repo = Repo::new();
    repo.write("a", "1\n");
    repo.commit("base");
    // The configuration of the person must not change what is read.
    repo.git(&["config", "log.showRoot", "false"]);
    repo.git(&["config", "color.ui", "always"]);
    repo.git(&["checkout", "-q", "-b", "feature"]);
    repo.write("novo", "2\n");
    repo.commit("deles");
    repo.git(&["checkout", "-q", "main"]);
    repo.write("a", "3\n");
    repo.commit("nosso");
    repo.git(&["merge", "-q", "--no-edit", "feature"]);

    let paths = |revision: &str| {
        let diff = reader(&repo).commit(revision).unwrap().diff;
        assert!(diff.patch.starts_with("diff --git"));
        diff.files.into_iter().map(|(_, f)| f.path).collect::<Vec<_>>()
    };
    assert_eq!(paths("HEAD"), ["novo"]);
    assert_eq!(reader(&repo).commit("HEAD").unwrap().commit.parents.len(), 2);
    assert_eq!(paths("HEAD~2"), ["a"]);
}

#[test]
fn spec_0011_ca_05_branches_know_the_distance_to_the_default_one() {
    let repo = diverged();
    let base = |repo: &Repo, name: &str| {
        let branches = reader(repo).branches().unwrap();
        branches.into_iter().find(|b| b.name == name).unwrap().base
    };
    assert_eq!(reader(&repo).default_branch().unwrap().as_deref(), Some("main"));
    assert_eq!(base(&repo, "feature"), Some(Distance { ahead: 1, behind: 1 }));
    assert_eq!(base(&repo, "main"), Some(Distance { ahead: 0, behind: 0 }));

    // What the remote says comes before the usual names.
    let clone = Repo::new();
    clone.git(&["remote", "add", "origin", repo.root().to_str().unwrap()]);
    assert_eq!(reader(&clone).last_fetch().unwrap(), None);
    clone.git(&["fetch", "-q", "origin"]);
    clone.git(&["remote", "set-head", "origin", "feature"]);
    assert!(reader(&clone).last_fetch().unwrap().is_some());
    assert_eq!(reader(&clone).default_branch().unwrap().as_deref(), Some("origin/feature"));
    assert_eq!(base(&clone, "origin/main"), Some(Distance { ahead: 1, behind: 1 }));

    repo.git(&["branch", "-m", "main", "outra"]);
    assert_eq!(reader(&repo).default_branch().unwrap(), None);
    assert_eq!(base(&repo, "outra"), None);
}

#[test]
fn spec_0011_ca_06_a_comparison_splits_the_commits_and_shows_what_the_branch_changed() {
    let repo = diverged();
    let found = reader(&repo).compare("main", "refs/heads/feature", 10).unwrap();
    assert_eq!((subjects(&found.ahead), subjects(&found.behind)), (vec!["deles"], vec!["nosso"]));
    assert!(found.diff.patch.contains("+3") && !found.diff.patch.contains("+2"));
    assert_eq!(found.diff.files[0].1.lines, Some((1, 0)));

    repo.git(&["checkout", "-q", "--orphan", "alheia"]);
    repo.commit("sem ancestral");
    assert!(matches!(reader(&repo).compare("main", "alheia", 10), Err(Error::Git { .. })));
}

#[test]
fn spec_0011_ca_07_a_revision_that_does_not_exist_is_refused() {
    let repo = diverged();
    let output = repo.root().join("saida");
    let option = format!("--output={}", output.display());
    for name in ["nada", "", "--all", "-p", &option, "main:a"] {
        for result in [
            reader(&repo).commit(name).map(drop),
            reader(&repo).compare("main", name, 1).map(drop),
            reader(&repo).compare(name, "main", 1).map(drop),
        ] {
            assert!(matches!(result, Err(Error::RevisionNotFound(_))), "{name}");
        }
    }
    assert!(!output.exists());
}

#[test]
fn spec_0011_ca_08_and_spec_0012_ca_06_a_repository_without_commits_is_empty() {
    let repo = Repo::new();
    assert!(tree(&reader(&repo), 10).unwrap().is_empty());
    let insights = insights(&reader(&repo), i64::from(u32::MAX)).unwrap();
    assert_eq!((insights.commits, insights.tracked), (0, 0));
    assert!(insights.contributors.is_empty() && insights.extensions.is_empty());
}

#[test]
fn spec_0012_ca_03_ca_04_and_ca_05_insights_read_the_history() {
    let repo = diverged();
    repo.git(&["merge", "-q", "-s", "ours", "--no-edit", "feature"]);
    repo.git(&["mv", "a", "b.TXT"]);
    repo.write("bin", [0, 1]);
    repo.git(&["add", "-A"]);
    // A Saturday, late at night, far from here.
    repo.git(&["commit", "-qm", "sábado", "--author=Bia <b@b>", "--date=2026-01-03T23:30:00-0900"]);

    let repository = reader(&repo);
    let last = repository.commits(1).unwrap()[0].date;
    let found = insights(&repository, last + 1).unwrap();
    assert_eq!((found.commits, found.tracked), (5, 2));
    let names: Vec<_> = found.contributors.iter().map(|c| (c.name.as_str(), c.commits, c.added)).collect();
    assert_eq!(names, [("Ana", 3, 3), ("Bia", 1, 0)]);
    assert!(found.hours[6][23] >= 1);
    assert_eq!(found.hours.iter().flatten().sum::<usize>(), 4);
    assert_eq!(found.touched, [("a", 3), ("b.TXT", 1), ("bin", 1)].map(|(f, n)| (f.to_owned(), n)));
    assert_eq!(found.extensions, [("", 1), ("txt", 1)].map(|(e, n)| (e.to_owned(), n)));
}

#[test]
fn spec_0011_ca_11_and_ca_12_a_fetch_only_changes_what_is_known_of_the_remotes() {
    let (origin, repo) = (Repo::new(), Repo::new());
    origin.write("a", "1");
    origin.commit("base");
    assert!(matches!(fetch(&reader(&repo)), Err(Error::NoRemotes)));

    repo.git(&["remote", "add", "origin", origin.root().to_str().unwrap()]);
    fetch(&reader(&repo)).unwrap();
    repo.git(&["checkout", "-q", "-B", "main", "--track", "origin/main"]);
    let behind = || reader(&repo).branches().unwrap()[0].upstream.as_ref().unwrap().behind;
    origin.write("a", "2");
    origin.commit("novo");
    assert_eq!(behind(), 0);
    let head = repo.git(&["rev-parse", "main"]);

    // As if the fetch before had been long ago.
    let long_ago = UNIX_EPOCH + Duration::from_secs(1_000);
    let date = File::options().append(true).open(repo.root().join(".git/FETCH_HEAD")).unwrap();
    date.set_modified(long_ago).unwrap();
    fetch(&reader(&repo)).unwrap();
    assert_eq!((behind(), repo.git(&["rev-parse", "main"]), repo.read("a")), (1, head, "1".into()));
    assert!(reader(&repo).last_fetch().unwrap() > Some(1_000));

    date.set_modified(long_ago).unwrap();
    // Nothing listens there.
    repo.git(&["remote", "set-url", "origin", "https://ana:segredo@127.0.0.1:9/loja.git"]);
    let message = fetch(&reader(&repo)).unwrap_err().to_string();
    assert!(message.contains("127.0.0.1") && !message.contains("segredo"), "{message}");
    assert_eq!(reader(&repo).last_fetch().unwrap(), Some(1_000));
}
