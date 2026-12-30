//! The merge editor: each side next to the result being written.

mod compare;
mod dialogs;
mod layout;
mod pane;
mod settings;
mod syntax;

use std::collections::{HashMap, HashSet};
use std::ops::Range;
use std::path::PathBuf;

use eframe::egui::{
    Align, CentralPanel, Context, Frame, Id, Key, Layout, Margin, Mesh, Modifiers, Painter, Panel, Pos2,
    Rect, Response, Role, Sense, Stroke, Ui, UiBuilder, WidgetInfo, lerp, pos2, vec2,
};
use grimm_core::contexts::merge::application::OpenDocument;
use grimm_core::contexts::merge::domain::resolution::{ChunkState, Decision, Resolution};
use grimm_core::contexts::merge::domain::{ChunkKind, MergeSession, Side, Whitespace, word_changes};

use self::compare::Compare;
pub use self::dialogs::wide;
use self::dialogs::{Action, Details, Pick, Target};
use self::layout::{Lines, folds, map_line};
use self::pane::{Band, Doc, Indent, Marks, Pane, Shape};
pub use self::settings::Settings;
use self::settings::{CONTEXTS, WHITESPACES};
pub use self::syntax::warm_up;
use crate::backend::{self, Reply};
use crate::task::Task;
use crate::tokens::*;
use crate::ui::{
    Button, Icon, Look, Question, checkbox, confirm, failure, focus_ring, icon, line, link, menu_item,
    paint_icon, popover, select, strip_text, text,
};

/// Panes from left to right. The result has no side.
const PANES: [Option<Side>; 3] = [Some(Side::Ours), None, Some(Side::Theirs)];
const RESULT: usize = 1;
const SIDES: [Side; 2] = [Side::Ours, Side::Theirs];
const DIVIDER: f32 = 80.0;
const CHUNK_BUTTON: eframe::egui::Vec2 = vec2(24.0, 20.0);

fn pane_of(side: Side) -> usize {
    2 * side as usize
}

fn modifier(ctx: &Context) -> &'static str {
    if ctx.os().is_mac() { "Cmd" } else { "Ctrl" }
}

/// How the merge ends.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Close,
    Resolved,
    /// Close, and the window too.
    Quit,
}

enum Ask {
    Leave(Outcome),
    Restart(Whitespace),
    UseDisk,
    Apply,
}

