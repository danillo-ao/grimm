//! The profile as the person sees it (SPEC-0016).
#![cfg(unix)]

use egui_kittest::kittest::Queryable;

use super::settings::fake_gh;
use super::{Fixture, Window, click, has, wait, window};

const TAB: &str = "Perfil do GitHub";
const ANSWER: &str = include_str!("../../../crates/grimm-core/tests/support/profile.json");

/// An account whose profile is `answer`, or a failure without one.
fn connected(fixture: &Fixture, answer: Option<&str>) -> std::path::PathBuf {
    let account = fake_gh(fixture);
    std::fs::write(&account, "").unwrap();
    if let Some(answer) = answer {
        std::fs::write(fixture.dir.path().join("account-profile.json"), answer).unwrap();
    }
    account
}

fn opened<'a>() -> Window<'a> {
    let mut window = window();
    wait(&mut window, |w| has(w, TAB));
    click(&mut window, TAB);
    window
}

#[test]
fn spec_0016_ca_01_the_section_follows_the_connection() {
    let fixture = Fixture::new();
    let account = fake_gh(&fixture);
    let mut window = window();
    click(&mut window, "Configurações");
    wait(&mut window, |w| has(w, "Nenhuma conta conectada"));
    assert!(!has(&window, TAB));
    click(&mut window, "Conectar");
    wait(&mut window, |w| has(w, "Código 1A2B-C3D4"));
    std::fs::write(&account, "").unwrap();
    wait(&mut window, |w| has(w, TAB));

    // It left through `gh`, with the section on screen and no project.
    std::fs::write(fixture.dir.path().join("account-profile.json"), ANSWER).unwrap();
    click(&mut window, TAB);
    wait(&mut window, |w| has(w, "Ana Souza"));
    std::fs::remove_file(&account).unwrap();
    window.event(eframe::egui::Event::WindowFocused(true));
    wait(&mut window, |w| !has(w, TAB));
    assert!(has(&window, "Abra um projeto Git"));
}

#[test]
fn spec_0016_ca_02_and_ca_04_the_profile_is_read_when_opened_and_shows_each_day() {
    let fixture = Fixture::new();
    connected(&fixture, Some(ANSWER));
    let asked = fixture.dir.path().join("account-asked");
    let mut window = window();
    wait(&mut window, |w| has(w, TAB));
    assert!(!asked.exists());
    click(&mut window, TAB);
    wait(&mut window, |w| has(w, "Ana Souza"));
    assert!(asked.exists());

    for shown in [
        "ana, no GitHub desde 2016",
        "1 seguidor, seguindo 12, 1.032 repositórios, 3 favoritos",
        "Recife; https://ana.example; Organização: mercado",
        "20 contribuições.",
        "Privadas, sem detalhes: 10",
        "ana/loja: 4",
        "Rust, privado, 2 estrelas, 1 fork",
        "Abrir ana/frete no GitHub",
    ] {
        assert!(has(&window, shown), "{shown}");
    }
    let day = |label: &str| window.get_by_label(label).rect();
    let monday = day("29/12/2025: 1 contribuição");
    let saturday = day("03/01/2026: 12 contribuições");
    let sunday = day("04/01/2026: 3 contribuições");
    assert!(has(&window, "30/12/2025: nenhuma contribuição"));
    assert_eq!(monday.left(), saturday.left());
    assert!((saturday.top() - monday.top() - 5.0 * monday.height()).abs() < 0.5);
    assert!((sunday.left() - monday.right()).abs() < 0.5 && sunday.top() < monday.top());
}

#[test]
fn spec_0016_ca_05_a_failure_is_shown_and_can_be_tried_again() {
    let fixture = Fixture::new();
    connected(&fixture, None);
    let mut window = opened();
    wait(&mut window, |w| has(w, "gh: "));
    std::fs::write(fixture.dir.path().join("account-profile.json"), ANSWER).unwrap();
    click(&mut window, "Recarregar");
    wait(&mut window, |w| has(w, "Ana Souza"));
}

#[test]
fn spec_0016_ca_06_an_empty_profile_says_so() {
    let fixture = Fixture::new();
    connected(&fixture, Some(r#"{"data":{"user":{"login":"ana","createdAt":"2026-01-01T00:00:00Z"}}}"#));
    let mut window = opened();
    wait(&mut window, |w| has(w, "ana, no GitHub desde 2026"));
    for shown in [
        "Nenhuma contribuição no último ano.",
        "Nenhum commit no último ano.",
        "Nenhum repositório em destaque.",
    ] {
        assert!(has(&window, shown), "{shown}");
    }
}
