//! The listings as the person reads them (SPEC-0014, SPEC-0017, SPEC-0018 and SPEC-0023).

use eframe::egui::{Key, Modifiers, Shape, vec2};
use egui_kittest::kittest::Queryable;

use super::{Fixture, Window, click, git, has, merged, press, wait, window};
use crate::sections::short_date;
use crate::tokens::{ALERT, MODIFIED, SPACE_4, SPACE_6};

#[test]
fn spec_0014_ca_03_only_the_pill_of_a_tag_has_the_icon() {
    let fixture = Fixture::new();
    let root = merged(&fixture);
    git(&root, &["tag", "v0.1.7"]);
    let mut window = window();
    wait(&mut window, |w| has(w, "Commits 5"));
    for section in ["Commits 5", "Árvore"] {
        click(&mut window, section);
        wait(&mut window, |w| has(w, "v0.1.7"));
        // `main`, `feature` and `origin/main` are there too, without it.
        assert!(has(&window, "origin/main") && has(&window, "feature"), "{section}");
        assert_eq!(window.get_all_by_label("Tag").count(), 1, "{section}");
    }
}

#[test]
fn spec_0014_ca_04_the_upstream_is_short_only_when_it_has_the_name_of_the_branch() {
    let fixture = Fixture::new();
    let root = merged(&fixture);
    git(&root, &["branch", "-q", "--set-upstream-to=origin/main", "feature"]);
    let mut window = window();
    wait(&mut window, |w| has(w, "Branches 3"));
    click(&mut window, "Branches 3");
    assert!(window.query_by_label("1 à frente de origin").is_some());
    assert!(window.query_by_label("2 atrás de origin/main").is_some());
}

#[test]
fn spec_0014_ca_07_an_hour_writes_its_number_only_under_the_pointer() {
    let fixture = Fixture::new();
    merged(&fixture);
    let mut window = window();
    wait(&mut window, |w| has(w, "Commits 5"));
    click(&mut window, "Análises");
    wait(&mut window, |w| has(w, "h: "));
    let cell = window.query_all_by_label_contains("h: ").next().unwrap().rect();
    let written = |window: &Window| {
        let shapes = window.output().shapes.iter();
        shapes.filter(|s| matches!(&s.shape, Shape::Text(t) if cell.contains(t.pos))).count()
    };
    assert_eq!(written(&window), 0);
    window.hover_at(cell.center());
    window.run_steps(2);
    assert_eq!(written(&window), 1);
}

#[test]
fn spec_0019_ca_03_the_title_is_the_section_and_the_switcher_has_the_project() {
    let fixture = Fixture::new();
    merged(&fixture);
    let mut window = window();
    wait(&mut window, |w| has(w, "Commits 5"));
    for section in ["Resumo", "Árvore"] {
        assert_eq!(window.get_all_by_label(section).count(), 1);
        click(&mut window, section);
        // In the side and on the page.
        assert_eq!(window.get_all_by_label(section).count(), 2);
        assert!(has(&window, "Trocar de projeto: loja"));
        assert!(window.query_by_label("loja").is_none());
    }
}

#[test]
fn spec_0017_ca_01_the_commit_and_the_date_are_under_the_name() {
    let fixture = Fixture::new();
    let root = merged(&fixture);
    git(&root, &["tag", "-a", "v1.0.0", "-m", "Primeira estável"]);
    let mut window = window();
    wait(&mut window, |w| has(w, "Tags 1"));
    click(&mut window, "Tags 1");
    let hash = git(&root, &["rev-parse", "--short", "HEAD"]);
    let [name, message, mark, hash] =
        ["v1.0.0", "Primeira estável", "Commit", hash.trim()].map(|label| window.get_by_label(label).rect());
    let date = git(&root, &["for-each-ref", "--format=%(creatordate:unix)", "refs/tags"]);
    let date = window.get_by_label(&short_date(date.trim().parse().unwrap())).rect();
    assert!((name.center().y - message.center().y).abs() < 1.0 && name.right() < message.left());
    assert!(name.bottom() <= hash.top() && (name.left() - mark.left()).abs() < 1.0);
    assert!((hash.center().y - date.center().y).abs() < 1.5 && hash.right() < date.left());
}

#[test]
fn spec_0017_ca_02_long_texts_stay_inside_the_box() {
    let fixture = Fixture::new();
    let root = merged(&fixture);
    let (name, message) = ("v1-".to_owned() + &"n".repeat(200), "mensagem ".repeat(40));
    git(&root, &["tag", "-a", &name, "-m", &message]);
    let mut window = window();
    // The smallest window.
    window.set_size(vec2(960.0, 600.0));
    wait(&mut window, |w| has(w, "Tags 1"));
    click(&mut window, "Tags 1");
    let [name, message, view] =
        ["v1-nnn", "mensagem mensagem", "Ver o commit"].map(|l| window.get_by_label_contains(l).rect());
    assert!(name.right() < message.left() && message.right() <= view.left(), "{name} {message} {view}");
    assert!(view.right() <= 960.0 - SPACE_6);
}

