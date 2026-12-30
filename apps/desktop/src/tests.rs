//! The app as the person uses it, over real repositories.

#[path = "lists_tests.rs"]
mod lists;
#[path = "profile_tests.rs"]
mod profile;
#[path = "../../../crates/grimm-core/tests/support/releases.rs"]
mod releases;
#[path = "settings_tests.rs"]
mod settings;

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use eframe::egui::epaint::{ClippedShape, ColorMode, Shape};
use eframe::egui::{
    Event, ImeEvent, Key, Modifiers, MouseWheelSource, MouseWheelUnit, OutputCommand, PointerButton,
    TouchPhase, ViewportCommand, ViewportEvent, ViewportId, vec2,
};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use tempfile::TempDir;

use crate::app::App;
use crate::backend;
use crate::tokens::{ALERT, ALERT_FILL, SETTLED};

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
        unsafe {
            std::env::set_var("GRIMM_CONFIG_DIR", dir.path().join("config"));
            // Nothing listens there: a test only finds the releases it serves.
            std::env::set_var("GRIMM_RELEASES_URL", "http://127.0.0.1:9/releases");
            // The account of whoever runs the tests stays out of them.
            std::env::set_var("GH_CONFIG_DIR", dir.path().join("gh-config"));
        }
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

/// Opens the list of projects.
fn projects(window: &mut Window) {
    window.get_by_label_contains("Trocar de projeto").click();
    window.run_steps(3);
}

