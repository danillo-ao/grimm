mod support;

use grimm_core::contexts::repository::application::{RepositoryReader, overview};
use grimm_core::contexts::repository::domain::{ChangeKind, Head};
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
