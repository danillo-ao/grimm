//! The listings of the active project.

mod branches;
mod changes;

use std::path::Path;

use chrono::{Datelike, Local, TimeZone};
use eframe::egui::text::{LayoutJob, TextFormat};
use eframe::egui::{
    Align, Color32, CornerRadius, FontId, Image, Label, Layout, Pos2, Rect, Response, RichText, Role,
    ScrollArea, Sense, Stroke, StrokeKind, Ui, UiBuilder, Vec2, WidgetInfo, pos2, vec2,
};
use grimm_core::contexts::merge::domain::{
    ConflictedFile, MergeSession, Obstacle, Side, SideCommit, SideState,
};
use grimm_core::contexts::repository::application::Overview;
use grimm_core::contexts::repository::domain::{ChangeKind, Commit, Distance, Stash, StashAction, Tag};

use crate::inspector::Target;
use crate::projects::short_path;
use crate::tokens::*;
pub use branches::show as branches;
pub use changes::{Picked, show as changes};

use crate::ui::{Button, Icon, Look, focus_ring, group, icon, menu_item, popover, text};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Section {
    Conflicts,
    Summary,
    Insights,
    Changes,
    Tree,
    Commits,
    Branches,
    Tags,
    Remotes,
    Stashes,
    /// About the account and the app, not the project.
    Profile,
    Settings,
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
    /// The branches and tags that point to it or, in a branch, what sets it apart.
    refs: Vec<String>,
}

#[derive(Clone, Copy)]
pub enum Width {
    Fixed(f32),
    /// A share of what the fixed ones leave, and the most it takes.
    Share(f32, f32),
}
use Width::{Fixed, Share};

type Columns<'a> = [(&'a str, Width)];

const ANY: f32 = f32::INFINITY;
/// Room for `29/12, 10:05` and for a hash of nine digits.
const DATE: Width = Fixed(104.0);
const HASH_WIDTH: Width = Fixed(88.0);

/// Room for one icon at the end of a row.
pub const ICON_ACTION: f32 = CONTROL + SPACE_4;

pub const COMMIT_COLUMNS: [(&str, Width); 4] =
    [("Assunto", Share(0.76, ANY)), ("Autor", Share(0.24, 200.0)), ("Data", DATE), ("Hash", HASH_WIDTH)];

