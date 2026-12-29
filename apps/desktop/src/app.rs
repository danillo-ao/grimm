//! The window: projects on the side, the active one on the page, and the open merge over both.

use std::path::{Path, PathBuf};

use eframe::egui::text::{LayoutJob, TextWrapping};
use eframe::egui::{
    self, Align, Align2, CentralPanel, Color32, Context, Event, Frame, Image, Layout, Margin, Panel, Role,
    ScrollArea, Sense, Stroke, StrokeKind, TextEdit, Ui, UiBuilder, ViewportCommand, WidgetInfo, pos2, vec2,
};
use grimm_core::contexts::merge::application::OpenDocument;
use grimm_core::contexts::merge::domain::{ConflictedFile, MergeSession, OperationKind, Side, SideState};
use grimm_core::contexts::repository::application::Overview;
use grimm_core::contexts::repository::domain::Head;

use crate::backend::{self, COMMIT_LIMIT, ProjectView, Reply};
use crate::merge::{MergeView, Outcome, Settings};
use crate::sections::{self, Choice, LISTINGS, Row, Section};
use crate::task::Task;
use crate::tokens::*;
use crate::ui::{Button, Look, Question, confirm, failure, focus_ring, icon, line, paint_icon, strip, text};

struct State {
    root: PathBuf,
    overview: Overview,
    session: MergeSession,
    /// One per section of `LISTINGS`.
    rows: [Vec<Row>; 6],
}

enum Loaded {
    Projects(Vec<ProjectView>),
    /// The last answer. There is no state without an active project.
    Done(Reply<Option<Box<State>>>),
}

struct Opened {
    root: PathBuf,
    path: String,
    document: Reply<OpenDocument>,
}

pub struct App {
    projects: Option<Vec<ProjectView>>,
    state: Option<Box<State>>,
    section: Section,
    /// The next state chooses the section, because the project is another one.
    pick_section: bool,
    filter: String,
    merging: Option<MergeView>,
    failure: Option<String>,
    question: Option<Question<(String, Side)>>,
    settings: Settings,
    load: Task<Loaded>,
    act: Task<Reply<()>>,
    /// What the last action answered, shown once the lists are up to date.
    acted: Option<Reply<()>>,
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

/// The end of the path is what tells projects apart.
fn short_path(root: &Path) -> String {
    let root = root.to_string_lossy();
    let parts: Vec<&str> = root.split(['/', '\\']).collect();
    match parts.as_slice() {
        [_, .., a, b, _] => format!("…/{a}/{b}"),
        _ => root.into(),
    }
}

impl App {
    pub fn new(cc: &eframe::CreationContext) -> Self {
        crate::ui::install(&cc.egui_ctx);
        std::thread::spawn(crate::merge::warm_up);
        let settings = cc.storage.and_then(|s| s.get_string(Settings::KEY)).unwrap_or_default();
        let mut app = Self {
            projects: None,
            state: None,
            section: Section::Changes,
            pick_section: true,
            filter: String::new(),
            merging: None,
            failure: None,
            question: None,
            settings: Settings::parse(&settings),
            load: Task::default(),
            act: Task::default(),
            acted: None,
            open: Task::default(),
            quitting: false,
        };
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
        self.load.start(ctx, move |answer| {
            let read = || {
                let projects = change()?;
                let root = projects.iter().find(|p| p.active).map(|p| p.project.root.clone());
                answer(Loaded::Projects(projects));
                let Some(root) = root else { return Ok(None) };
                let (overview, session) = backend::project_state(&root)?;
                let rows = LISTINGS.map(|section| section.rows(&overview));
                Ok(Some(Box::new(State { root, overview, session, rows })))
            };
            answer(Loaded::Done(read()));
        });
    }

    fn switch(&mut self, ctx: &Context, change: impl FnOnce() -> Reply<Vec<ProjectView>> + Send + 'static) {
        self.filter.clear();
        self.pick_section = true;
        self.load_after(ctx, change);
    }

    fn receive(&mut self, ctx: &Context) {
        while let Some(answer) = self.act.poll() {
            self.acted = Some(answer);
            self.reload(ctx);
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
                        && std::mem::take(&mut self.pick_section)
                    {
                        let conflicts = !state.session.files.is_empty() || state.session.operation.is_some();
                        self.section = if conflicts { Section::Conflicts } else { Section::Changes };
                    }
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

    fn pick_folder(&mut self, ctx: &Context, frame: &eframe::Frame) {
        let dialog = rfd::FileDialog::new().set_title("Abrir projeto Git").set_parent(frame);
        if let Some(path) = dialog.pick_folder() {
            self.switch(ctx, move || backend::open_project(&path));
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
            action: (path.clone(), side),
        });
    }

    fn side(&mut self, ui: &mut Ui, frame: &eframe::Frame) {
        ui.spacing_mut().item_spacing = vec2(SPACE_2, 2.0);
        ui.horizontal(|ui| {
            ui.add_space(SPACE_1);
            let mark = egui::include_image!("../assets/mark.png");
            ui.add(Image::new(mark).fit_to_exact_size(vec2(28.0, 28.0)));
            ui.label(text("Projetos", TEXT_MD, Weight::Semibold, TEXT));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.add(Button::icon(icon!("folder-add"), "Abrir projeto")).clicked() {
                    self.pick_folder(ui.ctx(), frame);
                }
            });
        });
        ui.add_space(SPACE_2);

