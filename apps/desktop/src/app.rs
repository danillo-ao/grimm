//! The window: projects on the side, the active one on the page, and the open merge over both.

use std::borrow::Borrow;
use std::path::{Path, PathBuf};

use eframe::egui::{
    self, Align, Align2, CentralPanel, Color32, Context, Event, Frame, Layout, Margin, Panel, Role, Sense,
    Stroke, StrokeKind, Ui, UiBuilder, ViewportCommand, WidgetInfo, pos2, vec2,
};
use grimm_core::contexts::github::domain::Profile;
use grimm_core::contexts::merge::application::OpenDocument;
use grimm_core::contexts::merge::domain::{ConflictedFile, MergeSession, OperationKind, Side, SideState};
use grimm_core::contexts::repository::application::Overview;
use grimm_core::contexts::repository::domain::{
    ChangeKind, FileChange, Head, Insights, Stash, StashAction, Summary,
};

use crate::backend::{self, ProjectView, Reply};
use crate::inspector::{Answer, Inspector, Target};
use crate::merge::{MergeView, Outcome, Settings};
use crate::projects::{self, Pick, Switcher};
use crate::sections::{self, Choice, LISTINGS, Picked, Row, Section};
use crate::settings::SettingsPage;
use crate::task::Task;
use crate::tokens::*;
use crate::tree::Tree;
use crate::ui::{
    Button, Look, Prompt, Question, confirm, failure, field, focus_ring, icon, line, paint_icon, prompt,
    strip, text,
};

struct State {
    root: PathBuf,
    overview: Overview,
    summary: Summary,
    session: MergeSession,
    /// How many commits were asked for.
    commit_limit: u32,
    /// One per section of `LISTINGS`.
    rows: [Vec<Row>; 6],
}

enum Loaded {
    Projects(Vec<ProjectView>),
    /// The last answer. There is no state without an active project.
    Done(Reply<Option<Box<State>>>),
}

/// Something only read when its section is on screen.
struct Lazy<T> {
    read: Task<Reply<T>>,
    /// The last answer, kept on screen while a newer one is read.
    value: Option<Reply<T>>,
    fresh: bool,
}

impl<T> Default for Lazy<T> {
    fn default() -> Self {
        Self { read: Task::default(), value: None, fresh: false }
    }
}

impl<T: Send + 'static> Lazy<T> {
    /// `of` is what to read it from: a project or an account.
    fn get<A: ToOwned<Owned: Send + 'static> + ?Sized + 'static>(
        &mut self,
        ctx: &Context,
        of: &A,
        read: impl FnOnce(&A) -> Reply<T> + Send + 'static,
    ) -> Option<&Reply<T>> {
        if !std::mem::replace(&mut self.fresh, true) {
            let of = of.to_owned();
            self.read.start(ctx, move |answer| answer(read(of.borrow())));
        }
        if let Some(value) = self.read.poll() {
            self.value = Some(value);
        }
        self.value.as_ref()
    }
}

struct Opened {
    root: PathBuf,
    path: String,
    document: Reply<OpenDocument>,
}

/// What waits for a confirmation.
enum Act {
    Take(String, Side),
    /// The stash with this hash.
    Stash(String, StashAction),
    /// The changes to take out of the index, or to put in it.
    Move(Vec<FileChange>, bool),
}

/// What waits for a text.
enum Ask {
    SaveStash,
    /// The name of the branch made from the stash with this hash.
    Branch(String),
}

pub struct App {
    projects: Option<Vec<ProjectView>>,
    switcher: Switcher,
    state: Option<Box<State>>,
    section: Section,
    /// Where the next state leads, unless it has conflicts: the project is another one, or a stash was
    /// applied.
    next_section: Option<Section>,
    filter: String,
    merging: Option<MergeView>,
    failure: Option<String>,
    question: Option<Question<Act>>,
    prompt: Option<Prompt<Ask>>,
    tree: Lazy<Tree>,
    insights: Lazy<Insights>,
    /// Of the connected account.
    profile: Lazy<Profile>,
    inspecting: Option<Inspector>,
    /// Of the merge editor.
    settings: Settings,
    config: SettingsPage,
    load: Task<Loaded>,
    act: Task<Reply<()>>,
    /// What the last action answered, shown once the lists are up to date.
    acted: Option<Reply<()>>,
    /// The project that is being fetched, and how it went. Slow, so it does not make the app busy.
    fetch: Task<(PathBuf, Reply<()>)>,
    open: Task<Opened>,
    /// Leaving was confirmed.
    quitting: bool,
}