impl Section {
    pub fn title(self) -> &'static str {
        match self {
            Self::Conflicts => "Conflitos",
            Self::Summary => "Resumo",
            Self::Insights => "Análises",
            Self::Tree => "Árvore",
            Self::Changes => "Alterações",
            Self::Commits => "Commits",
            Self::Branches => "Branches",
            Self::Tags => "Tags",
            Self::Remotes => "Remotes",
            Self::Stashes => "Stashes",
            Self::Profile => "Perfil do GitHub",
            Self::Settings => "Configurações",
        }
    }

    pub fn icon(self) -> Icon {
        match self {
            Self::Conflicts => icon!("conflicts"),
            Self::Summary => icon!("summary"),
            Self::Insights => icon!("insights"),
            Self::Tree => icon!("tree"),
            Self::Changes => icon!("changes"),
            Self::Commits => icon!("commits"),
            Self::Branches => icon!("branches"),
            Self::Tags => icon!("tags"),
            Self::Remotes => icon!("remotes"),
            Self::Stashes => icon!("stashes"),
            Self::Profile => icon!("profile"),
            Self::Settings => icon!("settings"),
        }
    }

    fn empty(self) -> &'static str {
        match self {
            Self::Conflicts => "Nenhum arquivo em conflito.",
            Self::Summary | Self::Insights | Self::Tree | Self::Profile | Self::Settings => "",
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
            Self::Conflicts
            | Self::Summary
            | Self::Insights
            | Self::Tree
            | Self::Changes
            | Self::Tags
            | Self::Profile
            | Self::Settings => &[],
            Self::Commits => &COMMIT_COLUMNS,
            Self::Branches => &branches::COLUMNS,
            Self::Remotes => &[("Nome", Share(0.3, 240.0)), ("URL", Share(0.7, ANY))],
            Self::Stashes => &[("Mensagem", Share(1.0, ANY)), ("Data", DATE), ("Referência", Fixed(104.0))],
        }
    }

    pub fn rows(self, o: &Overview) -> Vec<Row> {
        let row = |search: String, cells: Vec<Cell>| Row {
            search: search.to_lowercase(),
            cells: cells.into_iter().map(|c| c.0).collect(),
            refs: Vec::new(),
        };
        match self {
            Self::Conflicts
            | Self::Summary
            | Self::Insights
            | Self::Tree
            | Self::Profile
            | Self::Settings => Vec::new(),
            Self::Changes => (o.status.changes.iter())
                .map(|c| {
                    let before = c.original_path.as_deref().unwrap_or_default();
                    // A file may have a row for each part, so they are built on screen (SPEC-0027).
                    row(format!("{} {before}", c.path), Vec::new())
                })
                .collect(),
            Self::Commits => (o.commits.iter())
                .map(|c| {
                    let cells = vec![
                        Cell::text(&c.subject, TEXT),
                        Cell::text(&c.author, TEXT_SOFT),
                        Cell::text(&short_date(c.date), TEXT_SOFT),
                        Cell::hash(&c.hash),
                    ];
                    let search = format!("{} {} {} {}", c.subject, c.author, c.hash, c.refs.join(" "));
                    Row { refs: c.refs.clone(), ..row(search, cells) }
                })
                .collect(),
            Self::Branches => (o.branches.iter())
                .map(|b| {
                    let mut upstream = Cell::text("", TEXT_SOFT);
                    if let Some(u) = &b.upstream {
                        // The name of the branch is already in the row: the remote is enough.
                        let remote = u.name.strip_suffix(&b.name).and_then(|r| r.strip_suffix('/'));
                        let name = remote.unwrap_or(&u.name);
                        upstream = if u.gone {
                            Cell::text(&format!("removida de {name}"), TEXT)
                        } else {
                            let even = (u.ahead, u.behind) == (0, 0);
                            Cell::text(
                                &distance_from(u.ahead, u.behind, name),
                                if even { TEXT_SOFT } else { TEXT },
                            )
                        };
                    } else if !b.is_remote {
                        upstream = Cell::text("sem upstream", TEXT_SOFT);
                    }
                    let default = o.default_branch.as_ref().is_some_and(|name| b.is_default(name));
                    let marks = [(b.is_current, "atual"), (default, "padrão"), (b.is_remote, "remota")];
                    let cells = vec![
                        Cell::code(&b.name, TEXT),
                        Cell::text(&b.subject, TEXT_SOFT),
                        upstream,
                        Cell::hash(&b.hash),
                    ];
                    Row {
                        refs: marks.iter().filter(|(on, _)| *on).map(|(_, mark)| (*mark).into()).collect(),
                        ..row(format!("{} {} {}", b.name, b.subject, b.hash), cells)
                    }
                })
                .collect(),
            Self::Tags => (o.tags.iter())
                .map(|t| {
                    row(
                        format!("{} {}", t.name, t.subject),
                        vec![
                            Cell::piece(&t.name, ui_font(TEXT_MD, Weight::Semibold), TEXT),
                            Cell::text(&t.subject, TEXT_SOFT),
                            Cell::text(&short_date(t.date), TEXT_SOFT),
                            Cell::hash(&t.commit),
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
                        Cell::text(&short_date(s.date), TEXT_SOFT),
                        Cell::code(&s.name, TEXT_SOFT),
                    ];
                    row(s.message.clone(), cells)
                })
                .collect(),
        }
    }
}

/// How far a branch is from another one.
pub fn distance(ahead: u32, behind: u32) -> String {
    match (ahead, behind) {
        (0, 0) => "em dia".into(),
        (_, 0) => format!("{ahead} à frente"),
        (0, _) => format!("{behind} atrás"),
        _ => format!("{ahead} à frente e {behind} atrás"),
    }
}

pub fn distance_from(ahead: u32, behind: u32, name: &str) -> String {
    let word = if (ahead, behind) == (0, 0) { "com" } else { "de" };
    format!("{} {word} {name}", distance(ahead, behind))
}

/// The text of a table cell, built piece by piece.
pub struct Cell(pub LayoutJob);

impl Cell {
    fn piece(text: &str, font_id: FontId, color: Color32) -> Self {
        Self(LayoutJob::single_section(text.into(), TextFormat::simple(font_id, color)))
    }

    pub fn text(text: &str, color: Color32) -> Self {
        Self::piece(text, ui_font(TEXT_MD, Weight::Regular), color)
    }

    pub fn code(text: &str, color: Color32) -> Self {
        Self::piece(text, code_font(), color)
    }

    /// The same commit has the same color in every list, however short its hash is.
    pub fn hash(hash: &str) -> Self {
        let digit = hash.chars().next().and_then(|c| c.to_digit(16));
        Self::code(hash, digit.map_or(TEXT_SOFT, |d| HASH[d as usize]))
    }

    pub fn small(mut self, text: &str) -> Self {
        let format = TextFormat::simple(ui_font(TEXT_SM, Weight::Regular), TEXT_SOFT);
        self.0.append(text, SPACE_2, format);
        self
    }

    /// Goes on with the main text of the cell.
    pub fn then(mut self, text: &str, color: Color32) -> Self {
        self.0.append(text, SPACE_3, TextFormat::simple(ui_font(TEXT_MD, Weight::Regular), color));
        self
    }
}