#[test]
fn spec_0017_ca_03_the_filter_finds_a_tag_and_its_button_opens_the_commit() {
    let fixture = Fixture::new();
    let root = merged(&fixture);
    git(&root, &["tag", "-a", "v2", "-m", "Atual"]);
    git(&root, &["tag", "-a", "v1", "-m", "Antiga", "HEAD~1"]);
    let mut window = window();
    wait(&mut window, |w| has(w, "Tags 2"));
    click(&mut window, "Tags 2");
    for wanted in ["v1", "antiga"] {
        window.get_by_label("Buscar em tags").focus();
        press(&mut window, Modifiers::COMMAND, Key::A);
        window.get_by_label("Buscar em tags").type_text(wanted);
        window.run_steps(3);
        assert!(window.query_by_label("v1").is_some() && window.query_by_label("v2").is_none(), "{wanted}");
    }
    let hash = git(&root, &["rev-parse", "--short", "HEAD~1"]);
    click(&mut window, &format!("Ver o commit {}", hash.trim()));
    let subject = git(&root, &["log", "-1", "--format=%s", "HEAD~1"]);
    wait(&mut window, |w| has(w, "Fechar") && has(w, subject.trim()));
}

#[test]
fn spec_0018_ca_02_the_views_count_what_the_filter_found() {
    let fixture = Fixture::new();
    let root = merged(&fixture);
    git(&root, &["branch", "frete"]);
    let mut window = window();
    wait(&mut window, |w| has(w, "Branches 4"));
    click(&mut window, "Branches 4");
    for label in ["Todas 4", "Ativas 2", "Antigas 0", "Remotas 1"] {
        assert!(window.query_by_label(label).is_some(), "{label}");
    }
    click(&mut window, "Antigas 0");
    assert!(has(&window, "Nenhuma branch local parada"));
    window.get_by_label("Buscar em branches").focus();
    window.get_by_label("Buscar em branches").type_text("frete");
    window.run_steps(3);
    assert!(has(&window, "Nada corresponde a “frete” em Antigas."));
    for label in ["Todas 1", "Ativas 1", "Remotas 0"] {
        assert!(window.query_by_label(label).is_some(), "{label}");
    }
    click(&mut window, "Ativas 1");
    assert!(window.query_by_label("frete").is_some() && window.query_by_label("feature").is_none());
}

#[test]
fn spec_0018_ca_03_a_long_branch_stays_inside_the_box() {
    let fixture = Fixture::new();
    let root = merged(&fixture);
    let name = "feat/".to_owned() + &"n".repeat(150);
    git(&root, &["checkout", "-qb", &name]);
    git(&root, &["commit", "-q", "--allow-empty", "-m", &"assunto ".repeat(40)]);
    let hash = git(&root, &["rev-parse", "--short", "HEAD"]);
    let mut window = window();
    // The smallest window.
    window.set_size(vec2(960.0, 600.0));
    wait(&mut window, |w| has(w, "Branches 4"));
    click(&mut window, "Branches 4");
    // The top of the page has the name of the current branch too.
    let row = |w: &Window, label: &str| w.query_all_by_label_contains(label).last().unwrap().rect();
    let compare = window.query_all_by_label_contains("Comparar feat").next().unwrap().rect();
    let views = window.get_by_label("Todas 4").rect();
    let named = window.query_all_by_label_contains("feat/nnn").map(|n| n.rect());
    let mut named = named.filter(|r| r.top() > 100.0 && r.right() < compare.left());
    let named = named.next_back().unwrap();
    let [mark, hash, subject, gap] =
        ["atual", hash.trim(), "assunto assunto", "2 à frente"].map(|label| row(&window, label));
    assert!(views.bottom() < window.get_by_label("Acompanha").rect().top());
    assert!(named.bottom() <= hash.top() && (named.left() - hash.left()).abs() < 1.0);
    assert!(named.right() < mark.left() && mark.right() < gap.left(), "{named} {mark} {gap}");
    assert!(hash.right() < subject.left() && subject.right() < gap.left(), "{hash} {subject} {gap}");
    assert!(gap.right() < compare.left() && compare.right() <= 960.0 - SPACE_6);
}

/// A merge with a file for the editor and one that a side deleted, both under `folder`.
fn undecided(fixture: &Fixture, folder: &str, branch: &str) {
    let root = fixture.repository("loja");
    let (edited, deleted) = (root.join(folder).join("carrinho.ts"), root.join(folder).join("cupom.ts"));
    std::fs::create_dir_all(root.join(folder)).unwrap();
    let commit = |text: &str| {
        std::fs::write(&edited, text).unwrap();
        git(&root, &["add", "-A"]);
        git(&root, &["commit", "-qm", text]);
    };
    std::fs::write(&deleted, "base").unwrap();
    commit("base");
    git(&root, &["checkout", "-qb", branch]);
    std::fs::write(&deleted, "deles").unwrap();
    commit("deles");
    git(&root, &["checkout", "-q", "main"]);
    std::fs::remove_file(&deleted).unwrap();
    commit("nosso");
    git(&root, &["merge", branch]);
}