enum Work {
    Reopened(Whitespace, Reply<OpenDocument>),
    Settled(Reply<()>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Version {
    Ours,
    Result,
    Theirs,
    Base,
}

const COMPARISONS: [(Version, Version); 6] = [
    (Version::Ours, Version::Result),
    (Version::Result, Version::Theirs),
    (Version::Ours, Version::Theirs),
    (Version::Base, Version::Ours),
    (Version::Base, Version::Result),
    (Version::Base, Version::Theirs),
];

enum Dialog {
    Compare(Box<Compare>),
    Details(Details),
    Help,
}

#[derive(Default)]
struct Summary {
    conflicts: usize,
    changes: usize,
    /// By side, changes it can settle without touching a conflict.
    clean: [usize; 2],
    /// Some conflict can be combined without a choice.
    simple: bool,
    /// Something was decided, so it can be reopened.
    decided: bool,
}

type Changes = Vec<(Range<usize>, Range<usize>)>;

/// What a button of the toolbar does.
type Act = Box<dyn FnOnce(&mut MergeView, &Ui)>;

/// What is computed from the resolution and only changes with it, or with a setting.
#[derive(Default)]
struct Derived {
    key: Option<(u64, Settings, usize)>,
    summary: Summary,
    folds: [Vec<(Lines, usize)>; 3],
    marks: [Marks; 3],
    /// Word comparisons by chunk and pane, with the texts they came from.
    words: HashMap<(usize, usize), (String, String, Changes)>,
}

pub struct MergeView {
    root: PathBuf,
    path: String,
    opened: OpenDocument,
    labels: [String; 2],
    resolution: Resolution,
    panes: [Pane; 3],
    derived: Derived,
    /// The pane that scrolled, for the others to follow.
    leader: Option<usize>,
    /// The chunk F7 walks from.
    current: Option<usize>,
    /// Chunk to bring on screen, and chunk whose first button takes the keyboard.
    reveal: Option<usize>,
    focus: Option<usize>,
    /// Folds opened by hand.
    unfolded: HashSet<usize>,
    failure: Option<String>,
    question: Option<Question<Ask>>,
    dialog: Option<Dialog>,
    menu: Option<Target>,
    work: Task<Work>,
}

fn count(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

impl Summary {
    fn of(resolution: &Resolution) -> Self {
        let chunks = resolution.chunks();
        let pending = |c: &&ChunkState| c.is_pending();
        let conflicts = chunks.iter().filter(pending).filter(|c| c.chunk.kind == ChunkKind::Conflict).count();
        Self {
            conflicts,
            changes: chunks.iter().filter(pending).count() - conflicts,
            clean: SIDES.map(|side| resolution.clean(Some(side)).len()),
            simple: (0..chunks.len()).any(|i| resolution.is_simple(i)),
            decided: chunks.iter().any(ChunkState::is_touched),
        }
    }

    fn pending(&self) -> String {
        let conflicts = count(self.conflicts, "conflito", "conflitos");
        let changes = count(self.changes, "mudança", "mudanças");
        match (self.conflicts, self.changes) {
            (0, 0) => "Tudo resolvido".into(),
            (_, 0) => format!("{conflicts} por resolver"),
            (0, _) => format!("{changes} por resolver"),
            _ => format!("{conflicts} e {changes} por resolver"),
        }
    }
}

/// Where the chunk is in each pane.
fn places(c: &ChunkState) -> [&Lines; 3] {
    [&c.chunk.ours, &c.result, &c.chunk.theirs]
}

/// Splits ranges over a joined text into ranges over its lines, the first being `line`.
fn by_line(
    text: &str,
    line: usize,
    ranges: impl Iterator<Item = Range<usize>>,
) -> Vec<(usize, Range<usize>)> {
    let mut starts = vec![0];
    starts.extend(text.match_indices('\n').map(|(at, _)| at + 1));
    let mut found = Vec::new();
    for range in ranges {
        let first = starts.partition_point(|s| *s <= range.start) - 1;
        for index in first..starts.len() {
            let start = starts[index];
            if start >= range.end {
                break;
            }
            let end = starts.get(index + 1).map_or(text.len(), |next| next - 1);
            let (from, to) = (range.start.max(start), range.end.min(end));
            if from < to {
                found.push((line + index, from - start..to - start));
            }
        }
    }
    found
}

/// Sorts the marks and makes one of those that meet: both sides may change the same word.
fn join(words: &mut Vec<(usize, Range<usize>, layout::Look)>) {
    words.sort_by_key(|(line, range, _)| (*line, range.start));
    words.dedup_by(|(line, next, _), (kept_line, kept, _)| {
        let meet = line == kept_line && next.start <= kept.end;
        if meet {
            kept.end = kept.end.max(next.end);
        }
        meet
    });
}

impl Derived {
    fn update(&mut self, r: &Resolution, settings: &Settings, unfolded: &HashSet<usize>) {
        let key = (r.version(), settings.clone(), unfolded.len());
        if self.key.as_ref() == Some(&key) {
            return;
        }
        self.key = Some(key);
        self.summary = Summary::of(r);
        let texts = [r.side(Side::Ours), r.lines(), r.side(Side::Theirs)];
        self.folds = Default::default();
        if settings.collapse {
            let chunks: Vec<_> = r.chunks().iter().map(|c| places(c).map(Clone::clone)).collect();
            for fold in folds(&chunks, texts.map(<[String]>::len), settings.context, unfolded) {
                for (pane, hidden) in fold.hidden.into_iter().enumerate() {
                    self.folds[pane].push((hidden, fold.gap));
                }
            }
        }
        self.marks = Default::default();
        for (index, c) in r.chunks().iter().enumerate() {
            let look = layout::Look::of(&c.chunk);
            for (pane, side) in PANES.into_iter().enumerate() {
                let done = side.map_or(!c.is_pending(), |side| c.done[side as usize]);
                if side.is_none_or(|side| c.concerns(side)) {
                    self.marks[pane].bands.push(Band { lines: places(c)[pane].clone(), look, done });
                }
            }
            if settings.words {
                self.mark_words(index, c, texts, settings.whitespace);
            }
        }
        for marks in &mut self.marks {
            join(&mut marks.words);
        }
    }

    /// Each pending side against the result; when the result has nothing there, one side against
    /// the other.
    fn mark_words(&mut self, index: usize, c: &ChunkState, texts: [&[String]; 3], whitespace: Whitespace) {
        let places = places(c);
        let sides: Vec<usize> = (SIDES.into_iter())
            .filter(|side| c.concerns(*side) && !c.done[*side as usize])
            .map(pane_of)
            .filter(|pane| !places[*pane].is_empty())
            .collect();
        let pairs: Vec<(usize, usize)> = match &sides[..] {
            _ if !places[RESULT].is_empty() => sides.iter().map(|pane| (*pane, RESULT)).collect(),
            [one, other] => vec![(*one, *other)],
            _ => Vec::new(),
        };
        let look = layout::Look::of(&c.chunk);
        for (one, other) in pairs {
            let [a, b] = [one, other].map(|pane| texts[pane][places[pane].clone()].join("\n"));
            let known = self.words.entry((index, one)).or_default();
            if (&known.0, &known.1) != (&a, &b) {
                let changes = word_changes(&a, &b, whitespace);
                *known = (a, b, changes);
            }
            let (a, b, changes) = &*known;
            let from = by_line(a, places[one].start, changes.iter().map(|c| c.0.clone()));
            let to = by_line(b, places[other].start, changes.iter().map(|c| c.1.clone()));
            for (pane, words) in [(one, from), (other, to)] {
                self.marks[pane].words.extend(words.into_iter().map(|(line, range)| (line, range, look)));
            }
        }
    }
}

impl MergeView {
    pub fn new(
        root: PathBuf,
        path: String,
        opened: OpenDocument,
        session: &MergeSession,
        settings: &Settings,
    ) -> Self {
        let labels = [session.ours_label.clone(), session.theirs_label.clone()];
        Self::start(root, path, opened, labels, settings)
    }

    fn start(
        root: PathBuf,
        path: String,
        opened: OpenDocument,
        labels: [String; 2],
        settings: &Settings,
    ) -> Self {
        let resolution = Resolution::new(&opened.document, settings.apply_on_open);
        let indent = Indent::of(resolution.lines());
        let mut view = Self {
            panes: [0, 1, 2].map(|i| Pane::new(Id::unique(("merge pane", i)), &path, indent)),
            root,
            path,
            opened,
            labels,
            resolution,
            derived: Derived::default(),
            leader: None,
            current: None,
            reveal: None,
            focus: None,
            unfolded: HashSet::new(),
            failure: None,
            question: None,
            dialog: None,
            menu: None,
            work: Task::default(),
        };
        view.show_first();
        view
    }

    pub fn is_dirty(&self) -> bool {
        self.resolution.is_dirty()
    }

    fn label(&self, side: Side) -> &str {
        &self.labels[side as usize]
    }

    // What the person asks for.

    /// Asks before leaving, because something would be lost.
    pub fn ask_to_leave(&mut self, outcome: Outcome) {
        self.question = Some(Question {
            title: "Descartar a resolução?".into(),
            body: format!("O que você resolveu em {} ainda não foi aplicado e será perdido.", self.path),
            confirm: "Descartar",
            danger: true,
            action: Ask::Leave(outcome),
        });
    }

    fn use_disk(&mut self, ctx: &Context) {
        let (root, path) = (self.root.clone(), self.path.clone());
        self.work.start(ctx, move |answer| answer(Work::Settled(backend::accept_disk(&root, &path))));
    }

    fn save(&mut self, ctx: &Context) {
        let (root, path) = (self.root.clone(), self.path.clone());
        let (content, revision) = (self.resolution.content(), self.opened.revision.clone());
        self.work.start(ctx, move |answer| {
            answer(Work::Settled(backend::save_conflict(&root, &path, &content, &revision)));
        });
    }

    fn apply(&mut self, ctx: &Context) {
        if self.work.is_running() {
            return;
        }
        let summary = Summary::of(&self.resolution);
        if summary.conflicts + summary.changes == 0 {
            return self.save(ctx);
        }
        self.question = Some(Question {
            title: "Aplicar com pendências?".into(),
            body: format!("{}. Esses trechos ficam como estão no resultado.", summary.pending()),
            confirm: "Aplicar assim mesmo",
            danger: false,
            action: Ask::Apply,
        });
    }

    /// The comparison itself changes, so the merge starts over.
    fn restart(&mut self, ctx: &Context, whitespace: Whitespace) {
        let (root, path) = (self.root.clone(), self.path.clone());
        self.work.start(ctx, move |answer| {
            answer(Work::Reopened(whitespace, backend::open_conflict(&root, &path, whitespace)));
        });
    }

    fn change_whitespace(&mut self, ctx: &Context, whitespace: Whitespace) {
        if !self.is_dirty() {
            return self.restart(ctx, whitespace);
        }
        self.question = Some(Question {
            title: "Recomeçar este arquivo?".into(),
            body:
                "Mudar como os espaços contam refaz a comparação. O que você já resolveu aqui será perdido."
                    .into(),
            confirm: "Recomeçar",
            danger: true,
            action: Ask::Restart(whitespace),
        });
    }

    /// Goes to the next or previous pending chunk, wrapping around.
    fn next(&mut self, forward: bool, focus: bool) {
        let chunks = self.resolution.chunks();
        let total = chunks.len();
        let from = match self.current {
            Some(current) => current + total,
            None if forward => total * 2 - usize::from(total > 0),
            None => total,
        };
        let mut around = (1..=total).map(|n| (if forward { from + n } else { from + total - n }) % total);
        if let Some(index) = around.find(|i| chunks[*i].is_pending()) {
            (self.current, self.reveal) = (Some(index), Some(index));
            self.focus = focus.then_some(index);
        }
    }

    /// Only shown: the next F7 lands on it.
    fn show_first(&mut self) {
        self.current = None;
        self.next(true, false);
        self.current = None;
    }

    /// Applies to each of `chunks` in which one of `sides` still waits for a decision.
    fn decide(&mut self, chunks: &[usize], sides: &[Side], action: Action) {
        let decision = |chunk: usize| {
            let done = self.resolution.chunks()[chunk].done;
            let waiting = sides.iter().filter(move |side| !done[**side as usize]);
            waiting.map(move |side| Decision { chunk, side: *side })
        };
        let picks: Vec<Decision> = chunks.iter().copied().flat_map(decision).collect();
        match action {
            Action::Ignore => self.resolution.ignore(&picks),
            _ => self.resolution.accept(&picks, action == Action::Only),
        }
        self.settle(chunks);
    }

    /// The pressed button is gone: keep the keyboard where the work is.
    fn settle(&mut self, chunks: &[usize]) {
        self.current = chunks.first().copied();
        self.focus = self.current;
    }

    fn pick(&mut self, chunks: &[usize], pick: Pick) {
        match pick {
            Pick::Decide(sides, action) => return self.decide(chunks, sides, action),
            Pick::Combine => self.resolution.resolve_simple(Some(chunks)),
            Pick::Reopen => self.resolution.reopen(Some(chunks)),
        }
        self.settle(chunks);
    }

    fn undo(&mut self, ui: &Ui, redo: bool) {
        let caret = if redo { self.resolution.redo() } else { self.resolution.undo() };
        if let Some(caret) = caret {
            self.panes[RESULT].go_to(ui, caret);
        }
    }

    fn compare(&mut self, (a, b): (Version, Version), settings: &Settings) {
        let version = |v: Version| {
            let document = &self.opened.document;
            let text = match v {
                Version::Ours => document.ours.clone(),
                Version::Theirs => document.theirs.clone(),
                Version::Base => document.base.clone(),
                Version::Result => self.resolution.content(),
            };
            (self.version_name(v).to_owned(), text)
        };
        let compare = Compare::new(&self.path, [version(a), version(b)], settings);
        self.dialog = Some(Dialog::Compare(Box::new(compare)));
    }

    fn version_name(&self, version: Version) -> &str {
        match version {
            Version::Ours => &self.labels[0],
            Version::Theirs => &self.labels[1],
            Version::Result => "Resultado",
            Version::Base => "Base",
        }
    }

    // One frame.

    pub fn show(&mut self, ui: &mut Ui, settings: &mut Settings) -> Option<Outcome> {
        let ctx = ui.ctx().clone();
        let mut outcome = None;
        while let Some(work) = self.work.poll() {
            match work {
                Work::Settled(Ok(())) => return Some(Outcome::Resolved),
                Work::Settled(Err(message)) | Work::Reopened(_, Err(message)) => self.failure = Some(message),
                Work::Reopened(whitespace, Ok(opened)) => {
                    settings.whitespace = whitespace;
                    let (root, path) = (self.root.clone(), self.path.clone());
                    *self = Self::start(root, path, opened, self.labels.clone(), settings);
                }
            }
        }

        let modal = self.question.is_some() || self.dialog.is_some();
        if !modal {
            self.shortcuts(ui);
        }

        let bar = |vertical: f32| {
            Frame::new().fill(BG_SIDE).inner_margin(Margin::symmetric(SPACE_3 as i8, vertical as i8))
        };
        let mut leave = false;
        Panel::top("merge-bar").show_separator_line(false).frame(bar(SPACE_2)).show(ui, |ui| {
            ui.horizontal(|ui| {
                leave = ui.add(Button::icon(icon!("back"), "Voltar aos conflitos")).clicked();
                line(ui, eframe::egui::RichText::new(&self.path).font(code_font()).color(TEXT));
            });
            self.toolbar(ui, settings);
        });
        Panel::bottom("merge-foot").show_separator_line(false).frame(bar(SPACE_2)).show(ui, |ui| {
            leave |= self.footer(ui);
        });
        if leave {
            if self.is_dirty() {
                self.ask_to_leave(Outcome::Close);
            } else {
                outcome = Some(Outcome::Close);
            }
        }
        CentralPanel::default().frame(Frame::new().fill(BG)).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            self.notices(ui);
            self.editor(ui, settings);
        });
        self.context_menu(ui);

        let closed = match &mut self.dialog {
            Some(Dialog::Compare(compare)) => compare.show(&ctx, settings),
            Some(Dialog::Details(details)) => details.show(&ctx, &self.path),
            Some(Dialog::Help) => dialogs::help(&ctx),
            None => false,
        };
        if closed {
            self.dialog = None;
        }
        match confirm(&ctx, &mut self.question) {
            Some(Ask::Leave(to)) => outcome = Some(to),
            Some(Ask::Restart(whitespace)) => self.restart(&ctx, whitespace),
            Some(Ask::UseDisk) => self.use_disk(&ctx),
            Some(Ask::Apply) => self.save(&ctx),
            None => {}
        }
        outcome
    }

    fn shortcuts(&mut self, ui: &Ui) {
        // The most specific first: a shortcut also matches with an extra Shift.
        let pressed = |modifiers, key| ui.input_mut(|i| i.consume_key(modifiers, key));
        let command = Modifiers::COMMAND;
        let (back, forward) = (pressed(Modifiers::SHIFT, Key::F7), pressed(Modifiers::NONE, Key::F7));
        let redo = pressed(command | Modifiers::SHIFT, Key::Z) || pressed(command, Key::Y);
        let undo = pressed(command, Key::Z);
        let apply = pressed(command, Key::Enter);
        if back || forward {
            self.next(forward, true);
        }
        if undo || redo {
            self.undo(ui, redo);
        }
        if apply {
            self.apply(ui.ctx());
        }
    }

    fn toolbar(&mut self, ui: &mut Ui, settings: &mut Settings) {
        self.derived.update(&self.resolution, settings, &self.unfolded);
        let narrow = ui.available_width() < 1100.0;
        let ctx = ui.ctx().clone();
        // Buttons act after the group is drawn, when nothing borrows the summary.
        let mut acts: Vec<Act> = Vec::new();
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = SPACE_1;
            let summary = &self.derived.summary;
            let pending = summary.conflicts + summary.changes > 0;
            let tool = |ui: &mut Ui, enabled: bool, icon: Icon, label: &str| {
                ui.add_enabled(enabled, Button::icon(icon, label)).clicked()
            };
            if tool(ui, pending, icon!("previous"), "Pendência anterior (Shift+F7)") {
                acts.push(Box::new(|view, _| view.next(false, true)));
            }
            if tool(ui, pending, icon!("chevron-down"), "Próxima pendência (F7)") {
                acts.push(Box::new(|view, _| view.next(true, true)));
            }
            divide(ui);
            if tool(ui, true, icon!("undo"), "Desfazer") {
                acts.push(Box::new(|view, ui| view.undo(ui, false)));
            }
            if tool(ui, true, icon!("redo"), "Refazer") {
                acts.push(Box::new(|view, ui| view.undo(ui, true)));
            }
            divide(ui);
            if !narrow {
                ui.label(text("Aplicar sem conflito", TEXT_MD, Weight::Regular, TEXT_SOFT));
                ui.add_space(SPACE_1);
            }
            let mut clean = |side: Option<Side>| {
                acts.push(Box::new(move |view: &mut Self, _: &Ui| {
                    view.resolution.accept_clean(side);
                    view.show_first();
                }));
            };
            let [ours, theirs] = summary.clean;
            if tool(ui, ours > 0, icon!("accept-ours"), &format!("Só as de {}", self.labels[0])) {
                clean(Some(Side::Ours));
            }
            if ui.add_enabled(ours + theirs > 0, Button::text("Todas")).clicked() {
                clean(None);
            }
            if tool(ui, theirs > 0, icon!("accept-theirs"), &format!("Só as de {}", self.labels[1])) {
                clean(Some(Side::Theirs));
            }
            divide(ui);
            let combine = "Resolver conflitos simples e aplicar o que não conflita";
            if tool(ui, summary.simple, icon!("resolve"), combine) {
                acts.push(Box::new(|view, _| {
                    view.resolution.resolve_simple(None);
                    view.show_first();
                }));
            }
            if tool(ui, summary.decided, icon!("reopen"), "Reabrir todas as mudanças decididas") {
                acts.push(Box::new(|view, _| {
                    view.resolution.reopen(None);
                    view.show_first();
                }));
            }
            divide(ui);
            popover(ui, icon!("compare"), "Comparar versões", false, |ui| {
                for pair in COMPARISONS {
                    let name = format!("{} e {}", self.version_name(pair.0), self.version_name(pair.1));
                    if menu_item(ui, true, &name).clicked() {
                        let settings = settings.clone();
                        acts.push(Box::new(move |view, _| view.compare(pair, &settings)));
                    }
                }
            });

            // The last group goes to the right end.
            let selects = if narrow { [136.0, 136.0] } else { [232.0, 172.0] };
            let group = selects.iter().sum::<f32>() + 4.0 * CONTROL + 5.0 * SPACE_1;
            ui.add_space((ui.available_width() - group - SPACE_1).max(0.0));
            let mut whitespace = settings.whitespace;
            let names = WHITESPACES.map(|(value, _, name)| (value, name));
            if select(ui, "Espaços", selects[0], &mut whitespace, &names) {
                acts.push(Box::new(move |view, ui| view.change_whitespace(ui.ctx(), whitespace)));
            }
            let words = [(false, "Destacar linhas"), (true, "Destacar palavras")];
            select(ui, "Destaque", selects[1], &mut settings.words, &words);
            let collapse =
                Button::icon(icon!("collapse"), "Recolher trechos iguais").pressed(settings.collapse);
            if ui.add(collapse).clicked() {
                settings.collapse = !settings.collapse;
                acts.push(Box::new(|view, _| view.unfolded.clear()));
            }
            let sync = Button::icon(icon!("sync"), "Rolagem sincronizada").pressed(settings.sync);
            if ui.add(sync).clicked() {
                settings.sync = !settings.sync;
            }
            popover(ui, icon!("settings"), "Ajustes do editor", true, |ui| {
                for (value, name) in [
                    (&mut settings.apply_on_open, "Aplicar mudanças sem conflito ao abrir"),
                    (&mut settings.wrap, "Quebrar linhas longas"),
                    (&mut settings.spaces, "Mostrar espaços"),
                    (&mut settings.guides, "Mostrar guias de recuo"),
                    (&mut settings.numbers, "Mostrar números de linha"),
                ] {
                    checkbox(ui, value, name);
                }
                ui.horizontal(|ui| {
                    ui.add_space(SPACE_3);
                    let label = "Linhas de contexto ao recolher";
                    ui.label(text(label, TEXT_MD, Weight::Regular, TEXT));
                    select(ui, label, 64.0, &mut settings.context, &CONTEXTS);
                });
            });
            if ui.add(Button::icon(icon!("help"), "Atalhos")).clicked() {
                acts.push(Box::new(|view, _| view.dialog = Some(Dialog::Help)));
            }
        });
        for act in acts {
            act(self, ui);
            ctx.request_repaint();
        }
    }

    fn notices(&mut self, ui: &mut Ui) {
        let margin = Margin::symmetric(SPACE_3 as i8, SPACE_2 as i8);
        if let Some(message) = &self.failure
            && Frame::new().inner_margin(margin).show(ui, |ui| failure(ui, message)).inner
        {
            self.failure = None;
        }
        if !self.opened.resolved_on_disk {
            return;
        }
        let message = "Este arquivo já não tem marcadores de conflito no disco. Parece ter sido resolvido em outro editor.";
        let mut clicked = false;
        Frame::new().inner_margin(margin).show(ui, |ui| {
            strip_text(ui, LINE, message, |ui| {
                let button = Button::text("Usar a versão do disco");
                clicked = ui.add_enabled(!self.work.is_running(), button).clicked();
            });
        });
        if clicked && self.is_dirty() {
            self.ask_to_leave(Outcome::Close);
            // The same warning, but confirming takes the file from the disk.
            if let Some(question) = &mut self.question {
                question.action = Ask::UseDisk;
            }
        } else if clicked {
            self.use_disk(ui.ctx());
        }
    }

    /// Returns whether to leave.
    fn footer(&mut self, ui: &mut Ui) -> bool {
        let mut leave = false;
        ui.horizontal(|ui| {
            let ready = !self.work.is_running();
            for side in SIDES {
                let name = format!("Aceitar tudo de {}", self.label(side));
                if ui.add_enabled(ready, Button::text(&name)).clicked() {
                    self.resolution.accept_file(side);
                }
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.add_enabled(ready, Button::text("Aplicar").look(Look::Primary)).clicked() {
                    self.apply(ui.ctx());
                }
                leave = ui.add(Button::text("Cancelar")).clicked();
                let summary = Summary::of(&self.resolution);
                let color = if summary.conflicts > 0 { ALERT } else { TEXT_SOFT };
                ui.with_layout(Layout::centered_and_justified(eframe::egui::Direction::LeftToRight), |ui| {
                    line(ui, text(summary.pending(), TEXT_MD, Weight::Regular, color));
                });
            });
        });
        leave
    }

    fn measure(&mut self, ui: &Ui, rects: [Rect; 3], settings: &Settings) {
        self.derived.update(&self.resolution, settings, &self.unfolded);
        for (index, side) in PANES.into_iter().enumerate() {
            let (lines, version) = match side {
                Some(side) => (self.resolution.side(side), 0),
                None => (self.resolution.lines(), self.resolution.version()),
            };
            let shape = Shape { folds: &self.derived.folds[index], pads: &[] };
            self.panes[index].measure(ui, rects[index], lines, version, shape, settings);
        }
    }

    /// Leaves every pane at the lines that match the ones of `leader`.
    fn synchronize(&mut self, leader: usize) {
        let from = &self.panes[leader];
        let anchor = from.rect.height() / 3.0;
        let line = from.line_at(from.scroll.y + anchor);
        let at_top = from.scroll.y <= 0.0;
        let r = &self.resolution;
        let totals = [r.side(Side::Ours).len(), r.lines().len(), r.side(Side::Theirs).len()];
        for other in (0..PANES.len()).filter(|i| *i != leader) {
            let pairs = r.chunks().iter().map(|c| (places(c)[leader].clone(), places(c)[other].clone()));
            let mapped = map_line(line, pairs, (totals[leader], totals[other]));
            let pane = &mut self.panes[other];
            // Both ends meet, whatever the difference in length.
            pane.scroll_to(if at_top { 0.0 } else { pane.top(mapped) - anchor });
        }
    }

    /// Everything that moves a pane happens before any is drawn, so that they always agree.
    fn editor(&mut self, ui: &mut Ui, settings: &Settings) {
        let area = ui.available_rect_before_wrap();
        let head = 32.0;
        let width = ((area.width() - 2.0 * DIVIDER) / 3.0).max(80.0);
        let column = |index: usize| {
            let left = area.left() + index as f32 * (width + DIVIDER);
            Rect::from_x_y_ranges(left..=left + width, area.top() + head..=area.bottom())
        };
        let rects = [0, 1, 2].map(column);
        self.heads(ui, area.with_max_y(area.top() + head), rects);

        self.measure(ui, rects, settings);
        let names = [
            format!("Versão de {}, somente leitura", self.labels[0]),
            "Resultado, editável".into(),
            format!("Versão de {}, somente leitura", self.labels[1]),
        ];
        for (index, side) in PANES.into_iter().enumerate() {
            let mut doc = match side {
                Some(side) => Doc::Fixed(self.resolution.side(side)),
                None => Doc::Edited(&mut self.resolution),
            };
            let response = self.panes[index].input(ui, &mut doc, &names[index]);
            self.right_click(ui, index, &response);
        }
        self.measure(ui, rects, settings);
        for (index, side) in PANES.into_iter().enumerate() {
            let lines = side.map_or(self.resolution.lines(), |side| self.resolution.side(side));
            if self.panes[index].follow(ui, lines) {
                self.leader = Some(index);
            }
        }
        if let Some(chunk) = self.reveal.take() {
            // In sync, the sides follow the result.
            let panes = if settings.sync { RESULT..RESULT + 1 } else { 0..PANES.len() };
            for index in panes {
                self.panes[index].reveal(places(&self.resolution.chunks()[chunk])[index]);
            }
            self.leader = Some(RESULT);
        }
        if let Some(leader) = self.leader.take()
            && settings.sync
        {
            self.synchronize(leader);
        }
        for pane in &mut self.panes {
            pane.place(ui);
        }

        for (index, side) in PANES.into_iter().enumerate() {
            let doc = match side {
                Some(side) => Doc::Fixed(self.resolution.side(side)),
                None => Doc::Edited(&mut self.resolution),
            };
            let (scrolled, opened) = self.panes[index].paint(ui, &doc, &self.derived.marks[index], settings);
            if scrolled {
                self.leader = Some(index);
            }
            if let Some(gap) = opened {
                self.unfolded.insert(gap);
                ui.request_repaint();
            }
        }
        let mut clicked = None;
        let focused = ui.memory(|m| m.focused());
        for side in SIDES {
            let left = rects[side as usize].right();
            let rect = Rect::from_x_y_ranges(left..=left + DIVIDER, rects[0].y_range());
            clicked = clicked.or(self.divider(ui, side, rect));
        }
        // Not the editor: a repeated Enter would type a line into the result.
        if self.focus.take().is_some()
            && let Some(id) = focused
            && ui.memory(|m| m.focused()) == Some(id)
        {
            ui.memory_mut(|m| m.surrender_focus(id));
        }
        if let Some((chunk, pick)) = clicked {
            self.pick(&[chunk], pick);
            ui.request_repaint();
        }
    }

    fn heads(&mut self, ui: &mut Ui, area: Rect, panes: [Rect; 3]) {
        ui.painter().rect_filled(area, 0, BG_SIDE);
        for y in [area.top() + 0.5, area.bottom() - 0.5] {
            ui.painter().hline(area.x_range(), y, Stroke::new(1.0, LINE));
        }
        let heads = [
            (self.labels[0].as_str(), "nosso lado"),
            ("Resultado", "editável"),
            (self.labels[1].as_str(), "lado deles"),
        ];
        let mut details = None;
        for ((pane, side), (name, role)) in panes.into_iter().zip(PANES).zip(heads) {
            let rect = Rect::from_x_y_ranges(pane.left() + SPACE_3..=pane.right() - SPACE_3, area.y_range());
            let layout = Layout::right_to_left(Align::Center);
            ui.scope_builder(UiBuilder::new().max_rect(rect).layout(layout), |ui| {
                if side.is_some() && link(ui, "Detalhes", &format!("Detalhes de {name}")).clicked() {
                    details = side;
                }
                let layout = Layout::left_to_right(Align::Center).with_main_wrap(false);
                ui.with_layout(layout, |ui| {
                    let role = text(role, TEXT_SM, Weight::Regular, TEXT_SOFT);
                    // The name gives way first.
                    let room = ui.available_width() - 72.0;
                    ui.scope(|ui| {
                        ui.set_max_width(room);
                        line(ui, text(name, TEXT_MD, Weight::Semibold, TEXT));
                    });
                    ui.label(role);
                });
            });
        }
        if let Some(side) = details {
            let details = Details::new(ui.ctx(), &self.root, &self.path, side, self.label(side));
            self.dialog = Some(Dialog::Details(details));
        }
    }

    /// Connects each chunk of a side to its place in the result.
    fn divider(&self, ui: &mut Ui, side: Side, rect: Rect) -> Option<(usize, Pick)> {
        let mut clicked = None;
        let mut ui = ui.new_child(UiBuilder::new().max_rect(rect).id_salt(("divider", side as usize)));
        ui.shrink_clip_rect(rect);
        let (outer, inner) = (&self.panes[pane_of(side)], &self.panes[RESULT]);
        let chunks = || self.resolution.chunks().iter().enumerate().filter(|(_, c)| c.concerns(side));
        for (_, c) in chunks() {
            let from = c.chunk.range(side);
            let ends = [outer.y(from.start), outer.y(from.end)];
            let to = [inner.y(c.result.start), inner.y(c.result.end)];
            if ends[1].max(to[1]) >= rect.top() && ends[0].min(to[0]) <= rect.bottom() {
                let (left, right) = if side == Side::Ours { (ends, to) } else { (to, ends) };
                ribbon(ui.painter(), rect, left, right, layout::Look::of(&c.chunk), c.done[side as usize]);
            }
        }
        for (index, c) in chunks() {
            let y = outer.y(c.chunk.range(side).start);
            if y + CHUNK_BUTTON.y < rect.top() || y > rect.bottom() {
                continue;
            }
            if c.done[side as usize] {
                self.chunk_mark(&ui, side, index, c, y);
                continue;
            }
            clicked = clicked.or(self.chunk_buttons(&mut ui, side, index, c, y).map(|pick| (index, pick)));
        }
        clicked
    }

    /// What a chunk is called when read aloud.
    fn chunk_name(&self, side: Side, index: usize, c: &ChunkState) -> String {
        let what = if c.chunk.kind == ChunkKind::Conflict { "conflito" } else { "mudança" };
        format!("{what} {}, de {}", index + 1, self.label(side))
    }

    /// What was done with a side, where its buttons were.
    fn chunk_mark(&self, ui: &Ui, side: Side, index: usize, c: &ChunkState, y: f32) {
        let (icon, word, color) = if c.taken[side as usize] {
            (icon!("accepted"), "Aceito", TEXT)
        } else {
            (icon!("ignored"), "Ignorado", TEXT_SOFT)
        };
        let rect = ui.max_rect();
        let left = match side {
            Side::Ours => rect.left() + SPACE_1,
            Side::Theirs => rect.right() - SPACE_1 - CHUNK_BUTTON.x,
        };
        let place = Rect::from_min_size(pos2(left, y), CHUNK_BUTTON);
        let response = ui.interact(place, ui.scope_id().with((index, "mark")), Sense::hover());
        let name = format!("{word}: {}", self.chunk_name(side, index, c));
        response.widget_info(|| WidgetInfo::labeled(Role::Image, true, &name));
        paint_icon(ui, icon, place.center(), 16.0, color);
        response.on_hover_text(word);
    }

    fn chunk_buttons(&self, ui: &mut Ui, side: Side, index: usize, c: &ChunkState, y: f32) -> Option<Pick> {
        const OURS: &[Side] = &[Side::Ours];
        const THEIRS: &[Side] = &[Side::Theirs];
        let this = if side == Side::Ours { OURS } else { THEIRS };
        let conflict = c.chunk.kind == ChunkKind::Conflict;
        let what = format!("conflito {}", index + 1);
        let from = self.chunk_name(side, index, c);
        let (icon, verb) = match (c.is_taken(), side) {
            (true, _) => (icon!("append"), "Acrescentar abaixo"),
            (false, Side::Ours) => (icon!("accept-ours"), "Aceitar"),
            (false, Side::Theirs) => (icon!("accept-theirs"), "Aceitar"),
        };
        let accept = [Pick::Decide(this, Action::Accept), Pick::Decide(this, Action::Only)];
        let ignore = [Pick::Decide(this, Action::Ignore), Pick::Decide(&SIDES, Action::Ignore)];
        let mut buttons = vec![
            (icon, verb, &from, "só este lado", accept),
            (icon!("cancel"), "Ignorar", &from, "os dois lados", ignore),
        ];
        if side == Side::Ours && self.resolution.is_simple(index) {
            buttons.push((icon!("resolve"), "Combinar os dois lados", &what, "", [Pick::Combine; 2]));
        }

        // The keyboard meets "accept" first; the eye finds it next to the result.
        let rect = ui.max_rect();
        let total = buttons.len();
        let mut clicked = None;
        for (order, (icon, verb, name, hint, [plain, held])) in buttons.into_iter().enumerate() {
            let slot = if side == Side::Ours { total - 1 - order } else { order } as f32;
            let left = match side {
                Side::Ours => rect.left() + SPACE_1,
                Side::Theirs => rect.right() - SPACE_1 - total as f32 * CHUNK_BUTTON.x,
            };
            let place = Rect::from_min_size(pos2(left + slot * CHUNK_BUTTON.x, y), CHUNK_BUTTON);
            let response = ui.interact(place, ui.scope_id().with((index, order)), Sense::click());
            response.widget_info(|| WidgetInfo::labeled(Role::Button, true, format!("{verb}: {name}")));
            let color = if response.hovered() { ON_PRIMARY } else { TEXT };
            if response.hovered() {
                ui.painter().rect_filled(place, 4, PRIMARY);
            }
            paint_icon(ui, icon, place.center(), 16.0, color);
            focus_ring(ui, place.shrink(2.0), &response);
            if order == 0
                && self.focus == Some(index)
                && (side == Side::Ours || !self.waits(index, Side::Ours))
            {
                response.request_focus();
            }
            let held_down = ui.input(|i| i.modifiers.command);
            if response.clicked() {
                clicked = Some(if held_down && conflict { held } else { plain });
            }
            response.on_hover_text(if conflict && !hint.is_empty() {
                format!("{verb} ({}+clique: {hint})", modifier(ui.ctx()))
            } else {
                verb.into()
            });
        }
        clicked
    }

    /// `side` still has buttons in this chunk.
    fn waits(&self, chunk: usize, side: Side) -> bool {
        let c = &self.resolution.chunks()[chunk];
        c.concerns(side) && !c.done[side as usize]
    }

    /// Opens the menu of the chunks under the pointer, or of all the ones in the selection.
    fn right_click(&mut self, ui: &Ui, index: usize, response: &Response) {
        let Some(pos) = response.interact_pointer_pos().filter(|_| response.secondary_clicked()) else {
            return;
        };
        let side = PANES[index];
        let r = &self.resolution;
        let pane = &self.panes[index];
        let at = pane.position_at(ui, side.map_or(r.lines(), |side| r.side(side)), pos);
        let selection = pane.selection();
        let inside = selection.start < selection.end && (selection.start..=selection.end).contains(&at);
        let lines = if inside { selection.start.line..=selection.end.line } else { at.line..=at.line };
        let under = |(_, c): &(usize, &ChunkState)| {
            let place = places(c)[index];
            side.is_none_or(|side| c.concerns(side))
                && place.start <= *lines.end()
                && place.end.max(place.start + 1) > *lines.start()
        };
        let found: Vec<_> = r.chunks().iter().enumerate().filter(under).collect();
        self.menu = Some(Target {
            pos,
            pane: pane.id,
            editable: side.is_none(),
            can: SIDES.map(|side| found.iter().any(|(_, c)| !c.done[side as usize])),
            combine: found.iter().any(|(i, _)| r.is_simple(*i)),
            reopen: found.iter().any(|(_, c)| c.is_touched()),
            chunks: found.into_iter().map(|(i, _)| i).collect(),
            opening: true,
        });
    }

    fn context_menu(&mut self, ui: &Ui) {
        let Some(target) = &mut self.menu else { return };
        let (open, pick) = target.show(ui, &self.labels);
        if let Some(pick) = pick {
            let chunks = std::mem::take(&mut target.chunks);
            self.pick(&chunks, pick);
            ui.request_repaint();
        }
        if !open {
            self.menu = None;
        }
    }
}