struct Pill {
    tag: bool,
    name: LayoutJob,
    width: f32,
    /// The names it stands for, when it is a count.
    rest: Option<String>,
}

/// The branches and tags of a commit. Measured before they are drawn, so that the subject gives them room.
pub struct Pills {
    pills: Vec<Pill>,
    pub width: f32,
}

impl Pills {
    const EDGE: f32 = 6.0;
    const ICON: f32 = 14.0;
    /// The longest one, and what a count takes.
    const MOST: f32 = 200.0;
    const COUNT: f32 = 40.0;

    /// `refs` are as Git writes them: `HEAD -> main`, `tag: v1`, `origin/main`.
    pub fn new(ui: &Ui, refs: &[String], room: f32) -> Self {
        let plain = |name: &str| name.trim_start_matches("HEAD -> ").trim_start_matches("tag: ").to_owned();
        let measure = |tag: bool, name: String, color: Color32| {
            let name = Cell::piece(&name, ui_font(TEXT_SM, Weight::Regular), color).0;
            let text = ui.painter().layout_job(name.clone()).size().x.ceil();
            let icon = if tag { Self::ICON + SPACE_1 } else { 0.0 };
            Pill { tag, name, width: text + icon + 2.0 * Self::EDGE, rest: None }
        };
        let mut all = Self { pills: Vec::new(), width: 0.0 };
        for (index, name) in refs.iter().enumerate() {
            // Where the person is stands out.
            let color = if name.starts_with("HEAD") { TEXT } else { TEXT_SOFT };
            let mut pill = measure(name.starts_with("tag: "), plain(name), color);
            let more = if index + 1 < refs.len() { Self::COUNT } else { 0.0 };
            let left = (room - all.width - more).max(0.0);
            if index == 0 {
                pill.width = pill.width.min(left);
            }
            pill.width = pill.width.min(Self::MOST);
            if pill.width > left {
                let names: Vec<_> = refs[index..].iter().map(|name| plain(name)).collect();
                pill = measure(false, format!("+{}", names.len()), TEXT_SOFT);
                pill.rest = Some(names.join("\n"));
                all.push(pill);
                break;
            }
            all.push(pill);
        }
        all
    }

    fn push(&mut self, pill: Pill) {
        self.width += pill.width + SPACE_1;
        self.pills.push(pill);
    }

    pub fn show(self, ui: &mut Ui) {
        let (area, _) = ui.allocate_exact_size(vec2(self.width, CODE_LINE), Sense::hover());
        // On its own, so that what is placed by hand does not push what comes next.
        let ui = &mut ui.new_child(UiBuilder::new().max_rect(area));
        let mut left = area.left();
        for pill in self.pills {
            let rect = Rect::from_min_size(pos2(left, area.top()), vec2(pill.width, CODE_LINE));
            left = rect.right() + SPACE_1;
            ui.painter().rect_filled(rect, 4.0, BG_RAISED);
            let mut inside = rect.shrink2(vec2(Self::EDGE, 0.0));
            if pill.tag {
                let center = pos2(inside.left() + Self::ICON / 2.0, rect.center().y);
                let size = Vec2::splat(Self::ICON);
                let image = Image::new(icon!("tags")).fit_to_exact_size(size).tint(TEXT_SOFT);
                ui.put(Rect::from_center_size(center, size), image.alt_text("Tag"));
                inside.min.x += Self::ICON + SPACE_1;
            }
            cell(ui, inside, |ui| {
                let name = ui.add(Label::new(pill.name).truncate());
                if let Some(rest) = pill.rest {
                    name.on_hover_text(rest);
                }
            });
        }
    }
}

/// How a kind of change is called and colored.
pub fn change_look(kind: ChangeKind) -> (&'static str, Color32) {
    match kind {
        ChangeKind::Added => ("adicionado", ADDED),
        ChangeKind::Untracked => ("não rastreado", ADDED),
        ChangeKind::Modified => ("modificado", MODIFIED),
        ChangeKind::Renamed => ("renomeado", MODIFIED),
        ChangeKind::Copied => ("copiado", MODIFIED),
        ChangeKind::TypeChanged => ("tipo alterado", MODIFIED),
        ChangeKind::Deleted => ("excluído", TEXT_SOFT),
        ChangeKind::Conflicted => ("em conflito", ALERT),
    }
}

pub fn date(unix: i64) -> String {
    let date = Local.timestamp_opt(unix, 0).single();
    date.map(|d| d.format("%d/%m/%Y, %H:%M").to_string()).unwrap_or_default()
}

/// The time or, when it is not from this year, the year.
pub fn short_date(unix: i64) -> String {
    let date = Local.timestamp_opt(unix, 0).single();
    let format = |year| if year == Local::now().year() { "%d/%m, %H:%M" } else { "%d/%m/%Y" };
    date.map(|d| d.format(format(d.year())).to_string()).unwrap_or_default()
}