        let nav = 8.0 * 36.0 + 2.0 * SPACE_3;
        let mut chosen = None;
        ScrollArea::vertical().max_height((ui.available_height() - nav).max(56.0)).show(ui, |ui| {
            for view in self.projects.iter().flatten() {
                ui.push_id(&view.project.root, |ui| match project(ui, view) {
                    Some(ProjectClick::Activate) if !view.active => {
                        chosen = Some((view.project.root.clone(), false))
                    }
                    Some(ProjectClick::Close) => chosen = Some((view.project.root.clone(), true)),
                    _ => {}
                });
            }
        });
        if let Some((root, close)) = chosen {
            let change = if close { backend::close_project } else { backend::activate_project };
            self.switch(ui.ctx(), move || change(&root));
        }
        if self.active().is_none() {
            return;
        }

        ui.add_space(SPACE_3);
        let (rule, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
        ui.painter().rect_filled(rule, 0, LINE);
        ui.add_space(SPACE_3);
        let state = self.current();
        let shown = self.shown();
        let mut picked = None;
        if let Some(state) = state.filter(|s| has_conflicts(&s.session)) {
            let files = state.session.files.len();
            let color = if files > 0 { CRIMSON } else { TEXT_SOFT };
            if section_item(ui, Section::Conflicts, &files.to_string(), color, shown) {
                picked = Some(Section::Conflicts);
            }
        }
        for (index, section) in LISTINGS.into_iter().enumerate() {
            let count = state.map_or(0, |s| s.rows[index].len());
            let more = section == Section::Commits && count == COMMIT_LIMIT as usize;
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
        let Some(active) = self.active() else {
            if let Some(projects) = &self.projects {
                let some = !projects.is_empty();
                if welcome(ui, some) {
                    self.pick_folder(ui.ctx(), frame);
                }
            }
            return;
        };
        let name = active.project.name.clone();
        let shown = self.shown();
        self.head(ui, &name, shown);

        // Taken out so that the page can change the rest of the app while reading it.
        let Some(state) = self
            .state
            .take_if(|s| self.projects.iter().flatten().any(|p| p.active && p.project.root == s.root))
        else {
            if self.failure.is_none() {
                skeleton(ui);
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
        } else if let Some(index) = LISTINGS.iter().position(|s| *s == shown) {
            sections::listing(ui, shown, &state.rows[index], &self.filter);
        }
        self.state = Some(state);
    }

    fn head(&mut self, ui: &mut Ui, name: &str, shown: Section) {
        let head = self.current().map(|s| head_text(&s.overview.status.head)).unwrap_or_default();
        padded(ui, SPACE_4, SPACE_4, |ui| {
            let size = vec2(ui.available_width(), 52.0);
            ui.allocate_ui_with_layout(size, Layout::right_to_left(Align::Center), |ui| {
                if ui.add(Button::icon(icon!("refresh"), "Recarregar")).clicked() {
                    self.reload(ui.ctx());
                }
                if shown != Section::Conflicts {
                    search(ui, &mut self.filter, &format!("Buscar em {}", shown.title().to_lowercase()));
                }
                ui.with_layout(Layout::top_down(Align::Min), |ui| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    line(ui, text(name, TEXT_XL, Weight::Semibold, TEXT));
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
            1 => ("1 arquivo em conflito".into(), CRIMSON),
            _ => (format!("{count} arquivos em conflito"), CRIMSON),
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

enum ProjectClick {
    Activate,
    Close,
}

fn project(ui: &mut Ui, view: &ProjectView) -> Option<ProjectClick> {
    let name = &view.project.name;
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 54.0), Sense::hover());
    let over = ui.rect_contains_pointer(rect);
    let select =
        ui.interact(rect.with_max_x(rect.right() - CONTROL), ui.scope_id().with("select"), Sense::click());
    select.widget_info(|| WidgetInfo::selected(Role::Button, true, view.active, name));
    let fill = match (view.active, over) {
        (true, _) => BG_RAISED,
        (false, true) => BG_HOVER,
        (false, false) => Color32::TRANSPARENT,
    };
    ui.painter().rect_filled(rect, RADIUS, fill);
    let (weight, color) = if view.active { (Weight::Semibold, TEXT) } else { (Weight::Medium, TEXT_SOFT) };
    let path = if view.available { short_path(&view.project.root) } else { "Pasta não encontrada".into() };
    let inner = select.rect.shrink(SPACE_2);
    // Painted, not labels: the button already says the name.
    for (value, font, color, y) in [
        (name.clone(), ui_font(TEXT_MD, weight), color, inner.top()),
        (path, ui_font(TEXT_SM, Weight::Regular), TEXT_SOFT, inner.top() + 19.0),
    ] {
        let mut job = LayoutJob::simple_singleline(value, font, color);
        job.wrap = TextWrapping::truncate_at_width(inner.width());
        ui.painter().galley(pos2(inner.left(), y), ui.painter().layout_job(job), color);
    }
    focus_ring(ui, select.rect.shrink(1.0), &select);
    let select = select.on_hover_text(view.project.root.to_string_lossy());

    // Shown when the pointer or the keyboard gets to it.
    let id = ui.scope_id().with("close");
    let focused = ui.data(|d| d.get_temp(id)).unwrap_or(false);
    let place = egui::Rect::from_center_size(
        pos2(rect.right() - CONTROL / 2.0, rect.center().y),
        vec2(CONTROL, CONTROL),
    );
    let close = ui
        .scope_builder(UiBuilder::new().max_rect(place), |ui| {
            ui.set_opacity(if over || focused { 1.0 } else { 0.0 });
            ui.add(Button::icon(icon!("cancel"), &format!("Fechar {name}")))
        })
        .inner;
    if close.has_focus() != focused {
        ui.data_mut(|d| d.insert_temp(id, close.has_focus()));
        ui.request_repaint();
    }
    if close.clicked() {
        Some(ProjectClick::Close)
    } else {
        select.clicked().then_some(ProjectClick::Activate)
    }
}

fn section_item(ui: &mut Ui, section: Section, count: &str, count_color: Color32, shown: Section) -> bool {
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 34.0), Sense::click());
    let selected = section == shown;
    let name = format!("{} {count}", section.title());
    response.widget_info(|| WidgetInfo::selected(Role::Button, true, selected, name.trim_end()));
    let (fill, color, weight) = match (selected, response.hovered()) {
        (true, _) => (BG_RAISED, TEXT, Weight::Medium),
        (false, true) => (BG_HOVER, TEXT_SOFT, Weight::Regular),
        (false, false) => (Color32::TRANSPARENT, TEXT_SOFT, Weight::Regular),
    };
    let alert = count_color == CRIMSON;
    let y = rect.center().y;
    ui.painter().rect_filled(rect, RADIUS, fill);
    let icon_color = if alert { CRIMSON } else { color };
    paint_icon(ui, section.icon(), pos2(rect.left() + SPACE_2 + 9.0, y), 18.0, icon_color);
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

fn search(ui: &mut Ui, filter: &mut String, label: &str) {
    ui.scope(|ui| {
        let visuals = ui.visuals_mut();
        for state in [&mut visuals.widgets.inactive, &mut visuals.widgets.hovered] {
            state.bg_stroke = Stroke::new(1.0, LINE_STRONG);
        }
        visuals.selection.stroke = Stroke::new(2.0, FOCUS);
        let field = TextEdit::singleline(filter)
            .hint_text(text(label, TEXT_MD, Weight::Regular, TEXT_SOFT))
            .margin(Margin::symmetric(SPACE_3 as i8, 0))
            .min_size(vec2(260.0, CONTROL))
            .align(Align2::LEFT_CENTER);
        let response = ui.add_sized(vec2(260.0, CONTROL), field);
        ui.ctx().accesskit_node_builder(response.id, |node| node.set_label(label));
    });
}

/// Returns whether to choose a folder.
fn welcome(ui: &mut Ui, some_projects: bool) -> bool {
    let (title, body) = if some_projects {
        (
            "Escolha um projeto",
            "O Grimm atua em um projeto por vez. Selecione um na lista ao lado ou abra outro.",
        )
    } else {
        (
            "Abra um projeto Git",
            "Escolha a pasta de um repositório. Ela entra na lista de projetos, e a CLI passa a enxergá-la também.",
        )
    };
    let area = ui.available_rect_before_wrap();
    let block = egui::Rect::from_center_size(area.center(), vec2(440.0_f32.min(area.width() - 48.0), 160.0));
    ui.scope_builder(UiBuilder::new().max_rect(block), |ui| {
        ui.spacing_mut().item_spacing.y = SPACE_3;
        ui.label(text(title, TEXT_LG, Weight::Semibold, TEXT));
        ui.label(text(body, TEXT_MD, Weight::Regular, TEXT_SOFT));
        ui.add_space(SPACE_2);
        ui.add(Button::text("Abrir projeto").look(Look::Primary)).clicked()
    })
    .inner
}

fn skeleton(ui: &mut Ui) {
    padded(ui, SPACE_4, 0.0, |ui| {
        let width = ui.available_width();
        let response = ui.allocate_response(vec2(width, 8.0 * 36.0), Sense::hover());
        response.widget_info(|| WidgetInfo::labeled(Role::Status, true, "Lendo o repositório"));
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
        if returned && !self.busy() && !self.load.is_running() {
            self.reload(&ctx);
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

        if let Some((path, side)) = confirm(&ctx, &mut self.question)
            && let Some(state) = self.current()
        {
            let root = state.root.clone();
            self.act.start(&ctx, move |answer| answer(backend::take_side(&root, &path, side)));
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
