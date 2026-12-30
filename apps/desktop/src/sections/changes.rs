//! The changes, by where they go: into the next commit or not yet (SPEC-0027).

use std::collections::BTreeSet;
use std::f32::consts::FRAC_PI_2;

use eframe::egui::Id;
use grimm_core::contexts::repository::domain::FileChange;

use super::*;
use crate::inspector::number;
use crate::ui::line;

const HEIGHT: f32 = 36.0;
/// Room for the longest word of a state.
const STATE: f32 = 104.0;
const CHEVRON: f32 = 18.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Group {
    Conflicted,
    Staged,
    Unstaged,
    Untracked,
}

const GROUPS: [Group; 4] = [Group::Conflicted, Group::Staged, Group::Unstaged, Group::Untracked];

impl Group {
    fn title(self) -> &'static str {
        match self {
            Self::Conflicted => "Em conflito",
            Self::Staged => "No índice",
            Self::Unstaged => "Na pasta",
            Self::Untracked => "Não rastreados",
        }
    }

    /// What happened to the file in this group, if it is part of it.
    fn kind(self, change: &FileChange) -> Option<ChangeKind> {
        match self {
            Self::Staged => change.staged,
            Self::Conflicted => change.unstaged.filter(|kind| *kind == ChangeKind::Conflicted),
            Self::Untracked => change.unstaged.filter(|kind| *kind == ChangeKind::Untracked),
            Self::Unstaged => {
                change.unstaged.filter(|kind| !matches!(kind, ChangeKind::Conflicted | ChangeKind::Untracked))
            }
        }
    }
}

/// What the person chose, and whether it is about what is in the index.
pub enum Picked<'a> {
    Open(&'a FileChange, bool),
    /// Out of the index or into it.
    Move(Vec<FileChange>, bool),
}

/// A line of the box.
#[derive(Debug, PartialEq)]
enum Entry<'a> {
    Group(Group, usize),
    /// A new folder, how many files it has and whether they are shown.
    Folder(&'a str, usize, bool),
    /// A file and the open folder it is in, which is already written above it.
    File(Group, &'a FileChange, &'a str),
}

/// `folders` are sorted and none is inside another.
fn folder_of<'a>(path: &str, folders: &'a [String]) -> &'a str {
    let after = folders.partition_point(|folder| folder.as_str() <= path);
    let folder = after.checked_sub(1).map_or("", |at| folders[at].as_str());
    // Another repository is a folder to Git, with no files to show.
    if path.starts_with(folder) && path != folder { folder } else { "" }
}

/// The files by group, in the order of Git, which keeps the ones of a folder together.
fn entries<'a>(changes: &[&'a FileChange], folders: &'a [String], open: &BTreeSet<String>) -> Vec<Entry<'a>> {
    let mut entries = Vec::new();
    for group in GROUPS {
        let files: Vec<_> = changes.iter().copied().filter(|c| group.kind(c).is_some()).collect();
        if files.is_empty() {
            continue;
        }
        entries.push(Entry::Group(group, files.len()));
        let folder = |change: &FileChange| match group {
            Group::Untracked => folder_of(&change.path, folders),
            _ => "",
        };
        for files in files.chunk_by(|a, b| folder(a) == folder(b)) {
            let mut folder = folder(files[0]);
            // One line takes the place of many, never of a single one.
            if files.len() == 1 {
                folder = "";
            }
            let shown = folder.is_empty() || open.contains(folder);
            if !folder.is_empty() {
                entries.push(Entry::Folder(folder, files.len(), shown));
            }
            if shown {
                entries.extend(files.iter().map(|file| Entry::File(group, file, folder)));
            }
        }
    }
    entries
}

