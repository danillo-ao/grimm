//! Which project is active, and choosing another one (SPEC-0015).

use std::path::{Path, PathBuf};

use eframe::egui::text::{LayoutJob, TextWrapping};
use eframe::egui::{
    self, Align2, Color32, Frame, Image, Key, Margin, Modifiers, Popup, PopupCloseBehavior, Rect, Role,
    ScrollArea, Sense, Stroke, StrokeKind, Ui, UiBuilder, WidgetInfo, pos2, vec2,
};

use crate::app::SECTION;
use crate::backend::ProjectView;
use crate::tokens::*;
use crate::ui::{Button, Look, field, focus_ring, icon, paint_icon, text};

const SWITCHER: f32 = 44.0;
const LIST: f32 = 360.0;

pub enum Pick {
    /// A folder still to be chosen.
    Open,
    Activate(PathBuf),
    Close(PathBuf),
}

/// The projects that answer to `filter`, those of the same folder together, in the order they were opened.
fn matching<'a>(projects: &'a [ProjectView], filter: &str) -> Vec<&'a ProjectView> {
    let wanted = filter.trim().to_lowercase();
    let search = |value: &dyn Fn(&ProjectView) -> String| -> Vec<&ProjectView> {
        projects.iter().filter(|p| value(p).to_lowercase().contains(&wanted)).collect()
    };
    let mut found = search(&|p| p.project.name.clone());
    if found.is_empty() {
        found = search(&|p| p.project.root.to_string_lossy().into_owned());
    }
    found.sort_by_key(|p| projects.iter().position(|q| folder(q) == folder(p)));
    found
}

fn folder(view: &ProjectView) -> &Path {
    view.project.root.parent().unwrap_or(Path::new(""))
}

/// The path without as much of its start as it takes for `fits`: the end is what tells folders apart.
pub fn short_path(path: &Path, fits: impl Fn(&str) -> bool) -> String {
    let home =
        std::env::home_dir().and_then(|home| path.strip_prefix(home).ok().map(|p| Path::new("~").join(p)));
    let full = home.as_deref().unwrap_or(path).to_string_lossy().into_owned();
    if fits(&full) {
        return full;
    }
    let cuts = full.match_indices(['/', '\\']).map(|(at, _)| at).filter(|at| *at > 0);
    let mut shorter = cuts.map(|at| format!("…{}", &full[at..])).peekable();
    while let Some(path) = shorter.next() {
        if fits(&path) || shorter.peek().is_none() {
            return path;
        }
    }
    full
}

/// Text that ends in an ellipsis when it does not fit, centered on `y`. Returns where it ends.
fn paint_line(
    ui: &Ui,
    value: &str,
    font: egui::FontId,
    color: Color32,
    left: f32,
    right: f32,
    y: f32,
) -> f32 {
    let mut job = LayoutJob::simple_singleline(value.into(), font, color);
    job.wrap = TextWrapping::truncate_at_width((right - left).max(0.0));
    let galley = ui.painter().layout_job(job);
    let size = galley.size();
    ui.painter().galley(pos2(left, y - size.y / 2.0), galley, color);
    left + size.x
}

#[derive(Default)]
pub struct Switcher {
    filter: String,
    /// The one Enter picks.
    at: usize,
}

impl Switcher {
    pub fn show(&mut self, ui: &mut Ui, projects: &[ProjectView]) -> Option<Pick> {
        let active = projects.iter().find(|p| p.active);
        let button = switcher_button(ui, projects, active);
        let opened = button.clicked();
        if opened {
            self.filter.clear();
            self.at = matching(projects, "").iter().position(|p| p.active).unwrap_or(0);
        }
        let popup = Popup::from_toggle_button_response(&button)
            .gap(SPACE_1)
            .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
            .accessible_name("Projetos");
        let pick = popup.show(|ui| {
            ui.set_width(LIST);
            let pick = self.content(ui, projects, opened);
            if matches!(pick, Some(Pick::Open | Pick::Activate(_))) {
                ui.close();
            }
            if ui.input(|i| i.key_pressed(Key::Escape)) {
                button.request_focus();
            }
            pick
        });
        // Choosing the active one only closes the list.
        pick?.inner.filter(
            |pick| !matches!(pick, Pick::Activate(root) if active.is_some_and(|p| p.project.root == *root)),
        )
    }