fn operation_name(operation: OperationKind) -> &'static str {
    match operation {
        OperationKind::Merge => "Merge",
        OperationKind::Rebase => "Rebase",
        OperationKind::CherryPick => "Cherry-pick",
        OperationKind::Revert => "Revert",
    }
}

fn head_text(head: &Head) -> String {
    match head {
        Head::Branch(name) => name.clone(),
        Head::Detached(name) => format!("HEAD solto em {name}"),
        Head::Unborn(name) => format!("{name}, ainda sem commits"),
    }
}

/// Where the current branch is from its upstream, as far as the last fetch knows.
fn sync_text(overview: &Overview) -> Option<String> {
    let current = overview.branches.iter().find(|b| b.is_current)?;
    let Some(upstream) = &current.upstream else { return Some("sem upstream".into()) };
    let name = &upstream.name;
    let state = match (upstream.ahead, upstream.behind) {
        _ if upstream.gone => return Some(format!("{name} foi removida do remote")),
        (ahead, behind) => sections::distance_from(ahead, behind, name),
    };
    let fetched = overview.last_fetch.map(|at| format!(". Última busca em {}", sections::date(at)));
    Some(state + &fetched.unwrap_or_default())
}

impl App {
    pub fn new(cc: &eframe::CreationContext) -> Self {
        crate::ui::install(&cc.egui_ctx);
        std::thread::spawn(crate::merge::warm_up);
        let settings = cc.storage.and_then(|s| s.get_string(Settings::KEY)).unwrap_or_default();
        let config = SettingsPage::new();
        let mut app = Self {
            projects: None,
            switcher: Switcher::default(),
            state: None,
            section: Section::Changes,
            next_section: Some(config.start()),
            filter: String::new(),
            merging: None,
            failure: None,
            question: None,
            prompt: None,
            tree: Lazy::default(),
            insights: Lazy::default(),
            profile: Lazy::default(),
            inspecting: None,
            settings: Settings::parse(&settings),
            config,
            load: Task::default(),
            act: Task::default(),
            fetch: Task::default(),
            acted: None,
            open: Task::default(),
            quitting: false,
        };
        app.config.ask_login(&cc.egui_ctx);
        app.reload(&cc.egui_ctx);
        app
    }

    fn active(&self) -> Option<&ProjectView> {
        self.projects.as_ref()?.iter().find(|p| p.active)
    }

    fn busy(&self) -> bool {
        self.act.is_running() || self.open.is_running() || self.acted.is_some()
    }

    fn reload(&mut self, ctx: &Context) {
        self.load_after(ctx, backend::projects);
    }

    /// Reads everything again after `change`.
    fn load_after(
        &mut self,
        ctx: &Context,
        change: impl FnOnce() -> Reply<Vec<ProjectView>> + Send + 'static,
    ) {
        let commit_limit = self.config.settings.commit_limit;
        self.load.start(ctx, move |answer| {
            let read = || {
                let projects = change()?;
                let root = projects.iter().find(|p| p.active).map(|p| p.project.root.clone());
                answer(Loaded::Projects(projects));
                let Some(root) = root else { return Ok(None) };
                let (overview, summary, session) = backend::project_state(&root, commit_limit)?;
                let rows = LISTINGS.map(|section| section.rows(&overview));
                Ok(Some(Box::new(State { root, overview, summary, session, commit_limit, rows })))
            };
            answer(Loaded::Done(read()));
        });
    }

    fn switch(&mut self, ctx: &Context, change: impl FnOnce() -> Reply<Vec<ProjectView>> + Send + 'static) {
        self.filter.clear();
        self.next_section = Some(self.config.start());
        self.load_after(ctx, change);
    }

