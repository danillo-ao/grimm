//! The listings of the active project.

use chrono::{Local, TimeZone};
use eframe::egui::text::{LayoutJob, TextFormat};
use eframe::egui::{
    Align, Color32, FontId, Label, Layout, Pos2, Rect, ScrollArea, Stroke, Ui, UiBuilder, pos2, vec2,
};
use grimm_core::contexts::merge::domain::{ConflictedFile, MergeSession, Side, SideCommit, SideState};
use grimm_core::contexts::repository::application::Overview;
use grimm_core::contexts::repository::domain::ChangeKind;

use crate::tokens::*;
use crate::ui::{Button, Icon, Look, icon, text};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Section {
    Conflicts,
    Changes,
    Commits,
    Branches,
    Tags,
    Remotes,
    Stashes,
}

pub const LISTINGS: [Section; 6] = [
    Section::Changes,
    Section::Commits,
    Section::Branches,
    Section::Tags,
    Section::Remotes,
    Section::Stashes,
];

pub struct Row {
    /// What the filter searches, in lower case.
    search: String,
    cells: Vec<LayoutJob>,
}

/// Column titles, and the share of the width each one takes.
type Columns<'a> = [(&'a str, f32)];

const COMMIT_COLUMNS: [(&str, f32); 4] = [("Assunto", 0.5), ("Autor", 0.2), ("Data", 0.17), ("Hash", 0.13)];

