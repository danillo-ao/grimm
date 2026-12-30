//! What a commit changed, what tells two branches apart (SPEC-0011) or what changed in a file (SPEC-0027).

use std::path::Path;

use eframe::egui::{
    Align, Align2, Color32, Context, FontId, Label, Layout, RichText, Role, ScrollArea, Sense, Ui, UiBuilder,
    WidgetInfo, pos2, vec2,
};
use grimm_core::contexts::repository::domain::{
    ChangeKind, Commit, CommitDetails, Comparison, Diff, FileChange, FileStat,
};

use crate::backend::{self, Reply};
use crate::merge::wide;
use crate::sections::{Cell, change_look, date};
use crate::task::Task;
use crate::tokens::*;
use crate::ui::{focus_ring, line, link, modal, modal_head, text};

/// Lines of a diff on screen.
const LINES: usize = 20_000;
/// Longer lines are cut: nobody reads them, and laying them out is slow.
const CHARS: usize = 2_000;
/// The two line numbers.
const GUTTER: f32 = 96.0;

#[derive(Clone, PartialEq, Eq)]
pub enum Target {
    /// The hash of a commit.
    Commit(String),
    Branch {
        name: String,
        /// Its full name.
        reference: String,
        base: String,
    },
    /// The part of a changed file that is in the index, or the one that is not.
    Change { change: FileChange, staged: bool },
}

pub struct Inspector {
    title: String,
    read: Task<Reply<Details>>,
    details: Option<Reply<Details>>,
    /// The line to bring to the top.
    reveal: Option<usize>,
}

pub enum Answer {
    Close,
    Open(Target),
}

struct Details {
    title: String,
    facts: Vec<String>,
    parents: Vec<String>,
    body: String,
    lists: Vec<(String, Vec<Commit>)>,
    files: Vec<File>,
    lines: Vec<Line>,
    /// Characters of the longest line.
    widest: usize,
}

struct File {
    kind: ChangeKind,
    stat: FileStat,
    /// Where its diff starts, unless it was left out.
    start: Option<usize>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Look {
    File,
    Note,
    Hunk,
    Same,
    Added,
    Removed,
}

struct Line {
    look: Look,
    text: String,
    /// Its number before and after.
    numbers: [Option<u32>; 2],
}

impl Inspector {
    pub fn new(ctx: &Context, root: &Path, target: Target) -> Self {
        let title = match &target {
            Target::Commit(hash) => format!("Commit {hash}"),
            Target::Branch { name, base, .. } => format!("{name} comparada com {base}"),
            Target::Change { change, .. } => file_name(&change.path).into(),
        };
        let mut read = Task::default();
        let (root, heading) = (root.to_owned(), title.clone());
        read.start(ctx, move |answer| {
            answer(match target {
                Target::Commit(hash) => backend::commit(&root, &hash).map(of_commit),
                Target::Branch { name, reference, base } => backend::compare(&root, &base, &reference)
                    .map(|found| of_comparison(heading, &name, &base, found)),
                Target::Change { change, staged } => backend::change(&root, &change, staged)
                    .map(|diff| of_change(heading, change, staged, diff)),
            });
        });
        Self { title, read, details: None, reveal: None }
    }

