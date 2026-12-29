//! The app as the person uses it, over real repositories.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use eframe::egui::{
    Event, ImeEvent, Key, Modifiers, MouseWheelSource, MouseWheelUnit, OutputCommand, PointerButton,
    TouchPhase, ViewportCommand, ViewportEvent, ViewportId, vec2,
};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use tempfile::TempDir;

use crate::app::App;
use crate::backend;

const FILE: &str = "src/pedido.ts";

/// The configuration folder is one per process, so the tests take turns.
static TURN: Mutex<()> = Mutex::new(());

struct Fixture {
    dir: TempDir,
    _turn: MutexGuard<'static, ()>,
}

fn git(root: &Path, args: &[&str]) -> String {
    let output = Command::new("git")
        .args(["-c", "user.name=Ana", "-c", "user.email=ana@example.com", "-c", "commit.gpgsign=false"])
        .args(args)
        .current_dir(root)
        .output()
        .unwrap();
    String::from_utf8(output.stdout).unwrap()
}

/// Sixty lines: `ours` in the 5th, `both` in the 30th, `theirs` in the 50th.
fn content(ours: &str, both: &str, theirs: &str) -> String {
    let line = |n: usize| match n {
        5 => ours.to_owned(),
        30 => both.to_owned(),
        50 => theirs.to_owned(),
        n => format!("linha {n}"),
    };
    (1..=60).map(|n| line(n) + "\n").collect()
}

impl Fixture {
    fn new() -> Self {
        let turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
        let dir = TempDir::new().unwrap();
        // SAFETY: tests take turns, and the variable is only read through the standard library.
        unsafe { std::env::set_var("GRIMM_CONFIG_DIR", dir.path().join("config")) };
        Self { dir, _turn: turn }
    }

    fn repository(&self, name: &str) -> PathBuf {
        let root = self.dir.path().join(name);
        std::fs::create_dir_all(root.join("src")).unwrap();
        git(&root, &["init", "-q", "-b", "main"]);
        backend::open_project(&root).unwrap();
        root
    }

    /// A project in the middle of a merge with one conflict and one clean change per side.
    fn conflicted(&self) -> PathBuf {
        let root = self.repository("loja");
        let commit = |text: String, message: &str| {
            std::fs::write(root.join(FILE), text).unwrap();
            git(&root, &["add", "."]);
            git(&root, &["commit", "-qm", message]);
        };
        commit(content("cinco", "trinta", "cinquenta"), "Base");
        git(&root, &["checkout", "-qb", "desconto"]);
        commit(content("cinco", "trinta deles", "cinquenta deles"), "Deles");
        git(&root, &["checkout", "-q", "main"]);
        commit(content("cinco nosso", "trinta nosso", "cinquenta"), "Nosso");
        git(&root, &["merge", "desconto"]);
        root
    }
}

type Window<'a> = Harness<'a, App>;

fn window<'a>() -> Window<'a> {
    Harness::builder().with_size(vec2(1360.0, 860.0)).build_eframe(|cc| App::new(cc))
}

/// Draws until something from another thread shows up.
fn wait(window: &mut Window, shown: impl Fn(&Window) -> bool) {
    let start = Instant::now();
    while !shown(window) {
        assert!(start.elapsed() < Duration::from_secs(20), "it never showed up");
        std::thread::sleep(Duration::from_millis(2));
        window.step();
    }
    window.run_steps(3);
}

fn has(window: &Window, label: &str) -> bool {
    window.query_all_by_label_contains(label).next().is_some()
}

fn click(window: &mut Window, label: &str) {
    window.get_by_label(label).click();
    window.run_steps(3);
}

fn press(window: &mut Window, modifiers: Modifiers, key: Key) {
    window.key_press_modifiers(modifiers, key);
    window.run_steps(3);
}