    fn content(&mut self, ui: &mut Ui, projects: &[ProjectView], opened: bool) -> Option<Pick> {
        let mut pick = None;
        if !projects.is_empty() {
            // Before the field, which would keep them for its cursor.
            let step = ui.input_mut(|i| {
                i.count_and_consume_key(Modifiers::NONE, Key::ArrowDown) as isize
                    - i.count_and_consume_key(Modifiers::NONE, Key::ArrowUp) as isize
            });
            let search = field(ui, &mut self.filter, "Buscar projeto", "Buscar projeto", LIST);
            if opened {
                search.request_focus();
            }
            if search.changed() {
                self.at = 0;
            }
            let found = matching(projects, &self.filter);
            self.at = self.at.saturating_add_signed(step).min(found.len().saturating_sub(1));
            if search.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                match found.get(self.at) {
                    Some(view) => pick = Some(Pick::Activate(view.project.root.clone())),
                    None => search.request_focus(),
                }
            }
            if found.is_empty() {
                let message = format!("Nada corresponde a “{}”.", self.filter.trim());
                ui.add_space(SPACE_2);
                ui.horizontal(|ui| {
                    ui.add_space(SPACE_3);
                    ui.label(text(message, TEXT_MD, Weight::Regular, TEXT_SOFT));
                });
                ui.add_space(SPACE_2);
            } else {
                let moved = (step != 0 || opened || search.changed()).then_some(self.at);
                let height = (ui.ctx().content_rect().height() - 240.0).min(440.0);
                pick = list(ui, &found, height, Some(self.at), moved).or(pick);
            }
            let (rule, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
            ui.painter().rect_filled(rule, 0, LINE);
        }
        if open_item(ui) {
            pick = Some(Pick::Open);
        }
        pick
    }
}

fn switcher_button(ui: &mut Ui, projects: &[ProjectView], active: Option<&ProjectView>) -> egui::Response {
    let (rect, button) = ui.allocate_exact_size(vec2(ui.available_width(), SWITCHER), Sense::click());
    let name = match active {
        Some(view) => &view.project.name,
        None if projects.is_empty() => "Nenhum projeto",
        None => "Escolher projeto",
    };
    // Two projects with the same name need the folder to be told apart.
    let twin = active.and_then(|view| {
        let same = projects.iter().filter(|p| p.project.name == view.project.name).count() > 1;
        same.then(|| folder(view).file_name().unwrap_or_default().to_string_lossy())
    });
    let label = match (active, &twin) {
        (Some(_), Some(folder)) => format!("Trocar de projeto: {name}, em {folder}"),
        (Some(_), None) => format!("Trocar de projeto: {name}"),
        (None, _) => name.to_owned(),
    };
    button.widget_info(|| WidgetInfo::labeled(Role::Button, true, &label));

    let open = Popup::is_id_open(ui.ctx(), Popup::default_response_id(&button));
    let (fill, border) = match (open, button.hovered()) {
        (true, _) => (BG_HOVER, LINE_STRONG),
        (false, true) => (BG_HOVER, LINE),
        (false, false) => (BG_RAISED, LINE),
    };
    ui.painter().rect(rect, RADIUS, fill, Stroke::new(1.0, border), StrokeKind::Inside);
    let y = rect.center().y;
    let mark = Rect::from_center_size(pos2(rect.left() + SPACE_2 + 14.0, y), vec2(28.0, 28.0));
    Image::new(egui::include_image!("../assets/mark.png")).paint_at(ui, mark);
    paint_icon(ui, icon!("chevron-down"), pos2(rect.right() - SPACE_2 - 9.0, y), 18.0, TEXT_SOFT);

    let (left, right) = (mark.right() + SPACE_2, rect.right() - SPACE_2 - 18.0 - SPACE_1);
    // The name gives up room so that the folder is always there.
    let room = if twin.is_some() { (right - left) * 0.6 } else { right - left };
    let end = paint_line(ui, name, ui_font(TEXT_MD, Weight::Semibold), TEXT, left, left + room, y);
    if let Some(folder) = &twin {
        paint_line(ui, folder, ui_font(TEXT_SM, Weight::Regular), TEXT_SOFT, end + SPACE_2, right, y);
    }
    focus_ring(ui, rect, &button);
    match active {
        Some(view) if !open => button.on_hover_text(view.project.root.to_string_lossy()),
        _ => button,
    }
}