    pub fn show(&mut self, ctx: &Context) -> Option<Answer> {
        if let Some(details) = self.read.poll() {
            self.details = Some(details);
        }
        let (mut closed, mut target) = (false, None);
        let dismissed = modal(ctx, "inspector", wide(ctx), |ui, opened| {
            let title = match &self.details {
                Some(Ok(details)) => &details.title,
                _ => &self.title,
            };
            closed = modal_head(ui, title, opened);
            // The same room from the start: nothing moves when the answer arrives.
            let size = vec2(ui.available_width(), ctx.content_rect().height() * 0.72);
            let (area, _) = ui.allocate_exact_size(size, Sense::hover());
            let (side, main) = area.split_left_right_at_x(area.left() + 340.0);
            match &self.details {
                Some(Ok(details)) => {
                    let place = UiBuilder::new().max_rect(side.with_max_x(side.right() - SPACE_4));
                    ui.scope_builder(place, |ui| target = about(ui, details, &mut self.reveal));
                    ui.painter().rect_filled(main, RADIUS, BG);
                    ui.scope_builder(UiBuilder::new().max_rect(main), |ui| {
                        diff(ui, details, self.reveal.take());
                    });
                }
                other => {
                    let message = match other {
                        Some(Err(message)) => message,
                        _ => "Lendo as mudanças…",
                    };
                    ui.scope_builder(UiBuilder::new().max_rect(area), |ui| {
                        ui.label(text(message, TEXT_MD, Weight::Regular, TEXT_SOFT));
                    });
                }
            }
        });
        match target {
            Some(target) => Some(Answer::Open(target)),
            None => (closed || dismissed).then_some(Answer::Close),
        }
    }
}

fn of_commit(found: CommitDetails) -> Details {
    let CommitDetails { commit, email, body, diff } = found;
    let facts = vec![commit.hash, format!("{} <{email}>", commit.author), date(commit.date)];
    let (files, lines) = read_diff(diff);
    let widest = widest(&lines);
    let (title, parents) = (commit.subject, commit.parents);
    Details { title, facts, parents, body, lists: Vec::new(), files, lines, widest }
}

fn of_comparison(title: String, name: &str, base: &str, found: Comparison) -> Details {
    let list = |name: &str, commits: Vec<Commit>| {
        let more = if commits.len() == backend::COMMIT_LIMIT as usize { "+" } else { "" };
        (format!("Só em {name} ({}{more})", commits.len()), commits)
    };
    let lists = vec![list(name, found.ahead), list(base, found.behind)];
    let (files, lines) = read_diff(found.diff);
    let widest = widest(&lines);
    Details {
        title,
        facts: Vec::new(),
        parents: Vec::new(),
        body: String::new(),
        lists,
        files,
        lines,
        widest,
    }
}

fn of_change(title: String, change: FileChange, staged: bool, diff: Diff) -> Details {
    let body = match change.unstaged {
        _ if staged => "No índice: entra no próximo commit.",
        Some(ChangeKind::Untracked) => "Não rastreado: o Git ainda não acompanha este arquivo.",
        _ => "Na pasta: ainda não está no índice.",
    };
    let (files, lines) = read_diff(diff);
    let widest = widest(&lines);
    Details {
        title,
        facts: vec![change.path],
        parents: Vec::new(),
        body: body.into(),
        lists: Vec::new(),
        files,
        lines,
        widest,
    }
}

fn file_name(path: &str) -> &str {
    path.rsplit_once('/').map_or(path, |(_, name)| name)
}

fn widest(lines: &[Line]) -> usize {
    lines.iter().map(|l| l.text.chars().count()).max().unwrap_or(0)
}

/// Splits what `git diff` wrote into lines to draw, and finds where each file starts.
fn read_diff(diff: Diff) -> (Vec<File>, Vec<Line>) {
    let mut lines: Vec<Line> = Vec::new();
    let mut heads = Vec::new();
    // Inside a hunk the first character says what the line is, whatever comes after it.
    let mut hunk = false;
    let (mut old, mut new) = (0, 0);
    for raw in diff.patch.lines() {
        if lines.len() >= LINES {
            let text =
                format!("O diff continua. Aqui aparecem as primeiras {} linhas.", number(LINES as u64));
            lines.push(Line { look: Look::Note, text, numbers: [None; 2] });
            break;
        }
        let (look, text) = if raw.starts_with("diff --git ") {
            hunk = false;
            heads.push(lines.len());
            (Look::File, "")
        } else if let Some(start) = raw.strip_prefix("@@ ") {
            hunk = true;
            [old, new] = hunk_start(start);
            (Look::Hunk, raw)
        } else if hunk {
            match raw.chars().next() {
                Some('+') => (Look::Added, raw),
                Some('-') => (Look::Removed, raw),
                Some('\\') => (Look::Note, "Sem quebra de linha no fim do arquivo"),
                _ => (Look::Same, raw),
            }
        } else if raw.starts_with("Binary files ") {
            (Look::Note, "Arquivo binário")
        } else {
            // The rest of the header repeats what the list of files says.
            continue;
        };
        let mut numbers = [None; 2];
        if matches!(look, Look::Same | Look::Removed) {
            numbers[0] = Some(old);
            old += 1;
        }
        if matches!(look, Look::Same | Look::Added) {
            numbers[1] = Some(new);
            new += 1;
        }
        let text = text.chars().take(CHARS).collect::<String>().replace('\t', "    ");
        lines.push(Line { look, text, numbers });
    }
    let mut heads = heads.into_iter();
    let files = (diff.files.into_iter())
        .map(|(kind, stat)| {
            let start = heads.next();
            // Git writes a change of type as a removal and an addition.
            let again = if kind == ChangeKind::TypeChanged { heads.next() } else { None };
            for head in start.into_iter().chain(again) {
                lines[head].text = match &stat.original_path {
                    Some(from) => format!("{}, antes {from}", stat.path),
                    None => stat.path.clone(),
                };
            }
            File { kind, stat, start }
        })
        .collect();
    (files, lines)
}

/// Parses `-1,2 +3,4 @@ fn main()`: where the hunk starts before and after.
fn hunk_start(text: &str) -> [u32; 2] {
    let mut parts = text.split(' ').map(|part| {
        let start = part.trim_start_matches(['-', '+']).split(',').next();
        start.and_then(|n| n.parse().ok()).unwrap_or(0)
    });
    [parts.next().unwrap_or(0), parts.next().unwrap_or(0)]
}

/// The message, the commits and the files. Returns the commit to open.
fn about(ui: &mut Ui, details: &Details, reveal: &mut Option<usize>) -> Option<Target> {
    let mut target = None;
    ui.spacing_mut().item_spacing.y = SPACE_1;
    let title = |ui: &mut Ui, name: &str| line(ui, text(name, TEXT_MD, Weight::Semibold, TEXT));
    let copyable = |ui: &mut Ui, content: RichText| {
        ui.add(Label::new(content).wrap().selectable(true));
    };
    let most = ui.available_height() * 0.45;
    ScrollArea::vertical().id_salt("about").max_height(most).auto_shrink([false, true]).show(ui, |ui| {
        for (index, fact) in details.facts.iter().enumerate() {
            // The first one is the hash or the path.
            let font = if index == 0 { code_font() } else { ui_font(TEXT_MD, Weight::Regular) };
            copyable(ui, RichText::new(fact).font(font).color(TEXT_SOFT));
        }
        if !details.parents.is_empty() {
            ui.horizontal_wrapped(|ui| {
                let name = if details.parents.len() > 1 { "Pais" } else { "Pai" };
                ui.label(text(name, TEXT_MD, Weight::Regular, TEXT_SOFT));
                for parent in &details.parents {
                    if link(ui, parent, &format!("Ver o pai {parent}")).clicked() {
                        target = Some(Target::Commit(parent.clone()));
                    }
                }
            });
        }
        if !details.body.is_empty() {
            ui.add_space(SPACE_2);
            copyable(ui, text(&details.body, TEXT_MD, Weight::Regular, TEXT));
        }
        for (name, commits) in &details.lists {
            title(ui, name);
            for commit in commits {
                ui.push_id((name, &commit.hash), |ui| {
                    let label = format!("Ver o commit {}: {}", commit.hash, commit.subject);
                    if row(ui, &label, true, |ui| {
                        line(ui, Cell::hash(&commit.hash).then(&commit.subject, TEXT).0);
                    }) {
                        target = Some(Target::Commit(commit.hash.clone()));
                    }
                });
            }
            ui.add_space(SPACE_2);
        }
    });

    ui.add_space(SPACE_3);
    let (added, removed) = (details.files.iter().filter_map(|f| f.stat.lines))
        .fold((0, 0), |(a, r), (more, less)| (a + u64::from(more), r + u64::from(less)));
    let count = number(details.files.len() as u64);
    title(ui, &format!("Arquivos ({count}), +{} −{}", number(added), number(removed)));
    if details.files.is_empty() {
        ui.label(text("Nenhum arquivo mudou.", TEXT_MD, Weight::Regular, TEXT_SOFT));
    }
    ui.spacing_mut().item_spacing.y = 0.0;
    let area = ScrollArea::vertical().id_salt("files").auto_shrink([false, false]);
    area.show_rows(ui, CONTROL, details.files.len(), |ui, visible| {
        for index in visible {
            let file = &details.files[index];
            ui.push_id(index, |ui| {
                if self::file(ui, file) {
                    *reveal = file.start;
                }
            });
        }
    });
    target
}

/// A row that is a button. `content` is laid out from the left.
fn row(ui: &mut Ui, label: &str, enabled: bool, content: impl FnOnce(&mut Ui)) -> bool {
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), CONTROL), sense);
    response.widget_info(|| WidgetInfo::labeled(Role::Button, enabled, label));
    if enabled && ui.rect_contains_pointer(rect) {
        ui.painter().rect_filled(rect, RADIUS, BG_HOVER);
    }
    focus_ring(ui, rect.shrink(2.0), &response);
    let place = UiBuilder::new().max_rect(rect.shrink2(vec2(SPACE_2, 0.0)));
    ui.scope_builder(place.layout(Layout::left_to_right(Align::Center)), content);
    response.clicked()
}