impl Section {
    pub fn title(self) -> &'static str {
        match self {
            Self::Conflicts => "Conflitos",
            Self::Changes => "Alterações",
            Self::Commits => "Commits",
            Self::Branches => "Branches",
            Self::Tags => "Tags",
            Self::Remotes => "Remotes",
            Self::Stashes => "Stashes",
        }
    }

    pub fn icon(self) -> Icon {
        match self {
            Self::Conflicts => icon!("conflicts"),
            Self::Changes => icon!("changes"),
            Self::Commits => icon!("commits"),
            Self::Branches => icon!("branches"),
            Self::Tags => icon!("tags"),
            Self::Remotes => icon!("remotes"),
            Self::Stashes => icon!("stashes"),
        }
    }

    fn empty(self) -> &'static str {
        match self {
            Self::Conflicts => "Nenhum arquivo em conflito.",
            Self::Changes => "Nada alterado desde o último commit.",
            Self::Commits => "Este repositório ainda não tem commits.",
            Self::Branches => "Nenhuma branch ainda. A primeira nasce com o primeiro commit.",
            Self::Tags => "Nenhuma tag neste repositório.",
            Self::Remotes => "Nenhum remote configurado.",
            Self::Stashes => "Nenhum stash guardado.",
        }
    }

    fn columns(self) -> &'static Columns<'static> {
        match self {
            Self::Conflicts => &[],
            Self::Changes => &[("Arquivo", 0.5), ("No índice", 0.25), ("Na pasta", 0.25)],
            Self::Commits => &COMMIT_COLUMNS,
            Self::Branches => &[("Nome", 0.4), ("Acompanha", 0.23), ("Último commit", 0.22), ("Data", 0.15)],
            Self::Tags => &[("Nome", 0.4), ("Mensagem", 0.3), ("Data", 0.17), ("Commit", 0.13)],
            Self::Remotes => &[("Nome", 0.3), ("URL", 0.7)],
            Self::Stashes => &[("Mensagem", 0.6), ("Data", 0.2), ("Referência", 0.2)],
        }
    }

    pub fn rows(self, o: &Overview) -> Vec<Row> {
        let row = |search: String, cells: Vec<Cell>| Row {
            search: search.to_lowercase(),
            cells: cells.into_iter().map(|c| c.0).collect(),
        };
        match self {
            Self::Conflicts => Vec::new(),
            Self::Changes => (o.status.changes.iter())
                .map(|c| {
                    let before = c.original_path.as_deref().unwrap_or_default();
                    let mut path = Cell::code(&c.path, TEXT);
                    if !before.is_empty() {
                        path = path.small(&format!("antes {before}"));
                    }
                    row(format!("{} {before}", c.path), vec![path, change(c.staged), change(c.unstaged)])
                })
                .collect(),
            Self::Commits => (o.commits.iter())
                .map(|c| {
                    let subject =
                        c.refs.iter().fold(Cell::text(&c.subject, TEXT), |cell, name| cell.badge(name));
                    row(
                        format!("{} {} {} {}", c.subject, c.author, c.hash, c.refs.join(" ")),
                        vec![
                            subject,
                            Cell::text(&c.author, TEXT_SOFT),
                            Cell::text(&date(c.date), TEXT_SOFT),
                            Cell::code(&c.hash, TEXT_SOFT),
                        ],
                    )
                })
                .collect(),
            Self::Branches => (o.branches.iter())
                .map(|b| {
                    let mut name = Cell::code(&b.name, TEXT);
                    let mut upstream = Cell::text("", TEXT_SOFT);
                    if b.is_current {
                        name = name.small("atual");
                    }
                    if b.is_remote {
                        name = name.small("remota");
                    }
                    if let Some(u) = &b.upstream {
                        upstream = Cell::text(&u.name, TEXT_SOFT);
                        for (shown, note) in [
                            (u.gone, "removida do remote".to_owned()),
                            (u.ahead > 0, format!("{} à frente", u.ahead)),
                            (u.behind > 0, format!("{} atrás", u.behind)),
                        ] {
                            if shown {
                                upstream = upstream.small(&note);
                            }
                        }
                    }
                    let (subject, date) =
                        (Cell::text(&b.subject, TEXT_SOFT), Cell::text(&date(b.date), TEXT_SOFT));
                    row(format!("{} {}", b.name, b.subject), vec![name, upstream, subject, date])
                })
                .collect(),
            Self::Tags => (o.tags.iter())
                .map(|t| {
                    row(
                        format!("{} {}", t.name, t.subject),
                        vec![
                            Cell::code(&t.name, TEXT),
                            Cell::text(&t.subject, TEXT_SOFT),
                            Cell::text(&date(t.date), TEXT_SOFT),
                            Cell::code(&t.commit, TEXT_SOFT),
                        ],
                    )
                })
                .collect(),
            Self::Remotes => (o.remotes.iter())
                .map(|r| {
                    let cells = vec![Cell::code(&r.name, TEXT), Cell::code(&r.url, TEXT_SOFT)];
                    row(format!("{} {}", r.name, r.url), cells)
                })
                .collect(),
            Self::Stashes => (o.stashes.iter())
                .map(|s| {
                    let cells = vec![
                        Cell::text(&s.message, TEXT),
                        Cell::text(&date(s.date), TEXT_SOFT),
                        Cell::code(&s.name, TEXT_SOFT),
                    ];
                    row(s.message.clone(), cells)
                })
                .collect(),
        }
    }
}

/// The text of a table cell, built piece by piece.
struct Cell(LayoutJob);

impl Cell {
    fn piece(text: &str, font_id: FontId, color: Color32) -> Self {
        Self(LayoutJob::single_section(text.into(), TextFormat::simple(font_id, color)))
    }

    fn text(text: &str, color: Color32) -> Self {
        Self::piece(text, ui_font(TEXT_MD, Weight::Regular), color)
    }

    fn code(text: &str, color: Color32) -> Self {
        Self::piece(text, code_font(), color)
    }

    fn small(mut self, text: &str) -> Self {
        let format = TextFormat::simple(ui_font(TEXT_SM, Weight::Regular), TEXT_SOFT);
        self.0.append(text, SPACE_2, format);
        self
    }