fn open_item(ui: &mut Ui) -> bool {
    let name = "Abrir projeto";
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), SECTION), Sense::click());
    response.widget_info(|| WidgetInfo::labeled(Role::Button, true, name));
    if response.hovered() {
        ui.painter().rect_filled(rect, RADIUS, BG_HOVER);
    }
    let y = rect.center().y;
    paint_icon(ui, icon!("folder-add"), pos2(rect.left() + SPACE_3 + 9.0, y), 18.0, TEXT_SOFT);
    let left = pos2(rect.left() + SPACE_3 + 18.0 + SPACE_2, y);
    ui.painter().text(left, Align2::LEFT_CENTER, name, ui_font(TEXT_MD, Weight::Regular), TEXT);
    focus_ring(ui, rect.shrink(2.0), &response);
    response.clicked()
}

/// The projects under the folder they are in. `at` is the one Enter picks, and `moved` the one to bring
/// into view.
fn list(
    ui: &mut Ui,
    found: &[&ProjectView],
    height: f32,
    at: Option<usize>,
    moved: Option<usize>,
) -> Option<Pick> {
    let mut pick = None;
    ScrollArea::vertical().max_height(height).show(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 2.0;
        let mut last = None;
        for (index, view) in found.iter().enumerate() {
            let folder = folder(view);
            if last.replace(folder) != Some(folder) {
                if index > 0 {
                    ui.add_space(SPACE_2);
                }
                heading(ui, folder);
            }
            let (clicked, rect) = ui.push_id(&view.project.root, |ui| row(ui, view, at == Some(index))).inner;
            if moved == Some(index) {
                ui.scroll_to_rect(rect, None);
            }
            pick = clicked.or(pick.take());
        }
    });
    pick
}

fn heading(ui: &mut Ui, folder: &Path) {
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 24.0), Sense::hover());
    let font = ui_font(TEXT_SM, Weight::Regular);
    let width = rect.width() - 2.0 * SPACE_3;
    let fits =
        |path: &str| ui.painter().layout_no_wrap(path.into(), font.clone(), TEXT_SOFT).size().x <= width;
    let path = short_path(folder, fits);
    response.widget_info(|| WidgetInfo::labeled(Role::Label, true, &path));
    paint_line(
        ui,
        &path,
        font.clone(),
        TEXT_SOFT,
        rect.left() + SPACE_3,
        rect.right() - SPACE_3,
        rect.center().y,
    );
    response.on_hover_text(folder.to_string_lossy());
}

fn row(ui: &mut Ui, view: &ProjectView, chosen: bool) -> (Option<Pick>, Rect) {
    let name = &view.project.name;
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), SECTION), Sense::hover());
    let over = ui.rect_contains_pointer(rect);
    let select =
        ui.interact(rect.with_max_x(rect.right() - CONTROL), ui.scope_id().with("select"), Sense::click());
    select.widget_info(|| WidgetInfo::selected(Role::Button, true, view.active, name));
    if over || chosen {
        ui.painter().rect_filled(rect, RADIUS, if over { LINE } else { BG_HOVER });
    }
    let y = rect.center().y;
    let mut right = select.rect.right() - SPACE_1;
    if !view.available {
        let missing = "Pasta não encontrada";
        let font = ui_font(TEXT_SM, Weight::Regular);
        let painted = ui.painter().text(pos2(right, y), Align2::RIGHT_CENTER, missing, font, TEXT_SOFT);
        right = painted.left() - SPACE_2;
    }
    let weight = if view.active { Weight::Semibold } else { Weight::Regular };
    let color = if view.available { TEXT } else { TEXT_SOFT };
    paint_line(ui, name, ui_font(TEXT_MD, weight), color, rect.left() + SPACE_3, right, y);
    focus_ring(ui, select.rect.shrink(2.0), &select);

    // Takes the place of the mark when the pointer or the keyboard gets to it.
    let place = Rect::from_center_size(pos2(rect.right() - CONTROL / 2.0, y), vec2(CONTROL, CONTROL));
    let id = ui.scope_id().with("close");
    let focused = ui.data(|d| d.get_temp(id)).unwrap_or(false);
    let shown = over || focused;
    if view.active && !shown {
        paint_icon(ui, icon!("tick"), place.center(), 18.0, TEXT);
    }
    let close = ui
        .scope_builder(UiBuilder::new().max_rect(place), |ui| {
            ui.set_opacity(if shown { 1.0 } else { 0.0 });
            ui.add(Button::icon(icon!("cancel"), &format!("Fechar {name}")))
        })
        .inner;
    if close.has_focus() != focused {
        ui.data_mut(|d| d.insert_temp(id, close.has_focus()));
        ui.request_repaint();
    }
    let root = || view.project.root.clone();
    let pick = if close.clicked() {
        Some(Pick::Close(root()))
    } else {
        select.clicked().then(|| Pick::Activate(root()))
    };
    (pick, rect)
}