fn file(ui: &mut Ui, file: &File) -> bool {
    let (kind, color) = change_look(file.kind);
    let lines = match file.stat.lines {
        Some((added, removed)) => format!("+{} −{}", number(added.into()), number(removed.into())),
        None => "binário".into(),
    };
    let path = &file.stat.path;
    // The name tells files apart; the folder may be cut.
    let (folder, name) = path.rsplit_once('/').unwrap_or(("", path));
    row(ui, &format!("{path}, {kind}, {lines}"), file.start.is_some(), |ui| {
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.label(text(&lines, TEXT_SM, Weight::Regular, TEXT_SOFT));
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                line(ui, Cell::code(name, color).small(folder).0).on_hover_text(format!("{path}: {kind}"));
            });
        });
    })
}

fn diff(ui: &mut Ui, details: &Details, reveal: Option<usize>) {
    ui.spacing_mut().item_spacing.y = 0.0;
    let advance = ui.fonts_mut(|f| f.glyph_width(&code_font(), '0'));
    let width = GUTTER + details.widest as f32 * advance + SPACE_4;
    let mut area = ScrollArea::both().id_salt("diff").auto_shrink([false, false]);
    if let Some(line) = reveal {
        area = area.vertical_scroll_offset(line as f32 * CODE_LINE).horizontal_scroll_offset(0.0);
    }
    area.show_rows(ui, CODE_LINE, details.lines.len(), |ui, visible| {
        let width = width.max(ui.available_width());
        for index in visible {
            let line = &details.lines[index];
            let (fill, color) = match line.look {
                Look::File => (BG_HOVER, TEXT),
                Look::Added => (ADDED_FILL, TEXT),
                Look::Removed => (DELETED_FILL, TEXT),
                Look::Same => (Color32::TRANSPARENT, TEXT),
                Look::Hunk | Look::Note => (Color32::TRANSPARENT, TEXT_SOFT),
            };
            let (rect, _) = ui.allocate_exact_size(vec2(width, CODE_LINE), Sense::hover());
            ui.painter().rect_filled(rect, 0, fill);
            for (number, right) in line.numbers.iter().zip([GUTTER / 2.0 - SPACE_1, GUTTER - SPACE_3]) {
                if let Some(number) = number {
                    let at = pos2(rect.left() + right, rect.center().y);
                    ui.painter().text(at, Align2::RIGHT_CENTER, number, code_font(), TEXT_SOFT);
                }
            }
            let left = if line.look == Look::File { SPACE_3 } else { GUTTER };
            let font: FontId = match line.look {
                Look::Note => ui_font(TEXT_SM, Weight::Regular),
                _ => code_font(),
            };
            let place = UiBuilder::new()
                .id_salt(index)
                .max_rect(rect.with_min_x(rect.left() + left))
                .layout(Layout::left_to_right(Align::Center));
            ui.scope_builder(place, |ui| {
                ui.add(
                    Label::new(RichText::new(&line.text).font(font).color(color)).extend().selectable(true),
                );
            });
        }
    });
}