#[test]
fn spec_0023_ca_02_a_long_path_keeps_the_name_and_stays_inside_the_box() {
    let fixture = Fixture::new();
    undecided(&fixture, &["pasta"; 20].join("/"), &format!("feature/{}", "n".repeat(100)));
    let mut window = window();
    // The smallest window.
    window.set_size(vec2(960.0, 600.0));
    wait(&mut window, |w| has(w, "Resolver no editor"));
    let [head, ours, theirs, path, resolve] =
        ["Resolver no editor", "Nosso: main", "Deles: feature", "pasta/carrinho.ts", "Resolver"].map(
            |label| {
                let all = window.query_all_by_label_contains(label).map(|n| n.rect());
                all.reduce(|a, b| if label == "Resolver" { b } else { a }).unwrap()
            },
        );
    let take = window.get_all_by_label("Aceitar nosso").next().unwrap().rect();
    let deles = window.get_all_by_label("Aceitar deles").next().unwrap().rect();
    assert!(head.right() < ours.left() && ours.right() < theirs.left(), "{head} {ours} {theirs}");
    assert!(theirs.right() < resolve.left() && path.right() < ours.left(), "{theirs} {resolve} {path}");
    assert!(head.bottom() < path.top() && (head.left() - path.left()).abs() < 1.0);
    assert!(resolve.right() < take.left() && deles.right() <= 960.0 - SPACE_6 - SPACE_4);
}

#[test]
fn spec_0023_ca_03_a_side_is_in_one_column_and_asks_about_itself() {
    let fixture = Fixture::new();
    undecided(&fixture, "src", "feature");
    let mut window = window();
    wait(&mut window, |w| has(w, "Escolher um lado"));
    for (label, question) in
        [("Aceitar nosso", "Excluir o arquivo?"), ("Aceitar deles", "Aceitar tudo de feature?")]
    {
        let places: Vec<_> = window.get_all_by_label(label).map(|n| n.rect()).collect();
        assert!(places.len() == 2 && places[0].x_range() == places[1].x_range(), "{places:?}");
        // The last one is the file that only a side has.
        window.get_all_by_label(label).last().unwrap().click();
        window.run_steps(3);
        assert!(has(&window, question) && has(&window, "src/cupom.ts"));
        click(&mut window, "Voltar");
    }
}

#[test]
fn spec_0023_ca_05_the_reason_takes_the_place_of_the_button() {
    let fixture = Fixture::new();
    let root = fixture.repository("loja");
    let commit = |version: &str| {
        std::fs::write(root.join("logo.png"), format!("\0{version}")).unwrap();
        std::fs::write(root.join("latin1.txt"), [version.as_bytes(), b"\xe7\n"].concat()).unwrap();
        std::fs::write(root.join("texto.txt"), version).unwrap();
        git(&root, &["add", "-A"]);
        git(&root, &["commit", "-qm", version]);
        git(&root, &["rev-parse", "HEAD:texto.txt"]).trim().to_owned()
    };
    let base = commit("base");
    git(&root, &["checkout", "-qb", "feature"]);
    let theirs = commit("deles");
    git(&root, &["checkout", "-q", "main"]);
    let ours = commit("nosso");
    git(&root, &["merge", "feature"]);
    // Straight into the index: Windows may not allow links.
    let link: String = (1..)
        .zip([base, ours, theirs])
        .map(|(stage, hash)| format!("120000 {hash} {stage}\tatual\n"))
        .collect();
    let stages = fixture.dir.path().join("stages");
    std::fs::write(&stages, link).unwrap();
    let mut update = std::process::Command::new("git");
    update.args(["update-index", "--index-info"]).current_dir(&root);
    assert!(update.stdin(std::fs::File::open(stages).unwrap()).status().unwrap().success());

    let mut window = window();
    // The smallest window.
    window.set_size(vec2(960.0, 600.0));
    wait(&mut window, |w| has(w, "Resolver no editor"));
    let button = window.get_by_label("Resolver").rect();
    for reason in ["link simbólico", "não é UTF-8", "binário"] {
        let place = window.get_by_label(reason).rect();
        assert!(place.left() >= button.left() - SPACE_4, "{reason}: {place} {button}");
        assert!((place.right() - button.right()).abs() < 1.0, "{reason}: {place} {button}");
        assert!(place.height() < 2.0 * SPACE_4, "{reason} takes more than one line");
    }
    window.get_by_label("não é UTF-8").hover();
    wait(&mut window, |w| has(w, "--as-is"));
}

#[test]
fn spec_0023_ca_06_a_deleted_side_does_not_look_like_a_modified_one() {
    let fixture = Fixture::new();
    undecided(&fixture, "src", "feature");
    let mut window = window();
    wait(&mut window, |w| has(w, "Escolher um lado"));
    for (word, color, count) in [("modificado", MODIFIED, 3), ("excluído", ALERT, 1)] {
        let shapes = window.output().shapes.iter();
        let colors: Vec<_> = shapes
            .filter_map(|s| match &s.shape {
                Shape::Text(text) if text.galley.text() == word => {
                    Some(text.galley.job.sections[0].format.color)
                }
                _ => None,
            })
            .collect();
        assert_eq!(colors, vec![color; count], "{word}");
    }
}