fn switch(window: &mut Window, name: &str) {
    projects(window);
    click(window, name);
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
        window.get_by_label_contains("Trocar de projeto").click();
        window.run_steps(3);
        window.get_by_label(to).click();
        let start = Instant::now();
        while !has(&window, &format!("so-{to}.txt")) {
            assert!(start.elapsed() < Duration::from_secs(20));
            window.step();
            let active = has(&window, &format!("Trocar de projeto: {to}"));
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

#[test]
fn spec_0024_ca_02_the_mark_says_what_was_done_with_each_side() {
    let fixture = Fixture::new();
    fixture.conflicted();
    let mut window = merging();
    click(&mut window, "Ignorar: conflito 2, de main");
    assert!(has(&window, "Ignorado: conflito 2, de main"));
    assert!(has(&window, "Aceitar: conflito 2, de desconto"));
    click(&mut window, "Aceitar: conflito 2, de desconto");
    assert!(has(&window, "Aceito: conflito 2, de desconto"));
    click(&mut window, "Aceitar: mudança 1, de main");
    // The other side did not change there, so it has nothing to say.
    assert!(has(&window, "Aceito: mudança 1, de main") && !has(&window, "mudança 1, de desconto"));

    click(&mut window, "Desfazer");
    click(&mut window, "Desfazer");
    assert!(!has(&window, "Aceito: ") && has(&window, "Ignorado: conflito 2, de main"));
    assert!(has(&window, "Aceitar: conflito 2, de desconto"));
}

#[test]
fn spec_0026_ca_01_ca_02_a_settled_conflict_fades_but_stays_amber() {
    let fixture = Fixture::new();
    fixture.conflicted();
    let mut window = merging();
    // How many fills and edges have the colors of a conflict, in the panes and in the ribbons.
    let amber = |window: &Window, opacity: f32| {
        let [fill, edge] = [ALERT_FILL, ALERT].map(|color| color.gamma_multiply(opacity));
        let count = |is: &dyn Fn(&Shape) -> bool| {
            window.output().shapes.iter().filter(|ClippedShape { shape, .. }| is(shape)).count()
        };
        let fills = count(&|shape| match shape {
            Shape::Rect(rect) => rect.fill == fill,
            Shape::Mesh(mesh) => mesh.vertices.iter().any(|vertex| vertex.color == fill),
            _ => false,
        });
        let edges = count(&|shape| match shape {
            Shape::LineSegment { stroke, .. } => stroke.color == edge,
            Shape::Path(path) => path.stroke.color == ColorMode::Solid(edge),
            _ => false,
        });
        [fills, edges]
    };
    // Three panes and two ribbons, with two edges each.
    assert_eq!((amber(&window, 1.0), amber(&window, SETTLED)), ([5, 10], [0, 0]));
    click(&mut window, "Ignorar: conflito 2, de main");
    assert_eq!((amber(&window, 1.0), amber(&window, SETTLED)), ([3, 6], [2, 4]));
    click(&mut window, "Aceitar: conflito 2, de desconto");
    assert_eq!((amber(&window, 1.0), amber(&window, SETTLED)), ([0, 0], [5, 10]));
    click(&mut window, "Desfazer");
    click(&mut window, "Desfazer");
    assert_eq!((amber(&window, 1.0), amber(&window, SETTLED)), ([5, 10], [0, 0]));
}

/// A project with one commit and `messages.len()` stashes, the last message on top.
fn stashed(fixture: &Fixture, messages: &[&str]) -> PathBuf {
    let root = fixture.repository("loja");
    std::fs::write(root.join("a.txt"), "um\n").unwrap();
    git(&root, &["add", "."]);
    git(&root, &["commit", "-qm", "Base"]);
    for message in messages {
        std::fs::write(root.join("a.txt"), message).unwrap();
        git(&root, &["stash", "push", "-qm", message]);
    }
    root
}

fn stashes(root: &Path) -> usize {
    git(root, &["stash", "list"]).lines().count()
}

#[test]
fn spec_0009_ca_06_the_summary_is_about_the_active_project() {
    let fixture = Fixture::new();
    stashed(&fixture, &[]);
    let other = fixture.repository("outra");
    std::fs::write(other.join("novo.txt"), "").unwrap();
    let mut window = window();
    wait(&mut window, |w| has(w, "novo.txt"));
    click(&mut window, "Resumo");
    assert!(has(&window, "Não rastreado: 1"));
    assert!(has(&window, "Nenhum commit nas últimas 12 semanas."));

    switch(&mut window, "loja");
    wait(&mut window, |w| has(w, "Nada alterado desde o último commit."));
    click(&mut window, "Resumo");
    assert!(has(&window, ": 1 commit") && has(&window, "Ana: 1") && has(&window, "Até 7 dias: 1"));
    assert!(!has(&window, "Não rastreado"));
}

#[test]
fn spec_0010_ca_07_a_stash_is_only_dropped_once_confirmed() {
    let fixture = Fixture::new();
    let root = stashed(&fixture, &["primeiro", "segundo"]);
    let mut window = window();
    wait(&mut window, |w| has(w, "Stashes 2"));
    click(&mut window, "Stashes 2");
    let ask = |window: &mut Window| {
        click(window, "Mais ações de stash@{1}");
        click(window, "Excluir");
        assert!(has(window, "As alterações guardadas em “On main: primeiro” se perdem."));
    };
    ask(&mut window);
    click(&mut window, "Voltar");
    assert_eq!(stashes(&root), 2);
    ask(&mut window);
    click(&mut window, "Excluir stash");
    wait(&mut window, |w| has(w, "Stashes 1"));
    assert!(git(&root, &["stash", "list"]).contains("segundo"));
}

#[test]
fn spec_0010_changes_go_to_a_stash_and_come_back_in_a_branch() {
    let fixture = Fixture::new();
    let root = stashed(&fixture, &[]);
    std::fs::write(root.join("novo.txt"), "novo").unwrap();
    let mut window = window();
    wait(&mut window, |w| has(w, "Stashes 0"));
    click(&mut window, "Stashes 0");
    click(&mut window, "Guardar alterações");
    say(&mut window, Event::Text("rascunho".into()));
    press(&mut window, Modifiers::NONE, Key::Enter);
    wait(&mut window, |w| has(w, "On main: rascunho"));
    assert!(!root.join("novo.txt").exists());

    click(&mut window, "Mais ações de stash@{0}");
    click(&mut window, "Criar branch");
    // An empty name is not an answer.
    press(&mut window, Modifiers::NONE, Key::Enter);
    assert_eq!(stashes(&root), 1);
    click(&mut window, "Voltar");
    click(&mut window, "Mais ações de stash@{0}");
    click(&mut window, "Criar branch");
    say(&mut window, Event::Text("volta".into()));
    press(&mut window, Modifiers::NONE, Key::Enter);
    wait(&mut window, |w| has(w, "novo.txt") && has(w, "Stashes 0"));
    assert_eq!(git(&root, &["branch", "--show-current"]).trim(), "volta");
}

#[test]
fn spec_0010_ca_05_a_stash_that_conflicts_leads_to_the_conflicts() {
    let fixture = Fixture::new();
    let root = stashed(&fixture, &["guardado"]);
    std::fs::write(root.join("a.txt"), "outro\n").unwrap();
    git(&root, &["commit", "-qam", "Outro"]);
    let mut window = window();
    wait(&mut window, |w| has(w, "Stashes 1"));
    click(&mut window, "Stashes 1");
    click(&mut window, "Aplicar e remover");
    wait(&mut window, |w| has(w, "Resolver"));
    assert!(has(&window, "o stash foi aplicado com conflitos e continua guardado"));
    assert_eq!(stashes(&root), 1);
}

/// `main` with a merge of `feature`, and one commit that `origin/main` does not have.
fn merged(fixture: &Fixture) -> PathBuf {
    let root = fixture.repository("loja");
    let commit = |file: &str, text: &str, message: &str| {
        std::fs::write(root.join(file), text).unwrap();
        git(&root, &["add", "."]);
        git(&root, &["commit", "-qm", message]);
    };
    commit("a.txt", "um\n", "Base");
    git(&root, &["checkout", "-qb", "feature"]);
    commit("src/deles.txt", "dois\n", "Deles");
    git(&root, &["checkout", "-q", "main"]);
    commit("a.txt", "outro\n", "Nosso");
    git(&root, &["merge", "-q", "--no-ff", "-m", "Junta", "feature"]);
    // A remote as the last fetch left it, without the network.
    git(&root, &["config", "remote.origin.url", "https://example.com/loja.git"]);
    git(&root, &["config", "remote.origin.fetch", "+refs/heads/*:refs/remotes/origin/*"]);
    git(&root, &["update-ref", "refs/remotes/origin/main", "main"]);
    git(&root, &["branch", "-q", "--set-upstream-to=origin/main", "main"]);
    commit("a.txt", "local\n", "Só aqui");
    root
}

#[test]
fn spec_0011_ca_09_a_commit_of_the_tree_opens_its_files_and_its_diff() {
    let fixture = Fixture::new();
    merged(&fixture);
    let mut window = window();
    wait(&mut window, |w| has(w, "Commits 5"));
    click(&mut window, "Árvore");
    wait(&mut window, |w| has(w, "Ver o merge"));
    assert!(has(&window, "Deles") && has(&window, "Só aqui"));

    window.get_by_label_contains("Ver o merge").click();
    window.run_steps(3);
    wait(&mut window, |w| has(w, "src/deles.txt, adicionado, +1 −0"));
    assert!(has(&window, "+dois") && !has(&window, "+outro"));
    // From the merge to its first parent.
    window.get_all_by_label_contains("Ver o pai").next().unwrap().click();
    window.run_steps(3);
    wait(&mut window, |w| has(w, "a.txt, modificado, +1 −1"));
    assert!(has(&window, "+outro") && has(&window, "-um"));
    click(&mut window, "Fechar");
    assert!(!has(&window, "+outro"));
}

#[test]
fn spec_0011_ca_13_fetching_shows_the_new_distance_or_why_it_failed() {
    let fixture = Fixture::new();
    let root = merged(&fixture);
    let origin = fixture.dir.path().join("origem");
    git(&root, &["clone", "-q", "--bare", ".", origin.to_str().unwrap()]);
    git(&root, &["config", "remote.origin.url", origin.to_str().unwrap()]);
    let mut window = window();
    wait(&mut window, |w| has(w, "main, 1 à frente de origin/main"));
    click(&mut window, "Buscar dos remotes");
    wait(&mut window, |w| has(w, "main, em dia com origin/main. Última busca em"));

    std::fs::remove_dir_all(&origin).unwrap();
    click(&mut window, "Buscar dos remotes");
    wait(&mut window, |w| has(w, "git fetch: fatal:"));
    assert!(!has(&window, "Buscando dos remotes"));
}

#[test]
fn spec_0011_ca_10_the_page_says_how_far_the_branch_is_and_branches_are_compared() {
    let fixture = Fixture::new();
    merged(&fixture);
    let mut window = window();
    wait(&mut window, |w| has(w, "main, 1 à frente de origin/main"));
    click(&mut window, "Branches 3");
    assert!(has(&window, "integrada, 3 atrás") || has(&window, "integrada, 2 atrás"));
    click(&mut window, "Comparar main");
    click(&mut window, "Comparar com origin/main");
    wait(&mut window, |w| has(w, "Só em main (1)"));
    assert!(has(&window, "Só em origin/main (0)") && has(&window, "+local"));
}

#[test]
fn spec_0012_ca_07_the_insights_are_about_the_active_project() {
    let fixture = Fixture::new();
    merged(&fixture);
    fixture.repository("vazia");
    let mut window = window();
    wait(&mut window, |w| has(w, "Commits 0"));
    click(&mut window, "Análises");
    wait(&mut window, |w| has(w, "0 commits e 0 arquivos no HEAD"));

    switch(&mut window, "loja");
    wait(&mut window, |w| has(w, "main, 1 à frente"));
    click(&mut window, "Análises");
    wait(&mut window, |w| has(w, "5 commits e 2 arquivos no HEAD"));
    assert!(has(&window, "Ana, +4 −2: 4") && has(&window, "a.txt: 3") && has(&window, ".txt: 2"));
}

#[test]
fn spec_0015_ca_01_the_switcher_tells_projects_with_the_same_name_apart() {
    let fixture = Fixture::new();
    fixture.repository("estudos/api");
    let mut alone = window();
    wait(&mut alone, |w| has(w, "Commits 0"));
    alone.get_by_label("Trocar de projeto: api");
    drop(alone);

    fixture.repository("trabalho/api");
    let mut twins = window();
    wait(&mut twins, |w| has(w, "Commits 0"));
    twins.get_by_label("Trocar de projeto: api, em trabalho");
}

#[test]
fn spec_0015_ca_04_a_project_is_chosen_with_the_keyboard_alone() {
    let fixture = Fixture::new();
    for name in ["alfa", "beta", "gama"] {
        fixture.repository(name);
    }
    let mut window = window();
    wait(&mut window, |w| has(w, "Commits 0"));
    projects(&mut window);
    assert_eq!(focused(&window).as_deref(), Some("Buscar projeto"));
    say(&mut window, Event::Text("nada".into()));
    assert!(has(&window, "Nada corresponde a “nada”."));
    press(&mut window, Modifiers::COMMAND, Key::A);
    say(&mut window, Event::Text("BET".into()));
    assert!(!has(&window, "Fechar alfa"));
    press(&mut window, Modifiers::NONE, Key::Enter);
    wait(&mut window, |w| has(w, "Trocar de projeto: beta"));
    assert!(!has(&window, "Buscar projeto"));

    // It starts at the active one, and stops at the ends.
    wait(&mut window, |w| has(w, "Commits 0"));
    projects(&mut window);
    for _ in 0..3 {
        press(&mut window, Modifiers::NONE, Key::ArrowDown);
    }
    for _ in 0..2 {
        press(&mut window, Modifiers::NONE, Key::ArrowUp);
    }
    press(&mut window, Modifiers::NONE, Key::Enter);
    wait(&mut window, |w| has(w, "Trocar de projeto: alfa"));

    projects(&mut window);
    press(&mut window, Modifiers::NONE, Key::Escape);
    assert!(!has(&window, "Buscar projeto"));
    assert_eq!(focused(&window).as_deref(), Some("Trocar de projeto: alfa"));
}

#[test]
fn spec_0015_ca_05_closing_another_project_leaves_the_page_alone() {
    let fixture = Fixture::new();
    fixture.repository("alfa");
    fixture.repository("beta");
    let mut window = window();
    wait(&mut window, |w| has(w, "Commits 0"));
    click(&mut window, "Tags 0");
    projects(&mut window);
    click(&mut window, "Fechar alfa");
    wait(&mut window, |w| !has(w, "Fechar alfa"));
    assert!(has(&window, "Fechar beta") && has(&window, "Buscar projeto"));
    assert!(has(&window, "Trocar de projeto: beta") && has(&window, "Buscar em tags"));
    assert_eq!(backend::projects().unwrap().len(), 1);
}

#[test]
fn spec_0015_ca_06_without_an_active_project_the_page_lists_the_open_ones() {
    let fixture = Fixture::new();
    fixture.repository("alfa");
    fixture.repository("beta");
    let mut window = window();
    wait(&mut window, |w| has(w, "Commits 0"));
    projects(&mut window);
    click(&mut window, "Fechar beta");
    wait(&mut window, |w| has(w, "Escolha um projeto"));
    press(&mut window, Modifiers::NONE, Key::Escape);
    click(&mut window, "alfa");
    wait(&mut window, |w| has(w, "Trocar de projeto: alfa"));
}