pub fn show<'a>(
    ui: &mut Ui,
    rows: &[Row],
    overview: &'a Overview,
    filter: &str,
    busy: bool,
) -> Option<Picked<'a>> {
    let found = found(ui, Section::Changes, rows, filter);
    if found.is_empty() {
        return None;
    }
    let changes: Vec<_> = found.iter().map(|(index, _)| &overview.status.changes[*index]).collect();
    // What was searched for must not be hidden in a folder.
    let all = filter.trim().is_empty();
    let folders = if all { overview.untracked_folders.as_slice() } else { &[] };
    let id = Id::unique("open folders");
    let mut open = ui.data(|d| d.get_temp::<BTreeSet<String>>(id)).unwrap_or_default();
    let entries = entries(&changes, folders, &open);
    let (mut chosen, mut toggled) = (None, None);
    // What moves with a group, or with a folder of it.
    let within = |group: Group, folder: &str| {
        let staged = group == Group::Staged;
        let files = changes.iter().filter(|c| group.kind(c).is_some() && c.path.starts_with(folder));
        let files = files.filter(|c| c.can_move(staged)).map(|c| (*c).clone());
        Picked::Move(files.collect(), staged)
    };
    page(ui, |ui| {
        boxed(ui, "Alterações", HEIGHT, entries.len(), |ui, index, rect| {
            let inside = rect.shrink2(vec2(SPACE_4, 0.0));
            match entries[index] {
                Entry::Group(group, count) => {
                    let color = if group == Group::Conflicted { ALERT } else { TEXT };
                    let title = text(group.title(), TEXT_MD, Weight::Semibold, color);
                    group_head(ui, rect, inside, index == 0, title, count);
                    let label = match (group, all) {
                        (Group::Conflicted, _) => return,
                        (Group::Staged, true) => "Tirar tudo do índice",
                        (Group::Staged, false) => "Tirar os encontrados do índice",
                        (_, true) => "Pôr tudo no índice",
                        (_, false) => "Pôr os encontrados no índice",
                    };
                    let name = format!("{label}: {}", group.title());
                    if action(ui, inside, busy, Button::text(label).named(&name).look(Look::Joined)) {
                        chosen = Some(within(group, ""));
                    }
                }
                Entry::Folder(folder, count, shown) => {
                    if self::folder(ui, rect, inside, folder, count, shown) {
                        toggled = Some(folder);
                    }
                    let label = format!("Pôr a pasta {folder} no índice");
                    if action(ui, inside, busy, Button::icon(icon!("plus"), &label)) {
                        chosen = Some(within(Group::Untracked, folder));
                    }
                }
                Entry::File(group, change, folder) => {
                    let staged = group == Group::Staged;
                    if file(ui, rect, inside, group, change, folder) {
                        chosen = Some(Picked::Open(change, staged));
                    }
                    if !change.can_move(staged) {
                        return;
                    }
                    let (icon, label) = if staged {
                        (icon!("minus"), format!("Tirar {} do índice", change.path))
                    } else {
                        (icon!("plus"), format!("Pôr {} no índice", change.path))
                    };
                    if action(ui, inside, busy, Button::icon(icon, &label)) {
                        chosen = Some(Picked::Move(vec![change.clone()], staged));
                    }
                }
            }
        });
    });
    if let Some(folder) = toggled {
        if !open.remove(folder) {
            open.insert(folder.into());
        }
        ui.data_mut(|d| d.insert_temp(id, open));
    }
    chosen
}

/// At the end of the row, over the button that the row is.
fn action(ui: &mut Ui, inside: Rect, busy: bool, button: Button) -> bool {
    let mut clicked = false;
    buttons(ui, inside.with_max_x(inside.right() - SPACE_4), |ui| {
        clicked = ui.add_enabled(!busy, button).clicked();
    });
    clicked
}

fn folder(ui: &mut Ui, rect: Rect, inside: Rect, name: &str, count: usize, shown: bool) -> bool {
    let count = format!("{} arquivos", number(count as u64));
    let act = if shown { "Recolher" } else { "Mostrar" };
    let clicked = row_button(ui, rect, &format!("{act} a pasta {name}, {count}"));
    let center = pos2(inside.left() + CHEVRON / 2.0, rect.center().y);
    Image::new(icon!("chevron-down"))
        .rotate(if shown { 0.0 } else { -FRAC_PI_2 }, Vec2::splat(0.5))
        .tint(TEXT_SOFT)
        .paint_at(ui, Rect::from_center_size(center, Vec2::splat(CHEVRON)));
    let inside = inside.with_min_x(inside.left() + CHEVRON + SPACE_2);
    let place = inside.with_max_x(inside.right() - ICON_ACTION - STATE);
    let job = path_text(ui, place.width(), name);
    let named = cell(ui, place, |ui| line(ui, job));
    cell(ui, inside.with_min_x(named.rect.right() + SPACE_3), |ui| {
        line(ui, text(count, TEXT_SM, Weight::Regular, TEXT_SOFT));
    });
    clicked
}