    fn receive(&mut self, ctx: &Context) {
        while let Some(answer) = self.act.poll() {
            self.acted = Some(answer);
            self.reload(ctx);
        }
        while let Some((root, answer)) = self.fetch.poll() {
            // The project may have changed during the fetch.
            if self.active().is_some_and(|p| p.project.root == root) {
                if answer.is_err() {
                    self.acted = Some(answer);
                }
                self.reload(ctx);
            }
        }
        while let Some(answer) = self.load.poll() {
            let state = match answer {
                Loaded::Projects(projects) => {
                    self.projects = Some(projects);
                    continue;
                }
                Loaded::Done(state) => state,
            };
            self.failure = None;
            match state {
                Ok(state) => {
                    if let Some(state) = &state
                        && let Some(next) = self.next_section.take()
                    {
                        let conflicts = !state.session.files.is_empty() || state.session.operation.is_some();
                        let failed = matches!(self.acted, Some(Err(_)));
                        if conflicts || !failed {
                            self.section = if conflicts { Section::Conflicts } else { next };
                            self.filter.clear();
                        }
                    }
                    self.outdate(state.as_deref());
                    self.state = state;
                }
                Err(message) => {
                    self.failure = Some(message);
                    self.projects.get_or_insert_default();
                }
            }
            if let Some(Err(message)) = self.acted.take() {
                self.failure = Some(message);
            }
        }
        while let Some(Opened { root, path, document }) = self.open.poll() {
            // The project may have changed while the file was being read.
            let Some(state) = self.state.as_ref().filter(|s| s.root == root) else { continue };
            match document {
                Ok(opened) => {
                    self.failure = None;
                    self.merging = Some(MergeView::new(root, path, opened, &state.session, &self.settings));
                }
                Err(message) => self.failure = Some(message),
            }
        }
    }

    /// Decides what has to be read again now that `next` takes the place of the current state.
    fn outdate(&mut self, next: Option<&State>) {
        let same = self.state.as_deref().zip(next).filter(|(old, new)| old.root == new.root);
        let Some((old, new)) = same else {
            self.tree = Lazy::default();
            self.insights = Lazy::default();
            return;
        };
        self.tree.fresh = false;
        // Going through a year of diffs is slow, and only a new commit or a new day changes the answer.
        let key = |s: &State| (s.overview.commits.first().map(|c| c.hash.clone()), s.summary.end);
        if key(old) != key(new) || matches!(self.insights.value, Some(Err(_))) {
            self.insights.fresh = false;
        }
    }

    fn pick_folder(&mut self, ctx: &Context, frame: &eframe::Frame) {
        let dialog = rfd::FileDialog::new().set_title("Abrir projeto Git").set_parent(frame);
        if let Some(path) = dialog.pick_folder() {
            self.switch(ctx, move || backend::open_project(&path));
        }
    }

    fn pick(&mut self, ctx: &Context, frame: &eframe::Frame, pick: Pick) {
        match pick {
            Pick::Open => self.pick_folder(ctx, frame),
            Pick::Activate(root) => self.switch(ctx, move || backend::activate_project(&root)),
            // The page stays as it is when another project is closed.
            Pick::Close(root) if self.active().is_some_and(|p| p.project.root != root) => {
                self.load_after(ctx, move || backend::close_project(&root));
            }
            Pick::Close(root) => self.switch(ctx, move || backend::close_project(&root)),
        }
    }

    fn ask_take(&mut self, session: &MergeSession, file: &ConflictedFile, side: Side) {
        let (label, state) = match side {
            Side::Ours => (&session.ours_label, file.ours),
            Side::Theirs => (&session.theirs_label, file.theirs),
        };
        let path = &file.path;
        let removes = matches!(state, SideState::Deleted | SideState::Absent);
        self.question = Some(Question {
            title: if removes { "Excluir o arquivo?".into() } else { format!("Aceitar tudo de {label}?") },
            body: if removes {
                format!("{path} não existe em {label}. Aceitar esse lado exclui o arquivo.")
            } else {
                format!(
                    "{path} fica igual ao de {label}. O que só existe no outro lado, ou foi editado à mão no \
                     arquivo, sai do resultado."
                )
            },
            confirm: if removes { "Excluir arquivo" } else { "Aceitar" },
            danger: removes,
            action: Act::Take(path.clone(), side),
        });
    }