/// `1234567` as `1.234.567`.
pub fn number(n: u64) -> String {
    let digits = n.to_string();
    let mut grouped = String::new();
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            grouped.push('.');
        }
        grouped.push(digit);
    }
    grouped
}

#[cfg(test)]
mod tests {
    use super::*;

    fn change(kind: ChangeKind, path: &str) -> (ChangeKind, FileStat) {
        (kind, FileStat { path: path.into(), original_path: None, lines: None })
    }

    #[test]
    fn spec_0011_ca_09_the_diff_is_numbered_and_each_file_knows_where_it_starts() {
        let patch = "diff --git a/a b/a\nindex 1..2 100644\n--- a/a\n+++ b/a\n@@ -7,2 +7,2 @@ fn x\n um\n--- dois\n\
                     +++ três\n\\ No newline at end of file\n\
                     diff --git a/t b/t\ndeleted file mode 100644\n@@ -1 +0,0 @@\n-x\n\
                     diff --git a/t b/t\nnew file mode 120000\n@@ -0,0 +1 @@\n+y\n\
                     diff --git a/z b/z\nBinary files a/z and b/z differ\n";
        let files = vec![
            change(ChangeKind::Modified, "a"),
            change(ChangeKind::TypeChanged, "t"),
            change(ChangeKind::Modified, "z"),
        ];
        let (files, lines) = read_diff(Diff { files, patch: patch.into() });
        let numbers: Vec<_> = lines[1..6].iter().map(|l| (l.look, l.numbers)).collect();
        assert_eq!(
            numbers,
            [
                (Look::Hunk, [None, None]),
                (Look::Same, [Some(7), Some(7)]),
                (Look::Removed, [Some(8), None]),
                (Look::Added, [None, Some(8)]),
                (Look::Note, [None, None]),
            ]
        );
        assert_eq!(lines[3].text, "--- dois");
        let starts: Vec<_> = files.iter().map(|f| lines[f.start.unwrap()].text.as_str()).collect();
        assert_eq!(starts, ["a", "t", "z"]);
        assert_eq!(files[2].start, Some(12));
    }

    #[test]
    fn a_huge_diff_is_cut_and_says_so() {
        let body = "+x\n".repeat(LINES);
        let patch = format!("diff --git a/a b/a\n@@ -0,0 +1 @@\n{body}diff --git a/b b/b\n");
        let files = vec![change(ChangeKind::Added, "a"), change(ChangeKind::Added, "b")];
        let (files, lines) = read_diff(Diff { files, patch });
        assert_eq!((files[0].start, files[1].start), (Some(0), None));
        assert!(lines.last().unwrap().text.contains("primeiras 20.000 linhas"));
    }
}