fn merging<'a>() -> Window<'a> {
    let mut window = window();
    wait(&mut window, |w| has(w, "Resolver"));
    click(&mut window, "Resolver");
    wait(&mut window, |w| has(w, "Resultado, editável"));
    window
}

/// Puts the keyboard at the start of the result.
fn edit_from_the_start(window: &mut Window) {
    click(window, "Resultado, editável");
    press(window, Modifiers::COMMAND, Key::Home);
}

fn say(window: &mut Window, event: Event) {
    window.event(event);
    window.run_steps(2);
}

/// What copying the whole result puts in the clipboard.
fn result(window: &mut Window) -> String {
    press(window, Modifiers::COMMAND, Key::A);
    window.event(Event::Copy);
    window.step();
    let copied = window.output().platform_output.commands.iter().find_map(|command| match command {
        OutputCommand::CopyText(text) => Some(text.clone()),
        _ => None,
    });
    press(window, Modifiers::COMMAND, Key::Home);
    copied.expect("the result was copied")
}

fn first_line(window: &mut Window) -> String {
    result(window).lines().next().unwrap().into()
}

fn focused(window: &Window) -> Option<String> {
    window.root().children_recursive().find(|n| n.accesskit_node().is_focused())?.accesskit_node().label()
}

#[test]
fn spec_0008_ca_01_accepting_and_applying_resolves_the_conflict() {
    let fixture = Fixture::new();
    let root = fixture.conflicted();
    let mut window = merging();
    assert!(has(&window, "1 conflito e 2 mudanças por resolver"));

    click(&mut window, "Todas");
    assert!(has(&window, "1 conflito por resolver"));
    window.get_by_label("Aceitar: conflito 2, de desconto").click_modifiers(Modifiers::COMMAND);
    window.run_steps(3);
    assert!(has(&window, "Tudo resolvido"));
    click(&mut window, "Aplicar");
    wait(&mut window, |w| has(w, "Todos os conflitos foram resolvidos"));

    let expected = content("cinco nosso", "trinta deles", "cinquenta deles");
    assert_eq!(std::fs::read_to_string(root.join(FILE)).unwrap(), expected);
    assert_eq!(git(&root, &["ls-files", "-u"]), "");
    assert_eq!(git(&root, &["show", &format!(":{FILE}")]), expected);

    click(&mut window, "Concluir merge");
    wait(&mut window, |w| !has(w, "Concluir merge"));
    assert_eq!(git(&root, &["log", "-1", "--format=%P"]).split_whitespace().count(), 2);
}

#[test]
fn spec_0008_ca_02_leaving_asks_only_when_something_would_be_lost() {
    let fixture = Fixture::new();
    fixture.conflicted();
    let mut window = merging();
    let close = |window: &mut Window| {
        let viewport = window.input_mut().viewports.get_mut(&ViewportId::ROOT).unwrap();
        viewport.events.push(ViewportEvent::Close);
        window.step();
        let output = &window.output().viewport_output[&ViewportId::ROOT];
        output.commands.contains(&ViewportCommand::CancelClose)
    };

    assert!(!close(&mut window));
    click(&mut window, "Voltar aos conflitos");
    assert!(has(&window, "1 arquivo em conflito"));

    click(&mut window, "Resolver");
    wait(&mut window, |w| has(w, "Resultado, editável"));
    edit_from_the_start(&mut window);
    say(&mut window, Event::Text("x".into()));
    click(&mut window, "Voltar aos conflitos");
    assert!(has(&window, "Descartar a resolução?"));
    click(&mut window, "Voltar");
    assert!(!has(&window, "Descartar a resolução?"));
    assert!(has(&window, "Resultado, editável"));

    assert!(close(&mut window));
    window.run_steps(3);
    window.get_by_label("Descartar").click();
    let closes = (0..5).any(|_| {
        window.step();
        window.output().viewport_output[&ViewportId::ROOT].commands.contains(&ViewportCommand::Close)
    });
    assert!(closes);
    assert!(!close(&mut window));
}