    fn ask_stash(&mut self, ctx: &Context, root: &Path, stash: &Stash, action: StashAction) {
        let (hash, message) = (stash.hash.clone(), &stash.message);
        match action {
            StashAction::Branch(value) => {
                self.prompt = Some(Prompt {
                    title: "Criar branch do stash",
                    body: format!(
                        "A branch nasce no commit em que “{message}” foi guardado, com as alterações \
                         aplicadas. O stash sai da lista."
                    ),
                    label: "Nome da branch",
                    confirm: "Criar branch",
                    required: true,
                    value,
                    action: Ask::Branch(hash),
                });
            }
            StashAction::Drop => {
                self.question = Some(Question {
                    title: "Excluir o stash?".into(),
                    body: format!("As alterações guardadas em “{message}” se perdem."),
                    confirm: "Excluir stash",
                    danger: true,
                    action: Act::Stash(hash, action),
                });
            }
            StashAction::Apply | StashAction::Pop => self.run_stash(ctx, root, hash, action),
        }
    }

    /// Only asks when the version in the index would be lost (SPEC-0028).
    fn ask_move(&mut self, ctx: &Context, root: &Path, changes: Vec<FileChange>, staged: bool) {
        let lost: Vec<_> = changes.iter().filter(|change| change.loses_index(staged)).collect();
        let body = match lost.as_slice() {
            [] => return self.run_move(ctx, root, changes, staged),
            [only] => {
                format!("A versão de {} que está no índice não existe na pasta e se perde.", only.path)
            }
            _ => format!(
                "{} arquivos têm no índice uma versão que não existe na pasta. Elas se perdem.",
                lost.len()
            ),
        };
        self.question = Some(Question {
            title: if staged { "Tirar do índice?" } else { "Pôr a exclusão no índice?" }.into(),
            body,
            confirm: if staged { "Tirar do índice" } else { "Pôr no índice" },
            danger: true,
            action: Act::Move(changes, staged),
        });
    }

    fn run_move(&mut self, ctx: &Context, root: &Path, changes: Vec<FileChange>, staged: bool) {
        let root = root.to_owned();
        self.act.start(ctx, move |answer| answer(backend::move_files(&root, &changes, staged)));
    }

    fn run_stash(&mut self, ctx: &Context, root: &Path, hash: String, action: StashAction) {
        // What came back is in the changes, or in the conflicts.
        self.next_section = (action != StashAction::Drop).then_some(Section::Changes);
        let root = root.to_owned();
        self.act.start(ctx, move |answer| answer(backend::run_stash(&root, &hash, &action)));
    }

    fn side(&mut self, ui: &mut Ui, frame: &eframe::Frame) {
        ui.spacing_mut().item_spacing = vec2(SPACE_2, 2.0);
        let area = ui.available_rect_before_wrap();
        let account = if self.config.login.is_some() { SECTION + 2.0 } else { 0.0 };
        let foot = area.with_min_y(area.bottom() - SECTION - account);
        let body = area.with_max_y(foot.top() - SPACE_2);
        ui.scope_builder(UiBuilder::new().max_rect(body), |ui| self.projects_and_sections(ui, frame));
        ui.scope_builder(UiBuilder::new().max_rect(foot), |ui| {
            if self.config.login.is_some() && section_item(ui, Section::Profile, "", TEXT_SOFT, self.section)
            {
                self.section = Section::Profile;
                self.next_section = None;
                self.profile.fresh = false;
            }
            let news = self.config.news();
            if section_item(ui, Section::Settings, &news, TEXT, self.section) {
                self.section = Section::Settings;
                // A project that is still being read must not take the page.
                self.next_section = None;
                self.config.open(ui.ctx());
            }
        });
    }

    fn projects_and_sections(&mut self, ui: &mut Ui, frame: &eframe::Frame) {
        let picked = self.projects.as_ref().and_then(|projects| self.switcher.show(ui, projects));
        if let Some(pick) = picked {
            self.pick(ui.ctx(), frame, pick);
        }
        if self.active().is_none() {
            return;
        }
        ui.add_space(SPACE_4);
        let state = self.current();
        let shown = self.shown();
        let mut picked = None;
        if let Some(state) = state.filter(|s| has_conflicts(&s.session)) {
            let files = state.session.files.len();
            let color = if files > 0 { ALERT } else { TEXT_SOFT };
            if section_item(ui, Section::Conflicts, &files.to_string(), color, shown) {
                picked = Some(Section::Conflicts);
            }
        }
        for section in [Section::Summary, Section::Insights, Section::Tree] {
            if section_item(ui, section, "", TEXT_SOFT, shown) {
                picked = Some(section);
            }
        }
        for (index, section) in LISTINGS.into_iter().enumerate() {
            let count = state.map_or(0, |s| s.rows[index].len());
            let more = section == Section::Commits && state.is_some_and(|s| count == s.commit_limit as usize);
            let count = state.map_or(String::new(), |_| format!("{count}{}", if more { "+" } else { "" }));
            if section_item(ui, section, &count, TEXT_SOFT, shown) {
                picked = Some(section);
            }
        }
        if let Some(section) = picked {
            self.section = section;
            self.filter.clear();
        }
    }