pub fn blank(ui: &mut Ui, message: &str) {
    ui.add_space(SPACE_4);
    ui.horizontal(|ui| {
        ui.add_space(SPACE_6);
        ui.label(text(message, TEXT_MD, Weight::Regular, TEXT_SOFT));
    });
}

/// What each column takes of `width`. One that reaches its limit leaves the rest to the others.
fn widths(columns: &Columns, width: f32) -> Vec<f32> {
    let fixed = |(_, own): &(&str, Width)| if let Fixed(own) = own { *own } else { 0.0 };
    let mut widths: Vec<f32> = columns.iter().map(fixed).collect();
    let mut room = (width - widths.iter().sum::<f32>()).max(0.0);
    let mut open: Vec<_> = (columns.iter().enumerate())
        .filter_map(|(index, (_, own))| match own {
            Share(share, most) => Some((index, *share, *most)),
            Fixed(_) => None,
        })
        .collect();
    loop {
        let total: f32 = open.iter().map(|(_, share, _)| share).sum();
        let Some(full) = open.iter().position(|(_, share, most)| share / total * room > *most) else {
            open.iter().for_each(|(index, share, _)| widths[*index] = share / total * room);
            return widths;
        };
        let (index, _, most) = open.remove(full);
        widths[index] = most;
        room -= most;
    }
}

/// The place of each column in a row, with room between one and the next.
fn cells(rect: Rect, widths: &[f32]) -> Vec<Rect> {
    let mut left = rect.left();
    let place = |width: &f32| {
        let cell = Rect::from_x_y_ranges(left..=left + width - SPACE_4, rect.y_range());
        left += width;
        cell
    };
    widths.iter().map(place).collect()
}

/// A fixed header over rows that are only built while visible. `row` receives the place of each cell.
pub fn table(
    ui: &mut Ui,
    name: &str,
    columns: &Columns,
    height: f32,
    count: usize,
    mut row: impl FnMut(&mut Ui, usize, &[Rect]),
) {
    let cells = |rect: Rect| cells(rect, &widths(columns, rect.width()));
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        let (head, _) =
            ui.allocate_exact_size(vec2(ui.available_width(), height), eframe::egui::Sense::hover());
        for ((title, _), rect) in columns.iter().zip(cells(head)) {
            cell(ui, rect, |ui| {
                crate::ui::line(ui, text(*title, TEXT_SM, Weight::Medium, TEXT_SOFT));
            });
        }
        rule(ui, head);
        lines(ui, name, height, count, |ui, index, rect| {
            row(ui, index, &cells(rect));
            if index + 1 == count {
                rule(ui, rect);
            }
        });
    });
}

/// What separates a row from the next one.
fn rule(ui: &Ui, rect: Rect) {
    ui.painter().hline(rect.x_range(), rect.bottom() - 0.5, Stroke::new(1.0, LINE));
}

/// Rows that are only built while visible. Returns the area they take on screen.
fn lines(
    ui: &mut Ui,
    name: &str,
    height: f32,
    count: usize,
    mut row: impl FnMut(&mut Ui, usize, Rect),
) -> Rect {
    ui.spacing_mut().item_spacing.y = 0.0;
    let area = ScrollArea::vertical().id_salt(name).auto_shrink([false, true]);
    let shown = area.show_rows(ui, height, count, |ui, visible| {
        for index in visible {
            ui.push_id(index, |ui| {
                let size = vec2(ui.available_width(), height);
                let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
                // The eye follows the row from one end to the other.
                if ui.rect_contains_pointer(rect) {
                    ui.painter().rect_filled(rect, 0.0, LINE.gamma_multiply(0.4));
                }
                row(ui, index, rect);
                // An outline, if there is one, already closes the last row.
                if index + 1 < count {
                    rule(ui, rect);
                }
            });
        }
    });
    // A few rows do not take all the room there is.
    let area = shown.inner_rect;
    area.with_max_y(area.bottom().min(area.top() + count as f32 * height))
}

/// `lines` inside an outline, which closes before the window does.
pub fn boxed(ui: &mut Ui, name: &str, height: f32, count: usize, row: impl FnMut(&mut Ui, usize, Rect)) {
    ui.scope(|ui| {
        ui.set_max_height(ui.available_height() - SPACE_6);
        let area = lines(ui, name, height, count, row);
        ui.painter().rect_stroke(area, RADIUS, Stroke::new(1.0, LINE), StrokeKind::Inside);
    });
}

pub fn cell<R>(ui: &mut Ui, rect: Rect, content: impl FnOnce(&mut Ui) -> R) -> R {
    let layout = Layout::left_to_right(Align::Center);
    ui.scope_builder(UiBuilder::new().max_rect(rect).layout(layout), content).inner
}

