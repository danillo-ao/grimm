//! The listings as the person reads them (SPEC-0014, SPEC-0017 and SPEC-0018).

use eframe::egui::{Key, Modifiers, Shape, vec2};
use egui_kittest::kittest::Queryable;

use super::{Fixture, Window, click, git, has, merged, press, wait, window};
use crate::sections::short_date;
use crate::tokens::SPACE_6;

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