    /// What is on screen always belongs to the active project.
    fn current(&self) -> Option<&State> {
        let active = self.active()?;
        self.state.as_deref().filter(|s| s.root == active.project.root)
    }

    fn shown(&self) -> Section {
        match (self.section, self.current()) {
            (Section::Conflicts, Some(state)) if !has_conflicts(&state.session) => Section::Changes,
            (section, _) => section,
        }
    }

    fn page(&mut self, ui: &mut Ui, frame: &eframe::Frame) {
        if let Some(message) = &self.failure {
            let mut dismissed = false;
            padded(ui, SPACE_4, 0.0, |ui| dismissed = failure(ui, message));
            if dismissed {
                self.failure = None;
            }
        }
        if self.section == Section::Settings {
            self.config.show(ui);
            // The list follows the new limit.
            let limit = self.config.settings.commit_limit;
            if self.state.as_ref().is_some_and(|s| s.commit_limit != limit) && !self.load.is_running() {
                self.reload(ui.ctx());
            }
            return;
        }
        if let (Section::Profile, Some(login)) = (self.section, self.config.login.clone()) {
            self.account(ui, &login);
            return;
        }
        if self.active().is_none() {
            if let Some(pick) = self.projects.as_ref().and_then(|projects| projects::welcome(ui, projects)) {
                self.pick(ui.ctx(), frame, pick);
            }
            return;
        }
        let shown = self.shown();
        self.head(ui, shown);

        // Taken out so that the page can change the rest of the app while reading it.
        let Some(state) = self
            .state
            .take_if(|s| self.projects.iter().flatten().any(|p| p.active && p.project.root == s.root))
        else {
            if self.failure.is_none() {
                skeleton(ui, "Lendo o repositório");
            }
            return;
        };
        self.operation(ui, &state);
        if shown == Section::Conflicts {
            match sections::conflicts(ui, &state.session, self.busy()) {
                Some(Choice::Merge(file)) => {
                    let (root, path) = (state.root.clone(), file.path.clone());
                    let whitespace = self.settings.whitespace;
                    self.open.start(ui.ctx(), move |answer| {
                        let document = backend::open_conflict(&root, &path, whitespace);
                        answer(Opened { root, path, document });
                    });
                }
                Some(Choice::Take(file, side)) => self.ask_take(&state.session, file, side),
                None => {}
            }
        } else if shown == Section::Summary {
            crate::summary::show(ui, &state.summary);
        } else if shown == Section::Insights {
            match self.insights.get(ui.ctx(), state.root.as_path(), backend::insights) {
                None => skeleton(ui, "Lendo o repositório"),
                Some(Ok(insights)) => crate::insights::show(ui, insights),
                Some(Err(message)) => sections::blank(ui, message),
            }
        } else if shown == Section::Tree {
            match self.tree.get(ui.ctx(), state.root.as_path(), backend::tree) {
                None => skeleton(ui, "Lendo o repositório"),
                Some(Ok(tree)) => {
                    if let Some(hash) = tree.show(ui, &self.filter) {
                        self.inspecting = Some(Inspector::new(ui.ctx(), &state.root, Target::Commit(hash)));
                    }
                }
                Some(Err(message)) => sections::blank(ui, message),
            }
        } else if let Some(index) = LISTINGS.iter().position(|s| *s == shown) {
            let rows = &state.rows[index];
            if shown == Section::Stashes {
                let stashes = &state.overview.stashes;
                let choice = sections::stashes(ui, rows, stashes, &self.filter, self.busy());
                if let Some((stash, action)) = choice {
                    self.ask_stash(ui.ctx(), &state.root, stash, action);
                }
            } else {
                let (overview, filter) = (&state.overview, &self.filter);
                let target = match shown {
                    Section::Commits => sections::commit_listing(ui, rows, &overview.commits, filter),
                    Section::Tags => sections::tags(ui, rows, &overview.tags, filter),
                    Section::Branches => sections::branches(ui, rows, overview, filter),
                    Section::Changes => match sections::changes(ui, rows, overview, filter, self.busy()) {
                        Some(Picked::Open(change, _)) if change.unstaged == Some(ChangeKind::Conflicted) => {
                            self.section = Section::Conflicts;
                            self.filter.clear();
                            None
                        }
                        Some(Picked::Open(change, staged)) => {
                            Some(Target::Change { change: change.clone(), staged })
                        }
                        Some(Picked::Move(changes, staged)) => {
                            self.ask_move(ui.ctx(), &state.root, changes, staged);
                            None
                        }
                        None => None,
                    },
                    _ => {
                        sections::listing(ui, shown, rows, filter, 0.0, |_, _| {});
                        None
                    }
                };
                if let Some(target) = target {
                    self.inspecting = Some(Inspector::new(ui.ctx(), &state.root, target));
                }
            }
        }
        self.state = Some(state);
    }