/// Text that can be selected and copied, cut where the cell ends.
fn copyable(ui: &mut Ui, rect: Rect, job: LayoutJob) -> Response {
    cell(ui, rect, |ui| ui.add(Label::new(job).truncate().selectable(true)))
}

/// Where the content of a page starts and ends.
pub fn page(ui: &mut Ui, content: impl FnOnce(&mut Ui)) {
    let rect = ui.available_rect_before_wrap();
    let inner = Rect::from_min_max(
        Pos2::new(rect.left() + SPACE_6, rect.top()),
        Pos2::new(rect.right() - SPACE_6, rect.bottom()),
    );
    ui.scope_builder(UiBuilder::new().max_rect(inner), content);
}

/// The rows the filter finds, with their place in the list. Says so when there are none.
fn found<'a>(ui: &mut Ui, section: Section, rows: &'a [Row], filter: &str) -> Vec<(usize, &'a Row)> {
    let filter = filter.trim();
    let wanted = filter.to_lowercase();
    let found: Vec<_> = rows.iter().enumerate().filter(|(_, r)| r.search.contains(&wanted)).collect();
    if rows.is_empty() {
        blank(ui, section.empty());
    } else if found.is_empty() {
        blank(ui, &format!("Nada corresponde a “{filter}”."));
    }
    found
}

/// `actions` draws, from the right, what can be done with a row. It takes `width`, zero for none.
pub fn listing(
    ui: &mut Ui,
    section: Section,
    rows: &[Row],
    filter: &str,
    width: f32,
    mut actions: impl FnMut(&mut Ui, usize),
) {
    let found = found(ui, section, rows, filter);
    if found.is_empty() {
        return;
    }
    page(ui, |ui| {
        let mut columns = section.columns().to_vec();
        if width > 0.0 {
            columns.push(("", Fixed(width)));
        }
        // A bordered button needs air around it; an icon alone does not.
        let height = if width > ICON_ACTION { 44.0 } else { 36.0 };
        table(ui, section.title(), &columns, height, found.len(), |ui, index, rects| {
            let (index, row) = found[index];
            // The subject gives way, never the names that point to it.
            let pills = Pills::new(ui, &row.refs, rects[0].width() * 0.6);
            let room = rects[0].with_max_x(rects[0].right() - pills.width - SPACE_1);
            let subject = copyable(ui, room, row.cells[0].clone());
            cell(ui, rects[0].with_min_x(subject.rect.right() + SPACE_2), |ui| pills.show(ui));
            for (cell, rect) in row.cells.iter().zip(rects).skip(1) {
                copyable(ui, *rect, cell.clone());
            }
            if width > 0.0 {
                buttons(ui, rects[rects.len() - 1], |ui| actions(ui, index));
            }
        });
    });
}

/// A row that is a button, under what is drawn on it.
pub fn row_button(ui: &mut Ui, rect: Rect, label: &str) -> bool {
    let response = ui.interact(rect, ui.scope_id().with("open"), Sense::click());
    response.widget_info(|| WidgetInfo::labeled(Role::Button, true, label));
    if ui.rect_contains_pointer(rect) {
        ui.painter().rect_filled(rect, RADIUS, BG_HOVER);
    }
    focus_ring(ui, rect.shrink(1.0), &response);
    response.clicked()
}

/// The last cell of a row, filled from the right edge of the page.
fn buttons(ui: &mut Ui, rect: Rect, content: impl FnOnce(&mut Ui)) {
    let rect = rect.with_max_x(rect.right() + SPACE_4);
    let layout = Layout::right_to_left(Align::Center);
    ui.scope_builder(UiBuilder::new().max_rect(rect).layout(layout), content);
}

fn view_commit(ui: &mut Ui, hash: &str, target: &mut Option<Target>) {
    if ui.add(Button::icon(icon!("view"), &format!("Ver o commit {hash}"))).clicked() {
        *target = Some(Target::Commit(hash.into()));
    }
}

/// Returns the commit to open.
pub fn commit_listing(ui: &mut Ui, rows: &[Row], commits: &[Commit], filter: &str) -> Option<Target> {
    let mut target = None;
    listing(ui, Section::Commits, rows, filter, ICON_ACTION, |ui, index| {
        view_commit(ui, &commits[index].hash, &mut target);
    });
    target
}