/// The page while no project is active.
pub fn welcome(ui: &mut Ui, projects: &[ProjectView]) -> Option<Pick> {
    let (title, body) = if projects.is_empty() {
        (
            "Abra um projeto Git",
            "Escolha a pasta de um repositório. Ela entra na lista de projetos, e a CLI passa a enxergá-la também.",
        )
    } else {
        ("Escolha um projeto", "O Grimm atua em um projeto por vez.")
    };
    let found = matching(projects, "");
    let area = ui.available_rect_before_wrap();
    let groups = 1 + found.windows(2).filter(|pair| folder(pair[0]) != folder(pair[1])).count();
    let rows = found.len() as f32 * (SECTION + 2.0) + groups as f32 * (24.0 + 2.0 + SPACE_2);
    let rows = if found.is_empty() { 0.0 } else { rows.min(area.height() - 220.0) };
    let mark = if projects.is_empty() { 64.0 } else { 0.0 };
    let size = vec2(440.0_f32.min(area.width() - 48.0), 160.0 + rows + mark);
    let block = Rect::from_center_size(area.center(), size);
    ui.scope_builder(UiBuilder::new().max_rect(block), |ui| {
        ui.spacing_mut().item_spacing.y = SPACE_3;
        // Seen once, on the first run: there is room to say whose window this is.
        if projects.is_empty() {
            ui.add(
                Image::new(egui::include_image!("../assets/mark.png")).fit_to_exact_size(vec2(mark, mark)),
            );
        }
        ui.label(text(title, TEXT_LG, Weight::Semibold, TEXT));
        ui.label(text(body, TEXT_MD, Weight::Regular, TEXT_SOFT));
        ui.add_space(SPACE_2);
        let mut pick = None;
        if !found.is_empty() {
            // The text of the rows starts where the title does.
            let margin = Margin::symmetric(-(SPACE_3 as i8), 0);
            pick = Frame::new().outer_margin(margin).show(ui, |ui| list(ui, &found, rows, None, None)).inner;
        }
        // The main action is choosing one of the list, when there is a list.
        let look = if found.is_empty() { Look::Primary } else { Look::Plain };
        if ui.add(Button::text("Abrir projeto").look(look)).clicked() {
            pick = Some(Pick::Open);
        }
        pick
    })
    .inner
}

#[cfg(test)]
mod tests {
    use grimm_core::contexts::workspace::domain::Project;

    use super::*;

    fn views(roots: &[&str]) -> Vec<ProjectView> {
        let view =
            |root: &&str| ProjectView { project: Project::at(root.into()), active: false, available: true };
        roots.iter().map(view).collect()
    }

    fn found(projects: &[ProjectView], filter: &str) -> Vec<String> {
        matching(projects, filter).iter().map(|p| p.project.root.to_string_lossy().into_owned()).collect()
    }

    #[test]
    fn spec_0015_ca_02_projects_of_a_folder_are_together_in_the_order_they_were_opened() {
        let projects = views(&["/b/dois", "/a/um", "/b/um"]);
        assert_eq!(found(&projects, ""), ["/b/dois", "/b/um", "/a/um"]);
    }

    #[test]
    fn spec_0015_ca_03_the_name_comes_before_the_path_whatever_the_case() {
        let projects = views(&["/loja/api", "/casa/Loja", "/casa/site"]);
        assert_eq!(found(&projects, " LOJA "), ["/casa/Loja"]);
        assert_eq!(found(&projects, "casa"), ["/casa/Loja", "/casa/site"]);
        assert!(found(&projects, "nada").is_empty());
    }

    #[test]
    fn a_long_path_loses_its_start_and_never_its_end() {
        let path = Path::new("/um/dois/tres");
        assert_eq!(short_path(path, |_| true), "/um/dois/tres");
        assert_eq!(short_path(path, |p| p.chars().count() <= 11), "…/dois/tres");
        assert_eq!(short_path(path, |_| false), "…/tres");
        assert_eq!(short_path(Path::new("/"), |_| false), "/");
    }
}