    fn account(&mut self, ui: &mut Ui, login: &str) {
        let reading = self.profile.read.is_running();
        let known = self.profile.value.as_ref().and_then(|p| p.as_ref().ok());
        let mut again = false;
        padded(ui, SPACE_4, SPACE_4, |ui| again = crate::profile::head(ui, login, known, reading));
        if again {
            self.profile.fresh = false;
        }
        match self.profile.get(ui.ctx(), login, backend::github_profile) {
            None => skeleton(ui, "Consultando o GitHub"),
            Some(Ok(profile)) => crate::profile::show(ui, profile),
            Some(Err(message)) => sections::blank(ui, message),
        }
    }

    fn head(&mut self, ui: &mut Ui, shown: Section) {
        let head = self.current().map(|s| {
            let head = head_text(&s.overview.status.head);
            sync_text(&s.overview).map(|sync| format!("{head}, {sync}")).unwrap_or(head)
        });
        let mut head = head.unwrap_or_default();
        if self.fetch.is_running() {
            head = format!("Buscando dos remotes. {head}");
        }
        // Git refuses to put conflicts away.
        let can_save = !self.busy()
            && self
                .current()
                .is_some_and(|s| !s.overview.status.changes.is_empty() && s.session.files.is_empty());
        padded(ui, SPACE_4, SPACE_4, |ui| {
            let size = vec2(ui.available_width(), 52.0);
            ui.allocate_ui_with_layout(size, Layout::right_to_left(Align::Center), |ui| {
                if ui.add(Button::icon(icon!("refresh"), "Recarregar")).clicked() {
                    self.reload(ui.ctx());
                }
                let fetchable = self.current().filter(|s| !s.overview.remotes.is_empty());
                if let Some(root) = fetchable.map(|s| s.root.clone()) {
                    ui.add_enabled_ui(!self.fetch.is_running(), |ui| {
                        if ui.add(Button::icon(icon!("fetch"), "Buscar dos remotes")).clicked() {
                            self.fetch.start(ui.ctx(), move |answer| {
                                let result = backend::fetch(&root);
                                answer((root.clone(), result));
                            });
                        }
                    });
                }
                if !matches!(shown, Section::Conflicts | Section::Summary | Section::Insights) {
                    let label = format!("Buscar em {}", shown.title().to_lowercase());
                    field(ui, &mut self.filter, &label, &label, 260.0);
                }
                if shown == Section::Stashes {
                    ui.add_enabled_ui(can_save, |ui| {
                        if ui.add(Button::text("Guardar alterações")).clicked() {
                            self.prompt = Some(Prompt {
                                title: "Guardar alterações",
                                body: "Tudo o que está em Alterações vai para um stash, inclusive arquivos \
                                       não rastreados, e a pasta volta ao último commit."
                                    .into(),
                                label: "Mensagem (opcional)",
                                confirm: "Guardar",
                                required: false,
                                value: String::new(),
                                action: Ask::SaveStash,
                            });
                        }
                    });
                }
                ui.with_layout(Layout::top_down(Align::Min), |ui| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    line(ui, text(shown.title(), TEXT_XL, Weight::Semibold, TEXT));
                    line(ui, text(head, TEXT_MD, Weight::Regular, TEXT_SOFT));
                });
            });
        });
    }

    fn operation(&mut self, ui: &mut Ui, state: &State) {
        let session = &state.session;
        let Some(operation) = session.operation else { return };
        let name = operation_name(operation);
        let count = session.files.len();
        let (progress, color) = match count {
            0 => ("Todos os conflitos foram resolvidos".into(), TEXT),
            1 => ("1 arquivo em conflito".into(), ALERT),
            _ => (format!("{count} arquivos em conflito"), ALERT),
        };
        let mut finish = false;
        padded(ui, 0.0, SPACE_4, |ui| {
            strip(ui, 44.0, LINE, |ui| {
                if count == 0 {
                    ui.add_enabled_ui(!self.busy(), |ui| {
                        let label = format!("Concluir {}", name.to_lowercase());
                        finish = ui.add(Button::text(&label).look(Look::Primary)).clicked();
                    });
                }
                ui.with_layout(Layout::top_down(Align::Min), |ui| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    let title = format!("{name} de {} em {}", session.theirs_label, session.ours_label);
                    line(ui, text(title, TEXT_MD, Weight::Semibold, TEXT));
                    line(ui, text(progress, TEXT_MD, Weight::Regular, color));
                });
            });
        });
        if finish {
            let root = state.root.clone();
            self.act.start(ui.ctx(), move |answer| answer(backend::finish_operation(&root)));
        }
    }
}