#[test]
fn spec_0008_ca_03_typing_erasing_pasting_and_breaking_lines_can_be_undone() {
    let fixture = Fixture::new();
    fixture.conflicted();
    let mut window = merging();
    let undo = |window: &mut Window| press(window, Modifiers::COMMAND, Key::Z);
    edit_from_the_start(&mut window);

    say(&mut window, Event::Text("a".into()));
    say(&mut window, Event::Text("b".into()));
    assert_eq!(first_line(&mut window), "ablinha 1");
    press(&mut window, Modifiers::NONE, Key::ArrowRight);
    press(&mut window, Modifiers::NONE, Key::Backspace);
    assert_eq!(first_line(&mut window), "blinha 1");
    say(&mut window, Event::Paste("um\r\ndois".into()));
    assert!(result(&mut window).starts_with("um\ndoisblinha 1\nlinha 2\n"));
    press(&mut window, Modifiers::NONE, Key::End);
    press(&mut window, Modifiers::NONE, Key::Enter);
    assert!(result(&mut window).starts_with("um\n\ndoisblinha 1\n"));

    undo(&mut window);
    assert!(result(&mut window).starts_with("um\ndoisblinha 1\n"));
    undo(&mut window);
    assert_eq!(first_line(&mut window), "blinha 1");
    undo(&mut window);
    assert_eq!(first_line(&mut window), "ablinha 1");
    undo(&mut window);
    assert_eq!(first_line(&mut window), "linha 1");
    press(&mut window, Modifiers::COMMAND | Modifiers::SHIFT, Key::Z);
    assert_eq!(first_line(&mut window), "ablinha 1");
}

#[test]
fn spec_0008_ca_04_a_composition_only_enters_the_text_when_it_is_confirmed() {
    let fixture = Fixture::new();
    fixture.conflicted();
    let mut window = merging();
    edit_from_the_start(&mut window);
    let caret = |window: &Window| window.output().platform_output.ime.unwrap().cursor_rect.left();
    let before = caret(&window);

    let preedit = |text: &str| Event::Ime(ImeEvent::Preedit { text: text.into(), active_range_chars: None });
    say(&mut window, preedit("´"));
    assert!(caret(&window) > before + 4.0, "the accent is shown before the caret");
    // Given up, it leaves nothing behind.
    say(&mut window, preedit(""));
    assert_eq!(first_line(&mut window), "linha 1");

    edit_from_the_start(&mut window);
    say(&mut window, preedit("´"));
    say(&mut window, preedit(""));
    say(&mut window, Event::Ime(ImeEvent::Commit("á".into())));
    assert_eq!(first_line(&mut window), "álinha 1");
}

#[test]
fn spec_0008_ca_05_only_the_active_project_is_on_screen() {
    let fixture = Fixture::new();
    for name in ["alfa", "beta"] {
        std::fs::write(fixture.repository(name).join(format!("so-{name}.txt")), "").unwrap();
    }
    let mut window = window();
    wait(&mut window, |w| has(w, "so-beta.txt"));
    for (from, to) in [("beta", "alfa"), ("alfa", "beta")] {
        window.query_all_by_label(to).next().unwrap().click();
        let start = Instant::now();
        while !has(&window, &format!("so-{to}.txt")) {
            assert!(start.elapsed() < Duration::from_secs(20));
            window.step();
            // The name is in the list and, once it is the active one, at the top of the page.
            let active = window.query_all_by_label(to).count() > 1;
            assert!(!active || !has(&window, &format!("so-{from}.txt")));
        }
        assert!(!has(&window, &format!("so-{from}.txt")));
    }
}