    fn badge(mut self, name: &str) -> Self {
        let name = name.trim_start_matches("HEAD -> ").trim_start_matches("tag: ");
        let format = TextFormat {
            background: BG_RAISED,
            expand_bg: 3.0,
            ..TextFormat::simple(ui_font(TEXT_SM, Weight::Regular), TEXT_SOFT)
        };
        self.0.append(name, SPACE_3, format);
        self
    }
}

fn change(kind: Option<ChangeKind>) -> Cell {
    let (text, color) = match kind {
        None => ("", TEXT_SOFT),
        Some(ChangeKind::Added) => ("adicionado", ADDED),
        Some(ChangeKind::Untracked) => ("não rastreado", ADDED),
        Some(ChangeKind::Modified) => ("modificado", MODIFIED),
        Some(ChangeKind::Renamed) => ("renomeado", MODIFIED),
        Some(ChangeKind::Copied) => ("copiado", MODIFIED),
        Some(ChangeKind::TypeChanged) => ("tipo alterado", MODIFIED),
        Some(ChangeKind::Deleted) => ("excluído", TEXT_SOFT),
        Some(ChangeKind::Conflicted) => ("em conflito", CRIMSON),
    };
    Cell::text(text, color)
}

fn date(unix: i64) -> String {
    let date = Local.timestamp_opt(unix, 0).single();
    date.map(|d| d.format("%d/%m/%Y, %H:%M").to_string()).unwrap_or_default()
}

fn blank(ui: &mut Ui, message: &str) {
    ui.add_space(SPACE_4);
    ui.horizontal(|ui| {
        ui.add_space(SPACE_6);
        ui.label(text(message, TEXT_MD, Weight::Regular, TEXT_SOFT));
    });
}

/// A fixed header over rows that are only built while visible. `row` receives the place of each cell.
fn table(
    ui: &mut Ui,
    name: &str,
    columns: &Columns,
    height: f32,
    count: usize,
    mut row: impl FnMut(&mut Ui, usize, &[Rect]),
) {
    let line =
        |ui: &Ui, rect: Rect| ui.painter().hline(rect.x_range(), rect.bottom() - 0.5, Stroke::new(1.0, LINE));
    let cells = |rect: Rect| {
        let mut left = rect.left();
        let split = |(_, share): &(&str, f32)| {
            let cell = Rect::from_min_size(pos2(left, rect.top()), vec2(rect.width() * share, height));
            left = cell.right();
            // Room between one cell and the next.
            cell.with_max_x(cell.right() - SPACE_4)
        };
        columns.iter().map(split).collect::<Vec<_>>()
    };
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        let (head, _) =
            ui.allocate_exact_size(vec2(ui.available_width(), height), eframe::egui::Sense::hover());
        for ((title, _), rect) in columns.iter().zip(cells(head)) {
            cell(ui, rect, |ui| {
                crate::ui::line(ui, text(*title, TEXT_SM, Weight::Medium, TEXT_SOFT));
            });
        }
        line(ui, head);
        ScrollArea::vertical().id_salt(name).auto_shrink([false, true]).show_rows(
            ui,
            height,
            count,
            |ui, visible| {
                for index in visible {
                    ui.push_id(index, |ui| {
                        let size = vec2(ui.available_width(), height);
                        let (rect, _) = ui.allocate_exact_size(size, eframe::egui::Sense::hover());
                        row(ui, index, &cells(rect));
                        line(ui, rect);
                    });
                }
            },
        );
    });
}

fn cell(ui: &mut Ui, rect: Rect, content: impl FnOnce(&mut Ui)) {
    let layout = Layout::left_to_right(Align::Center);
    ui.scope_builder(UiBuilder::new().max_rect(rect).layout(layout), content);
}

/// Text that can be selected and copied, cut where the cell ends.
fn copyable(ui: &mut Ui, rect: Rect, job: LayoutJob) {
    cell(ui, rect, |ui| {
        ui.add(Label::new(job).truncate().selectable(true));
    });
}