fn has_conflicts(session: &MergeSession) -> bool {
    !session.files.is_empty() || session.operation.is_some()
}

/// Height of a section in the side.
pub const SECTION: f32 = 34.0;

fn section_item(ui: &mut Ui, section: Section, count: &str, count_color: Color32, shown: Section) -> bool {
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), SECTION), Sense::click());
    let selected = section == shown;
    let name = format!("{} {count}", section.title());
    response.widget_info(|| WidgetInfo::selected(Role::Button, true, selected, name.trim_end()));
    let (fill, color, weight) = match (selected, response.hovered()) {
        (true, _) => (BG_RAISED, TEXT, Weight::Medium),
        (false, true) => (BG_HOVER, TEXT_SOFT, Weight::Regular),
        (false, false) => (Color32::TRANSPARENT, TEXT_SOFT, Weight::Regular),
    };
    let alert = count_color == ALERT;
    let y = rect.center().y;
    ui.painter().rect_filled(rect, RADIUS, fill);
    let center = pos2(rect.left() + SPACE_2 + 9.0, y);
    if selected {
        // The icon of the app in small: cream on a red tile.
        let tile = egui::Rect::from_center_size(center, vec2(26.0, 26.0));
        ui.painter().rect_filled(tile, 4, PRIMARY);
    }
    let icon_color = match (selected, alert) {
        (true, _) => ON_PRIMARY,
        (false, true) => ALERT,
        (false, false) => color,
    };
    paint_icon(ui, section.icon(), center, 18.0, icon_color);
    let left = pos2(rect.left() + SPACE_2 + 18.0 + SPACE_3, y);
    ui.painter().text(left, Align2::LEFT_CENTER, section.title(), ui_font(TEXT_MD, weight), color);
    let weight = if alert { Weight::Semibold } else { Weight::Regular };
    let right = pos2(rect.right() - SPACE_2, y);
    ui.painter().text(right, Align2::RIGHT_CENTER, count, ui_font(TEXT_SM, weight), count_color);
    focus_ring(ui, rect.shrink(1.0), &response);
    response.clicked()
}

/// The page's side margins, with room above and below.
fn padded(ui: &mut Ui, top: f32, bottom: f32, content: impl FnOnce(&mut Ui)) {
    let margin = Margin { left: SPACE_6 as i8, right: SPACE_6 as i8, top: top as i8, bottom: bottom as i8 };
    Frame::new().inner_margin(margin).show(ui, content);
}