/// The line between two groups of tools.
fn divide(ui: &mut Ui) {
    ui.add_space(SPACE_2);
    let (rect, _) = ui.allocate_exact_size(vec2(1.0, CONTROL), Sense::hover());
    ui.painter().rect_filled(rect, 0, LINE);
    ui.add_space(SPACE_2);
}

/// A strip between two curves. `left` and `right` are where it starts and ends at each edge.
fn ribbon(painter: &Painter, rect: Rect, left: [f32; 2], right: [f32; 2], look: layout::Look, done: bool) {
    const STEPS: u16 = 24;
    let curve = |edge: usize| -> Vec<Pos2> {
        let point = |step: u16| {
            // A cubic Bézier that leaves and arrives flat, with both handles in the middle.
            let t = f32::from(step) / f32::from(STEPS);
            let x = 1.5 * t * (1.0 - t) + t * t * t;
            pos2(rect.left() + rect.width() * x, lerp(left[edge]..=right[edge], t * t * (3.0 - 2.0 * t)))
        };
        (0..=STEPS).map(point).collect()
    };
    let (top, bottom) = (curve(0), curve(1));
    if !done {
        let mut mesh = Mesh::default();
        for (i, (above, below)) in (0u32..).step_by(2).zip(top.iter().zip(&bottom)) {
            mesh.colored_vertex(*above, look.fill());
            mesh.colored_vertex(*below, look.fill());
            if i > 0 {
                mesh.add_triangle(i - 2, i - 1, i);
                mesh.add_triangle(i - 1, i, i + 1);
            }
        }
        painter.add(mesh);
    }
    for curve in [top, bottom] {
        painter.line(curve, Stroke::new(1.0, look.outline(done)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ranges_are_split_at_the_line_breaks() {
        let split = |range| by_line("ab\ncd\n\nef", 5, std::iter::once(range));
        assert_eq!(split(1..4), [(5, 1..2), (6, 0..1)]);
        assert_eq!(split(3..9), [(6, 0..2), (8, 0..2)]);
        assert_eq!(split(2..3), []);
    }

    #[test]
    fn spec_0025_ca_02_marks_that_meet_become_one() {
        let look = layout::Look::Conflict;
        let mut words =
            vec![(1, 4..9, look), (2, 0..3, look), (1, 9..10, look), (1, 4..8, look), (1, 11..12, look)];
        join(&mut words);
        assert_eq!(words, [(1, 4..10, look), (1, 11..12, look), (2, 0..3, look)]);
    }
}