/// Where the content of a page starts and ends.
fn page(ui: &mut Ui, content: impl FnOnce(&mut Ui)) {
    let rect = ui.available_rect_before_wrap();
    let inner = Rect::from_min_max(
        Pos2::new(rect.left() + SPACE_6, rect.top()),
        Pos2::new(rect.right() - SPACE_6, rect.bottom()),
    );
    ui.scope_builder(UiBuilder::new().max_rect(inner), content);
}

pub fn listing(ui: &mut Ui, section: Section, rows: &[Row], filter: &str) {
    let filter = filter.trim();
    let wanted = filter.to_lowercase();
    let found: Vec<&Row> = rows.iter().filter(|r| r.search.contains(&wanted)).collect();
    if found.is_empty() {
        let message = if rows.is_empty() {
            section.empty().into()
        } else {
            format!("Nada corresponde a “{filter}”.")
        };
        return blank(ui, &message);
    }
    page(ui, |ui| {
        table(ui, section.title(), section.columns(), 36.0, found.len(), |ui, index, rects| {
            for (job, rect) in found[index].cells.iter().zip(rects) {
                copyable(ui, *rect, job.clone());
            }
        });
    });
}

pub fn commits(ui: &mut Ui, commits: &[SideCommit]) {
    table(ui, "commits", &COMMIT_COLUMNS, 36.0, commits.len(), |ui, index, rects| {
        let c = &commits[index];
        let cells = [
            Cell::text(&c.subject, TEXT),
            Cell::text(&c.author, TEXT_SOFT),
            Cell::text(&date(c.date), TEXT_SOFT),
            Cell::code(&c.hash, TEXT_SOFT),
        ];
        for (cell, rect) in cells.into_iter().zip(rects) {
            copyable(ui, *rect, cell.0);
        }
    });
}

pub enum Choice<'a> {
    Merge(&'a ConflictedFile),
    Take(&'a ConflictedFile, Side),
}

pub fn conflicts<'a>(ui: &mut Ui, session: &'a MergeSession, busy: bool) -> Option<Choice<'a>> {
    if session.files.is_empty() {
        blank(ui, Section::Conflicts.empty());
        return None;
    }
    let state = |state: SideState| match state {
        SideState::Modified => "modificado",
        SideState::Added => "adicionado",
        SideState::Deleted => "excluído",
        SideState::Absent => "ausente",
    };
    let mut choice = None;
    page(ui, |ui| {
        // The buttons have a fixed width; the rest is shared.
        let actions = (360.0 / ui.available_width()).min(0.6);
        let rest = 1.0 - actions;
        let columns = [
            ("Arquivo", rest * 0.56),
            (session.ours_label.as_str(), rest * 0.22),
            (session.theirs_label.as_str(), rest * 0.22),
            ("", actions),
        ];
        table(ui, "Conflitos", &columns, 44.0, session.files.len(), |ui, index, rects| {
            let file = &session.files[index];
            copyable(ui, rects[0], Cell::code(&file.path, TEXT).0);
            copyable(ui, rects[1], Cell::text(state(file.ours), TEXT_SOFT).0);
            copyable(ui, rects[2], Cell::text(state(file.theirs), TEXT_SOFT).0);
            let rect = rects[3].with_max_x(rects[3].right() + SPACE_4);
            let layout = Layout::right_to_left(Align::Center);
            ui.scope_builder(UiBuilder::new().max_rect(rect).layout(layout), |ui| {
                ui.add_enabled_ui(!busy, |ui| {
                    if file.editable && ui.add(Button::text("Resolver").look(Look::Primary)).clicked() {
                        choice = Some(Choice::Merge(file));
                    }
                    if ui.add(Button::text("Aceitar deles")).clicked() {
                        choice = Some(Choice::Take(file, Side::Theirs));
                    }
                    if ui.add(Button::text("Aceitar nosso")).clicked() {
                        choice = Some(Choice::Take(file, Side::Ours));
                    }
                });
            });
        });
    });
    choice
}