/// As on GitHub: a box with the name of each tag over its commit and date. Returns the commit to open.
pub fn tags(ui: &mut Ui, rows: &[Row], tags: &[Tag], filter: &str) -> Option<Target> {
    const ICON: f32 = 16.0;
    let mut target = None;
    let found = found(ui, Section::Tags, rows, filter);
    if found.is_empty() {
        return None;
    }
    page(ui, |ui| {
        let height = 2.0 * (CODE_LINE + SPACE_3) + SPACE_1;
        boxed(ui, "Tags", height, found.len(), |ui, index, rect| {
            let (index, row) = found[index];
            let [name, message, date, hash] = row.cells.as_slice() else { return };
            let inside = rect.shrink2(vec2(SPACE_4, SPACE_3));
            let text = inside.with_max_x(inside.right() - ICON_ACTION);

            let top = text.with_max_y(text.top() + CODE_LINE);
            let named = copyable(ui, top.with_max_x(top.left() + top.width() * 0.6), name.clone());
            copyable(ui, top.with_min_x(named.rect.right() + SPACE_3), message.clone());

            let bottom = text.with_min_y(text.bottom() - CODE_LINE);
            let mark = Rect::from_center_size(
                pos2(bottom.left() + ICON / 2.0, bottom.center().y),
                Vec2::splat(ICON),
            );
            let image = Image::new(icon!("commits")).fit_to_exact_size(mark.size()).tint(TEXT_SOFT);
            ui.put(mark, image.alt_text("Commit"));
            let hashed = copyable(ui, bottom.with_min_x(mark.right() + SPACE_1), hash.clone());
            copyable(ui, bottom.with_min_x(hashed.rect.right() + SPACE_4), date.clone());

            let action = inside.with_min_x(text.right()).with_max_x(inside.right() - SPACE_4);
            buttons(ui, action, |ui| view_commit(ui, &tags[index].commit, &mut target));
        });
    });
    target
}

/// Returns the stash and what to do with it. The name of a new branch is still to be asked.
pub fn stashes<'a>(
    ui: &mut Ui,
    rows: &[Row],
    stashes: &'a [Stash],
    filter: &str,
    busy: bool,
) -> Option<(&'a Stash, StashAction)> {
    let mut choice = None;
    listing(ui, Section::Stashes, rows, filter, 280.0, |ui, index| {
        let stash = &stashes[index];
        ui.add_enabled_ui(!busy, |ui| {
            group(ui, |ui| {
                let more = format!("Mais ações de {}", stash.name);
                let more = popover(ui, icon!("chevron-down"), &more, false, |ui| {
                    if menu_item(ui, true, "Criar branch").clicked() {
                        choice = Some((stash, StashAction::Branch(String::new())));
                    }
                    if menu_item(ui, true, "Excluir").clicked() {
                        choice = Some((stash, StashAction::Drop));
                    }
                });
                let pop = ui.add(Button::text("Aplicar e remover").look(Look::Joined));
                if pop.clicked() {
                    choice = Some((stash, StashAction::Pop));
                }
                let apply = ui.add(Button::text("Aplicar").look(Look::Joined));
                if apply.clicked() {
                    choice = Some((stash, StashAction::Apply));
                }
                [more.rect, pop.rect, apply.rect]
            })
        });
    });
    choice
}