fn skeleton(ui: &mut Ui, label: &str) {
    padded(ui, SPACE_4, 0.0, |ui| {
        let width = ui.available_width();
        let response = ui.allocate_response(vec2(width, 8.0 * 36.0), Sense::hover());
        response.widget_info(|| WidgetInfo::labeled(Role::Status, true, label));
        for row in 0..8 {
            let share = if row % 2 == 0 { 0.7 } else { 1.0 };
            let top = response.rect.min + vec2(0.0, row as f32 * 36.0);
            let bar = egui::Rect::from_min_size(top, vec2(width * share, 20.0));
            ui.painter().rect(bar, RADIUS, BG_RAISED, Stroke::NONE, StrokeKind::Inside);
        }
    });
}

impl eframe::App for App {
    /// Unlike `ui`, it also runs while the window is covered or minimized, and closing it then must
    /// ask too.
    // shortcut: Quit from the Dock and logging out skip this, handle applicationShouldTerminate when winit exposes it
    fn logic(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        if ctx.input(|i| i.viewport().close_requested())
            && !self.quitting
            && let Some(merge) = self.merging.as_mut().filter(|m| m.is_dirty())
        {
            merge.ask_to_leave(Outcome::Quit);
            for command in
                [ViewportCommand::CancelClose, ViewportCommand::Minimized(false), ViewportCommand::Focus]
            {
                ctx.send_viewport_cmd(command);
            }
        }
    }

    fn ui(&mut self, ui: &mut Ui, frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.receive(&ctx);
        let login = self.config.login.clone();
        self.config.tick(&ctx);
        if self.config.login != login {
            self.profile = Lazy::default();
            if self.section == Section::Profile && self.config.login.is_none() {
                self.section = Section::Changes;
            }
        }

        if let Some(merge) = &mut self.merging {
            match merge.show(ui, &mut self.settings) {
                None => {}
                Some(Outcome::Close) => self.merging = None,
                Some(Outcome::Resolved) => {
                    self.merging = None;
                    self.reload(&ctx);
                }
                Some(Outcome::Quit) => {
                    self.quitting = true;
                    ctx.send_viewport_cmd(ViewportCommand::Close);
                }
            }
            return;
        }

        // Another program may have changed the repository meanwhile.
        let returned = ctx.input(|i| i.events.contains(&Event::WindowFocused(true)));
        if returned {
            // The CLI may have changed them.
            self.config.read();
            self.config.ask_login(&ctx);
            if self.config.settings.reload_on_focus && !self.busy() && !self.load.is_running() {
                self.reload(&ctx);
            }
        }

        Panel::left("side")
            .exact_size(264.0)
            .resizable(false)
            .frame(Frame::new().fill(BG_SIDE).inner_margin(SPACE_3))
            .show(ui, |ui| self.side(ui, frame));
        CentralPanel::default().frame(Frame::new().fill(BG)).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            self.page(ui, frame);
        });

        let (confirmed, answered) = (confirm(&ctx, &mut self.question), prompt(&ctx, &mut self.prompt));
        let answer = self.inspecting.as_mut().and_then(|inspector| inspector.show(&ctx));
        let Some(root) = self.current().map(|s| s.root.clone()) else { return };
        match answer {
            Some(Answer::Close) => self.inspecting = None,
            Some(Answer::Open(target)) => self.inspecting = Some(Inspector::new(&ctx, &root, target)),
            None => {}
        }
        match confirmed {
            Some(Act::Take(path, side)) => {
                let root = root.clone();
                self.act.start(&ctx, move |answer| answer(backend::take_side(&root, &path, side)));
            }
            Some(Act::Stash(hash, action)) => self.run_stash(&ctx, &root, hash, action),
            Some(Act::Move(changes, staged)) => self.run_move(&ctx, &root, changes, staged),
            None => {}
        }
        match answered {
            Some((Ask::SaveStash, message)) => {
                self.act.start(&ctx, move |answer| answer(backend::save_changes(&root, &message)));
            }
            Some((Ask::Branch(hash), name)) => {
                self.run_stash(&ctx, &root, hash, StashAction::Branch(name));
            }
            None => {}
        }
    }

    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        storage.set_string(Settings::KEY, self.settings.to_json());
    }

    /// Scroll positions and open menus are not worth keeping.
    fn persist_egui_memory(&self) -> bool {
        false
    }
}