#[test]
fn spec_0008_ca_06_panes_scroll_together_in_the_same_frame() {
    let fixture = Fixture::new();
    fixture.conflicted();
    let mut window = merging();
    let top = |window: &Window, side: &str| {
        let label = format!("Aceitar: conflito 2, de {side}");
        window.query_by_label(&label).map(|button| button.rect().top())
    };
    press(&mut window, Modifiers::NONE, Key::F7);
    let start = top(&window, "main").unwrap();

    // Over the side of theirs, so that ours is one of the followers.
    window.get_by_label("Versão de desconto, somente leitura").hover();
    window.step();
    let mut seen = Vec::new();
    for _ in 0..20 {
        window.event(Event::MouseWheel {
            unit: MouseWheelUnit::Point,
            delta: vec2(0.0, -12.0),
            phase: TouchPhase::Move,
            source: MouseWheelSource::Wheel,
            modifiers: Modifiers::NONE,
        });
        window.step();
        let (ours, theirs) = (top(&window, "main"), top(&window, "desconto"));
        assert_eq!(ours, theirs);
        seen.extend(ours);
    }
    assert!(seen.last().unwrap() < &(start - 60.0), "it scrolled: {start} {seen:?}");
}

#[test]
fn spec_0008_ca_07_shortcuts_work_from_the_result_and_from_the_buttons() {
    let fixture = Fixture::new();
    fixture.conflicted();
    let mut window = merging();
    let at = |window: &Window| focused(window).unwrap_or_default();
    click(&mut window, "Resultado, editável");
    assert_eq!(at(&window), "Resultado, editável");

    press(&mut window, Modifiers::NONE, Key::F7);
    assert_eq!(at(&window), "Aceitar: mudança 1, de main");
    press(&mut window, Modifiers::NONE, Key::F7);
    assert_eq!(at(&window), "Aceitar: conflito 2, de main");
    press(&mut window, Modifiers::SHIFT, Key::F7);
    assert_eq!(at(&window), "Aceitar: mudança 1, de main");
    press(&mut window, Modifiers::SHIFT, Key::F7);
    assert_eq!(at(&window), "Aceitar: mudança 3, de desconto");

    for label in ["Resultado, editável", "Aceitar: mudança 3, de desconto"] {
        window.get_by_label(label).focus();
        window.run_steps(2);
        press(&mut window, Modifiers::COMMAND, Key::Enter);
        assert!(has(&window, "Aplicar com pendências?"), "from {label}");
        click(&mut window, "Voltar");
    }
}

#[test]
fn deciding_from_the_keyboard_never_types_into_the_result() {
    let fixture = Fixture::new();
    fixture.conflicted();
    let mut window = merging();
    press(&mut window, Modifiers::NONE, Key::F7);
    press(&mut window, Modifiers::NONE, Key::F7);
    for next in ["Acrescentar abaixo: conflito 2, de desconto", ""] {
        press(&mut window, Modifiers::NONE, Key::Enter);
        assert_eq!(focused(&window).unwrap_or_default(), next);
    }
    press(&mut window, Modifiers::NONE, Key::Enter);
    click(&mut window, "Resultado, editável");
    assert!(result(&mut window).contains("linha 29\ntrinta nosso\ntrinta deles\nlinha 31"));
}

#[test]
fn a_right_click_acts_on_the_change_under_it() {
    let fixture = Fixture::new();
    fixture.conflicted();
    let mut window = merging();
    press(&mut window, Modifiers::NONE, Key::F7);
    press(&mut window, Modifiers::NONE, Key::F7);
    let button = window.get_by_label("Aceitar: conflito 2, de main").rect();
    let pos = button.center() + vec2(200.0, 0.0);
    window.hover_at(pos);
    for pressed in [true, false] {
        let button = PointerButton::Secondary;
        window.event(Event::PointerButton { pos, button, pressed, modifiers: Modifiers::NONE });
        window.step();
    }
    window.run_steps(2);
    click(&mut window, "Ficar só com desconto");
    click(&mut window, "Resultado, editável");
    assert!(result(&mut window).contains("linha 29\ntrinta deles\nlinha 31"));
}