pub fn commits(ui: &mut Ui, commits: &[SideCommit]) {
    table(ui, "commits", &COMMIT_COLUMNS, 36.0, commits.len(), |ui, index, rects| {
        let c = &commits[index];
        let cells = [
            Cell::text(&c.subject, TEXT),
            Cell::text(&c.author, TEXT_SOFT),
            Cell::text(&short_date(c.date), TEXT_SOFT),
            Cell::hash(&c.hash),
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

/// A line of the conflicts: the title of a group or one of its files.
#[derive(Debug, PartialEq)]
enum Entry<'a> {
    Group(&'static str, usize),
    File(&'a ConflictedFile),
}

/// The files by what they ask for, in the order of Git.
fn by_decision(files: &[ConflictedFile]) -> Vec<Entry<'_>> {
    let (editor, sides): (Vec<_>, Vec<_>) = files.iter().partition(|file| file.obstacle.is_none());
    [("Resolver no editor", editor), ("Escolher um lado", sides)]
        .into_iter()
        .filter(|(_, files)| !files.is_empty())
        .flat_map(|(title, files)| {
            std::iter::once(Entry::Group(title, files.len())).chain(files.into_iter().map(Entry::File))
        })
        .collect()
}

/// The folder steps back. Without room the start goes away, never the name of the file.
fn path_text(ui: &Ui, width: f32, path: &str) -> LayoutJob {
    let fits = |path: &str| {
        let galley = ui.painter().layout_no_wrap(path.into(), code_font(), TEXT);
        galley.size().x <= width
    };
    let shown = short_path(Path::new(path), fits);
    // A folder ends in a bar of its own.
    let name = shown.trim_end_matches('/').rfind('/').map_or(0, |at| at + 1);
    let (folder, name) = shown.split_at(name);
    let mut job = Cell::code(folder, TEXT_SOFT).0;
    job.append(name, 0.0, TextFormat::simple(code_font(), TEXT));
    job
}

fn file_path(ui: &mut Ui, rect: Rect, path: &str) {
    let job = path_text(ui, rect.width(), path);
    let cut = job.text != path;
    let response = copyable(ui, rect, job);
    if cut {
        response.on_hover_text(path);
    }
}

/// The title of a group inside a box, over the whole row.
fn group_head(ui: &mut Ui, rect: Rect, place: Rect, first: bool, title: RichText, count: usize) {
    let top = if first { RADIUS } else { 0 };
    let corners = CornerRadius { nw: top, ne: top, sw: 0, se: 0 };
    ui.painter().rect_filled(rect, corners, BG_SIDE);
    cell(ui, place, |ui| {
        ui.label(title);
        ui.label(text(count.to_string(), TEXT_SM, Weight::Medium, TEXT_SOFT));
    });
}

/// Why there is no Resolver, in the place of the button, and what can be done about it.
fn reason(obstacle: Obstacle) -> Option<(&'static str, &'static str)> {
    match obstacle {
        // The column of the side already says so.
        Obstacle::MissingSide => None,
        Obstacle::Symlink => {
            Some(("link simbólico", "Um link aponta para um caminho só: não há linhas para juntar."))
        }
        Obstacle::Submodule => {
            Some(("submódulo", "Um submódulo aponta para um commit só: não há linhas para juntar."))
        }
        Obstacle::Binary => Some(("binário", "Um arquivo binário não tem linhas para juntar.")),
        Obstacle::NotUtf8 => Some((
            "não é UTF-8",
            "O editor só abre texto em UTF-8. Para juntar os lados, edite o arquivo em outro programa, sem \
             mudar a codificação, e rode grimm resolve <arquivo> --as-is.",
        )),
    }
}

/// What a side did to the file. Amber where accepting that side deletes it.
fn side_state(ui: &mut Ui, rect: Rect, state: SideState) {
    let (word, color) = match state {
        SideState::Modified => ("modificado", MODIFIED),
        SideState::Added => ("adicionado", ADDED),
        SideState::Deleted => ("excluído", ALERT),
        SideState::Absent => ("ausente", ALERT),
    };
    copyable(ui, rect, Cell::piece(word, ui_font(TEXT_MD, Weight::Medium), color).0);
}

pub fn conflicts<'a>(ui: &mut Ui, session: &'a MergeSession, busy: bool) -> Option<Choice<'a>> {
    if session.files.is_empty() {
        blank(ui, Section::Conflicts.empty());
        return None;
    }
    let heads = [format!("Nosso: {}", session.ours_label), format!("Deles: {}", session.theirs_label)];
    let hints = [&session.ours_label, &session.theirs_label].map(|side| format!("Aceitar tudo de {side}"));
    let entries = by_decision(&session.files);
    // One main action on the page: the next file to resolve.
    let next = entries.iter().position(|entry| matches!(entry, Entry::File(file) if file.obstacle.is_none()));
    let mut choice = None;
    page(ui, |ui| {
        let columns = [
            ("Arquivo", Share(0.5, ANY)),
            ("Nosso", Share(0.25, 240.0)),
            ("Deles", Share(0.25, 240.0)),
            ("Resolver", Fixed(96.0)),
            ("Aceitar", Fixed(144.0)),
        ];
        let widths = widths(&columns, ui.available_width() - 2.0 * SPACE_4);
        boxed(ui, "Conflitos", 44.0, entries.len(), |ui, index, rect| {
            let places = cells(rect.shrink2(vec2(SPACE_4, 0.0)), &widths);
            let file = match entries[index] {
                Entry::File(file) => file,
                Entry::Group(title, count) => {
                    let title = text(title, TEXT_MD, Weight::Semibold, TEXT);
                    group_head(ui, rect, places[0], index == 0, title, count);
                    let soft = |value: &str| text(value, TEXT_SM, Weight::Medium, TEXT_SOFT);
                    for (head, place) in heads.iter().zip(&places[1..]) {
                        cell(ui, *place, |ui| crate::ui::line(ui, soft(head)));
                    }
                    buttons(ui, places[4], |ui| {
                        ui.label(soft("Aceitar"));
                    });
                    return;
                }
            };
            file_path(ui, places[0], &file.path);
            side_state(ui, places[1], file.ours);
            side_state(ui, places[2], file.theirs);
            buttons(ui, places[3], |ui| match file.obstacle {
                None => {
                    let look = if Some(index) == next { Look::Primary } else { Look::Plain };
                    let resolve = ui.add_enabled(!busy, Button::text("Resolver").look(look));
                    if resolve.clicked() {
                        choice = Some(Choice::Merge(file));
                    }
                }
                Some(obstacle) => {
                    if let Some((reason, detail)) = reason(obstacle) {
                        ui.label(text(reason, TEXT_SM, Weight::Regular, TEXT_SOFT)).on_hover_text(detail);
                    }
                }
            });
            buttons(ui, places[4], |ui| {
                ui.add_enabled_ui(!busy, |ui| {
                    group(ui, |ui| {
                        let sides = [
                            ("Deles", "Aceitar deles", &hints[1], Side::Theirs),
                            ("Nosso", "Aceitar nosso", &hints[0], Side::Ours),
                        ];
                        sides.map(|(name, label, hint, side)| {
                            let button = ui.add(Button::text(name).named(label).look(Look::Joined));
                            if button.clicked() {
                                choice = Some(Choice::Take(file, side));
                            }
                            button.on_hover_text(hint).rect
                        })
                    });
                });
            });
        });
    });
    choice
}

#[cfg(test)]
mod tests {
    use grimm_core::contexts::repository::domain::{Branch, Head, Status};

    use super::*;

    #[test]
    fn spec_0009_ca_01_a_commit_has_one_color_in_every_list() {
        let text = String::from;
        let overview = Overview {
            status: Status { head: Head::Branch(text("main")), changes: Vec::new() },
            untracked_folders: Vec::new(),
            branches: vec![Branch {
                name: text("main"),
                is_current: true,
                is_remote: false,
                upstream: None,
                base: None,
                hash: text("c0ffee1"),
                subject: String::new(),
                date: 0,
            }],
            commits: ["c0ffee1a", "1c0ffee"]
                .map(|hash| Commit {
                    hash: hash.into(),
                    parents: Vec::new(),
                    author: String::new(),
                    date: 0,
                    refs: Vec::new(),
                    subject: String::new(),
                })
                .into(),
            tags: vec![Tag { name: text("v1"), commit: text("c0ff"), date: 0, subject: String::new() }],
            remotes: Vec::new(),
            stashes: Vec::new(),
            default_branch: None,
            last_fetch: None,
        };
        let color = |section: Section, row: usize| {
            section.rows(&overview)[row].cells.last().unwrap().sections[0].format.color
        };
        let same = color(Section::Commits, 0);
        assert_eq!((same, same), (color(Section::Branches, 0), color(Section::Tags, 0)));
        assert_eq!(same, HASH[0xc]);
        assert_ne!(same, color(Section::Commits, 1));
    }

    #[test]
    fn spec_0023_ca_01_files_are_grouped_by_what_they_ask_for() {
        let file = |path: &str, editable: bool| ConflictedFile {
            path: path.into(),
            ours: SideState::Modified,
            theirs: SideState::Modified,
            obstacle: (!editable).then_some(Obstacle::Binary),
        };
        let files = [file("a", false), file("b", true), file("c", false), file("d", true)];
        let [a, b, c, d] = files.each_ref().map(Entry::File);
        let (editor, sides) = (
            |count| Entry::Group("Resolver no editor", count),
            |count| Entry::Group("Escolher um lado", count),
        );
        assert_eq!(by_decision(&files), [editor(2), b, d, sides(2), a, c]);
        assert_eq!(by_decision(&files[..1]), [sides(1), Entry::File(&files[0])]);
        assert_eq!(by_decision(&files[1..2]), [editor(1), Entry::File(&files[1])]);
    }

    #[test]
    fn spec_0014_ca_01_columns_fill_the_page_and_respect_their_limits() {
        // A narrow page, a common one and a wide one.
        for page in [670.0, 1072.0, 1800.0] {
            // Tags and changes have no columns (SPEC-0017 and SPEC-0027).
            for section in LISTINGS.into_iter().filter(|s| !s.columns().is_empty()) {
                let mut columns = section.columns().to_vec();
                columns.push(("", Fixed(ICON_ACTION)));
                let widths = widths(&columns, page);
                assert!((widths.iter().sum::<f32>() - page).abs() < 0.1, "{section:?} in {page}");
                for ((name, own), width) in columns.iter().zip(widths) {
                    match own {
                        Fixed(own) => assert_eq!(*own, width, "{name}"),
                        Share(_, most) => assert!(width > 0.0 && width <= *most, "{name}"),
                    }
                }
            }
        }
    }

    #[test]
    fn spec_0014_ca_02_the_year_takes_the_place_of_the_time_when_it_is_not_this_one() {
        let at = |year| Local.with_ymd_and_hms(year, 1, 2, 10, 5, 0).unwrap().timestamp();
        let year = Local::now().year();
        assert_eq!(short_date(at(year)), "02/01, 10:05");
        assert_eq!(short_date(at(year - 1)), format!("02/01/{}", year - 1));
    }

    #[test]
    fn spec_0014_ca_06_the_number_of_an_hour_can_be_read_on_every_tone() {
        let light = |color: Color32| {
            let [r, g, b, _] = eframe::egui::Rgba::from(color).to_array();
            0.2126 * r + 0.7152 * g + 0.0722 * b + 0.05
        };
        for [fill, ink] in CHART_HOURS {
            let (a, b) = (light(fill), light(ink));
            assert!(a.max(b) / a.min(b) >= 4.5, "{fill:?}");
        }
    }
}