fn file(ui: &mut Ui, rect: Rect, inside: Rect, group: Group, change: &FileChange, folder: &str) -> bool {
    let path = &change.path;
    let repository = change.is_repository();
    let inside = inside.with_max_x(inside.right() - ICON_ACTION);
    let (word, color) = match group {
        _ if repository => ("repositório", TEXT_SOFT),
        // The title of the group already says so.
        Group::Conflicted | Group::Untracked => ("", TEXT_SOFT),
        Group::Staged | Group::Unstaged => group.kind(change).map_or(("", TEXT_SOFT), change_look),
    };
    let clicked = !repository && {
        let label = match group {
            Group::Conflicted => format!("Ver {path} em Conflitos"),
            Group::Untracked => format!("Ver o diff de {path}, não rastreado"),
            Group::Staged => format!("Ver o diff de {path}, {word}, no índice"),
            Group::Unstaged => format!("Ver o diff de {path}, {word}, na pasta"),
        };
        row_button(ui, rect, &label)
    };
    let indent = if folder.is_empty() { 0.0 } else { CHEVRON + SPACE_2 };
    let state = inside.with_min_x(inside.right() - STATE);
    let place = Rect::from_x_y_ranges(inside.left() + indent..=state.left() - SPACE_4, inside.y_range());
    let before = change.original_path.as_ref().filter(|_| group.kind(change) == Some(ChangeKind::Renamed));
    let width = place.width() * if before.is_some() { 0.6 } else { 1.0 };
    let job = path_text(ui, width, &path[folder.len()..]);
    let whole = job.text == *path;
    let named = cell(ui, place, |ui| line(ui, job));
    if let Some(before) = before {
        cell(ui, place.with_min_x(named.rect.right() + SPACE_2), |ui| {
            line(ui, text(format!("antes {before}"), TEXT_SM, Weight::Regular, TEXT_SOFT));
        });
    }
    if !whole {
        named.on_hover_text(path);
    }
    cell(ui, state, |ui| line(ui, Cell::text(word, color).0));
    clicked
}

#[cfg(test)]
mod tests {
    use super::*;

    fn change(path: &str, staged: Option<ChangeKind>, unstaged: Option<ChangeKind>) -> FileChange {
        FileChange { path: path.into(), original_path: None, staged, unstaged }
    }

    #[test]
    fn spec_0027_ca_01_a_file_is_in_the_group_of_each_of_its_parts() {
        let (modified, deleted) = (Some(ChangeKind::Modified), Some(ChangeKind::Deleted));
        let files = [
            change("both", modified, deleted),
            change("folder", None, modified),
            change("fight", None, Some(ChangeKind::Conflicted)),
            change("index", deleted, None),
            change("new", None, Some(ChangeKind::Untracked)),
        ];
        let [both, folder, fight, index, new] = files.each_ref();
        let none = BTreeSet::new();
        assert_eq!(
            entries(&files.each_ref(), &[], &none),
            [
                Entry::Group(Group::Conflicted, 1),
                Entry::File(Group::Conflicted, fight, ""),
                Entry::Group(Group::Staged, 2),
                Entry::File(Group::Staged, both, ""),
                Entry::File(Group::Staged, index, ""),
                Entry::Group(Group::Unstaged, 2),
                Entry::File(Group::Unstaged, both, ""),
                Entry::File(Group::Unstaged, folder, ""),
                Entry::Group(Group::Untracked, 1),
                Entry::File(Group::Untracked, new, ""),
            ]
        );
        assert_eq!(
            entries(&[index], &[], &none),
            [Entry::Group(Group::Staged, 1), Entry::File(Group::Staged, index, "")]
        );
    }

    #[test]
    fn spec_0027_ca_02_a_new_folder_is_one_line_until_it_is_opened() {
        let files = ["a.rs", "out-1", "out/a", "out/b/c", "repo/", "só/um", "src/novo"]
            .map(|path| change(path, None, Some(ChangeKind::Untracked)));
        let folders = ["out/", "repo/", "só/"].map(String::from);
        let file = |index: usize, folder| Entry::File(Group::Untracked, &files[index], folder);
        let closed = entries(&files.each_ref(), &folders, &BTreeSet::new());
        let expected = [
            Entry::Group(Group::Untracked, 7),
            file(0, ""),
            file(1, ""),
            Entry::Folder("out/", 2, false),
            file(4, ""),
            file(5, ""),
            file(6, ""),
        ];
        assert_eq!(closed, expected);
        let opened = entries(&files.each_ref(), &folders, &BTreeSet::from(["out/".into()]));
        assert_eq!(opened[3..6], [Entry::Folder("out/", 2, true), file(2, "out/"), file(3, "out/")]);
    }
}
