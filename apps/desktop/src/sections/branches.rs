//! The branches, as on their page on GitHub (SPEC-0018).

use eframe::egui::{Align2, CornerRadius, Id, Role, WidgetInfo};
use grimm_core::contexts::repository::domain::Branch;

use super::*;
use crate::ui::{Toward, gradient};

pub const COLUMNS: [(&str, Width); 4] = [
    ("Branch", Share(0.6, ANY)),
    ("Atualizada", Fixed(112.0)),
    // Its header says each side on its own, over the axis.
    ("Atrás e à frente", Fixed(184.0)),
    ("Acompanha", Share(0.4, 180.0)),
];
const UPDATED: usize = 1;
/// Below this, the name and the distances need the room of the date.
const NARROW: f32 = 720.0;
const HEAD: f32 = 36.0;
const BAR: f32 = 6.0;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum View {
    #[default]
    All,
    Active,
    Stale,
    Remote,
}

const VIEWS: [View; 4] = [View::All, View::Active, View::Stale, View::Remote];

impl View {
    fn title(self) -> &'static str {
        match self {
            Self::All => "Todas",
            Self::Active => "Ativas",
            Self::Stale => "Antigas",
            Self::Remote => "Remotas",
        }
    }

    fn empty(self) -> &'static str {
        match self {
            Self::All => Section::Branches.empty(),
            Self::Active => "Nenhuma branch local, além da padrão, com commit nos últimos 90 dias.",
            Self::Stale => "Nenhuma branch local parada há mais de 90 dias.",
            Self::Remote => "Nenhuma branch remota.",
        }
    }

    fn has(self, branch: &Branch, default: Option<&str>, now: i64) -> bool {
        let own = !branch.is_remote && !default.is_some_and(|name| branch.is_default(name));
        match self {
            Self::All => true,
            Self::Active => own && !branch.is_stale(now),
            Self::Stale => own && branch.is_stale(now),
            Self::Remote => branch.is_remote,
        }
    }

    /// The places of its branches in the list, among the ones the filter found.
    fn pick(self, overview: &Overview, found: &[usize], now: i64) -> Vec<usize> {
        let (branches, default) = (&overview.branches, overview.default_branch.as_deref());
        let mut picked: Vec<_> =
            found.iter().copied().filter(|i| self.has(&branches[*i], default, now)).collect();
        match self {
            // As they come: the current one first.
            Self::All => {}
            // The first ones are the best candidates to be deleted.
            Self::Stale => picked.sort_by_key(|i| branches[*i].date),
            Self::Active | Self::Remote => picked.sort_by_key(|i| std::cmp::Reverse(branches[*i].date)),
        }
        picked
    }
}

/// How long ago it was, in the largest unit that fits.
fn ago(seconds: i64) -> String {
    const HOUR: i64 = 60 * 60;
    const DAY: i64 = 24 * HOUR;
    let (size, one, many) = match seconds {
        ..60 => return "agora".into(),
        60..HOUR => (60, "minuto", "minutos"),
        HOUR..DAY => (HOUR, "hora", "horas"),
        DAY..2_592_000 => (DAY, "dia", "dias"),
        2_592_000..31_536_000 => (30 * DAY, "mês", "meses"),
        _ => (365 * DAY, "ano", "anos"),
    };
    let count = seconds / size;
    format!("há {count} {}", if count == 1 { one } else { many })
}

/// Returns the branch to compare, and with which one.
pub fn show(ui: &mut Ui, rows: &[Row], overview: &Overview, filter: &str) -> Option<Target> {
    if rows.is_empty() {
        blank(ui, Section::Branches.empty());
        return None;
    }
    let (filter, now) = (filter.trim(), Local::now().timestamp());
    let wanted = filter.to_lowercase();
    let found: Vec<_> = (0..rows.len()).filter(|i| rows[*i].search.contains(&wanted)).collect();
    let id = Id::unique("branches");
    let mut view = ui.data(|d| d.get_temp::<View>(id)).unwrap_or_default();
    let mut target = None;
    page(ui, |ui| {
        ui.horizontal(|ui| {
            group(ui, |ui| {
                VIEWS.map(|each| {
                    let label = format!("{} {}", each.title(), each.pick(overview, &found, now).len());
                    let button = ui.add(Button::text(&label).look(Look::Joined).pressed(each == view));
                    if button.clicked() {
                        view = each;
                        ui.data_mut(|d| d.insert_temp(id, each));
                    }
                    button.rect
                })
            });
        });
        ui.add_space(SPACE_2);
        let picked = view.pick(overview, &found, now);
        if picked.is_empty() {
            let message = if filter.is_empty() {
                view.empty().into()
            } else {
                format!("Nada corresponde a “{filter}” em {}.", view.title())
            };
            ui.add_space(SPACE_2);
            ui.label(text(message, TEXT_MD, Weight::Regular, TEXT_SOFT));
            return;
        }
        // On its own, or the limit would send the box back to the top of the page.
        ui.scope(|ui| {
            // It closes before the window does.
            ui.set_max_height(ui.available_height() - SPACE_6);
            target = list(ui, rows, overview, &picked, view, now);
        });
    });
    target
}

fn list(
    ui: &mut Ui,
    rows: &[Row],
    overview: &Overview,
    picked: &[usize],
    view: View,
    now: i64,
) -> Option<Target> {
    let mut target = None;
    let width = ui.available_width() - 2.0 * SPACE_4;
    let dated = width >= NARROW;
    let mut columns = COLUMNS.to_vec();
    if !dated {
        columns[UPDATED].1 = Fixed(0.0);
    }
    columns.push(("", Fixed(ICON_ACTION)));
    let widths = widths(&columns, width);
    let cells = |rect: Rect| {
        let mut left = rect.left() + SPACE_4;
        widths
            .iter()
            .map(|width| {
                let cell = Rect::from_x_y_ranges(left..=left + width - SPACE_4, rect.y_range());
                left += width;
                cell
            })
            .collect::<Vec<_>>()
    };
    let title = |text| crate::ui::text(text, TEXT_SM, Weight::Medium, TEXT_SOFT);

    ui.spacing_mut().item_spacing.y = 0.0;
    let (head, _) = ui.allocate_exact_size(vec2(ui.available_width(), HEAD), Sense::hover());
    let top = CornerRadius { nw: RADIUS, ne: RADIUS, sw: 0, se: 0 };
    ui.painter().rect_filled(head, top, BG_SIDE);
    let heads = cells(head);
    for index in [0, UPDATED, 3].into_iter().filter(|i| *i != UPDATED || dated) {
        cell(ui, heads[index], |ui| crate::ui::line(ui, title(columns[index].0)));
    }
    let [behind, ahead] = sides(heads[2]);
    buttons(ui, behind.with_max_x(behind.right() - SPACE_4), |ui| {
        ui.label(title("Atrás"));
    });
    cell(ui, ahead, |ui| ui.label(title("À frente")));
    rule(ui, head);

    // The same for every view and filter, so that a bar never changes size.
    let most =
        (overview.branches.iter().filter_map(|b| b.base)).map(|d| d.ahead.max(d.behind)).max().unwrap_or(0);
    let area = lines(ui, view.title(), 2.0 * (CODE_LINE + SPACE_2), picked.len(), |ui, index, rect| {
        let (row, branch) = (&rows[picked[index]], &overview.branches[picked[index]]);
        let [name, subject, upstream, hash] = row.cells.as_slice() else { return };
        let places = cells(rect);

        let named = places[0].shrink2(vec2(0.0, SPACE_2));
        let top = named.with_max_y(named.top() + CODE_LINE);
        // The marks stay whole: the name gives way.
        let marks = Pills::new(ui, &row.refs, top.width() * 0.6);
        let shown = copyable(ui, top.with_max_x(top.right() - marks.width - SPACE_2), name.clone());
        cell(ui, top.with_min_x(shown.rect.right() + SPACE_2), |ui| marks.show(ui));
        let bottom = named.with_min_y(named.bottom() - CODE_LINE);
        let hashed = copyable(ui, bottom, hash.clone());
        copyable(ui, bottom.with_min_x(hashed.rect.right() + SPACE_3), subject.clone());

        if dated {
            let when = Cell::text(&ago(now - branch.date), TEXT_SOFT).0;
            copyable(ui, places[UPDATED], when).on_hover_text(date(branch.date));
        }
        if let Some((base, default)) = branch.base.zip(overview.default_branch.as_deref()) {
            gap(ui, places[2], base, most, default, branch.is_default(default));
        }
        copyable(ui, places[3], upstream.clone());
        buttons(ui, places[4].with_max_x(places[4].right() - SPACE_4), |ui| {
            compare(ui, branch, overview, &mut target);
        });
    });
    let edge = Stroke::new(1.0, LINE);
    ui.painter().rect_stroke(head.union(area), RADIUS, edge, StrokeKind::Inside);
    target
}

/// Behind and ahead, on each side of the axis.
fn sides(rect: Rect) -> [Rect; 2] {
    let axis = rect.center().x;
    [rect.with_max_x(axis - SPACE_2), rect.with_min_x(axis + SPACE_2)]
}

/// The bar of `count` commits, that leaves the axis for the outer edge of its side. One is already seen.
fn length(count: u32, most: u32, room: f32) -> f32 {
    if count == 0 { 0.0 } else { (count as f32 / most.max(1) as f32 * room).max(BAR / 2.0) }
}

/// How far a branch is from the default one.
fn gap(ui: &mut Ui, rect: Rect, base: Distance, most: u32, default: &str, is_default: bool) {
    let Distance { ahead, behind } = base;
    if is_default && (ahead, behind) == (0, 0) {
        return;
    }
    let merged = ahead == 0 && !is_default;
    let label = match (merged, behind) {
        (false, _) => distance(ahead, behind),
        (true, 0) => "integrada".into(),
        (true, _) => format!("integrada, {behind} atrás"),
    };
    let response = ui.interact(rect, ui.scope_id().with("gap"), Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(Role::Image, true, &label));
    response.on_hover_text(distance_from(ahead, behind, default));

    let [left, right] = sides(rect);
    let font = ui_font(TEXT_SM, Weight::Regular);
    let ink = |count: u32| if count > 0 { TEXT } else { TEXT_SOFT };
    let number = rect.center().y - CODE_LINE / 2.0;
    let own = if merged { "integrada".into() } else { ahead.to_string() };
    ui.painter().text(pos2(left.right(), number), Align2::RIGHT_CENTER, behind, font.clone(), TEXT_SOFT);
    ui.painter().text(pos2(right.left(), number), Align2::LEFT_CENTER, own, font, ink(ahead));

    let axis = rect.center().x;
    let y = rect.center().y + CODE_LINE / 2.0 - BAR / 2.0;
    let room = rect.width() / 2.0;
    let bar = |from: f32, to: f32| Rect::from_x_y_ranges(from..=to, y..=y + BAR);
    // The light end is where the value ends, on both sides.
    if behind > 0 {
        let radius = CornerRadius { nw: 3, sw: 3, ne: 0, se: 0 };
        let [low, high] = CHART_OTHERS;
        let place = bar(axis - length(behind, most, room), axis);
        ui.painter().add(gradient(ui.ctx(), place, radius, [high, low], Toward::Right));
    }
    if ahead > 0 {
        let radius = CornerRadius { nw: 0, sw: 0, ne: 3, se: 3 };
        let place = bar(axis, axis + length(ahead, most, room));
        ui.painter().add(gradient(ui.ctx(), place, radius, CHART_AGES[0], Toward::Right));
    }
    let line = rect.shrink2(vec2(0.0, SPACE_3));
    ui.painter().vline(axis, line.y_range(), Stroke::new(1.0, LINE_STRONG));
}

fn compare(ui: &mut Ui, branch: &Branch, overview: &Overview, target: &mut Option<Target>) {
    let upstream = branch.upstream.as_ref().filter(|u| !u.gone).map(|u| &u.name);
    let default = overview.default_branch.as_ref().filter(|name| Some(*name) != upstream);
    let bases: Vec<_> = upstream.into_iter().chain(default).filter(|name| **name != branch.name).collect();
    if bases.is_empty() {
        return;
    }
    popover(ui, icon!("compare"), &format!("Comparar {}", branch.name), false, |ui| {
        for base in bases {
            if menu_item(ui, true, &format!("Comparar com {base}")).clicked() {
                *target = Some(Target::Branch {
                    name: branch.name.clone(),
                    reference: branch.reference(),
                    base: base.clone(),
                });
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use grimm_core::contexts::repository::domain::{Head, Status};

    use super::*;

    const DAY: i64 = 24 * 60 * 60;

    #[test]
    fn spec_0018_ca_01_each_view_has_its_branches_in_its_order() {
        let now = 1000 * DAY;
        let branch = |name: &str, is_remote: bool, days: i64| Branch {
            name: name.into(),
            is_current: name == "atual",
            is_remote,
            upstream: None,
            base: None,
            hash: String::new(),
            subject: String::new(),
            date: now - days * DAY,
        };
        let overview = Overview {
            status: Status { head: Head::Branch("atual".into()), changes: Vec::new() },
            branches: vec![
                branch("atual", false, 200),
                branch("nova", false, 1),
                branch("limite", false, 90),
                branch("parada", false, 91),
                branch("main", false, 300),
                branch("esquecida", false, 400),
                branch("origin/nova", true, 1),
                branch("origin/main", true, 300),
            ],
            commits: Vec::new(),
            tags: Vec::new(),
            remotes: Vec::new(),
            stashes: Vec::new(),
            default_branch: Some("origin/main".into()),
            last_fetch: None,
        };
        let all: Vec<_> = (0..overview.branches.len()).collect();
        let names = |view: View, found: &[usize]| {
            let picked = view.pick(&overview, found, now);
            picked.into_iter().map(|i| overview.branches[i].name.as_str()).collect::<Vec<_>>()
        };
        assert_eq!(View::All.pick(&overview, &all, now), all);
        assert_eq!(names(View::Active, &all), ["nova", "limite"]);
        assert_eq!(names(View::Stale, &all), ["esquecida", "atual", "parada"]);
        assert_eq!(names(View::Remote, &all), ["origin/nova", "origin/main"]);
        assert_eq!(names(View::Stale, &[1, 3]), ["parada"]);
    }

    #[test]
    fn spec_0018_ca_04_bars_share_a_scale_and_one_commit_is_seen() {
        assert_eq!(length(0, 80, 92.0), 0.0);
        assert_eq!(length(80, 80, 92.0), 92.0);
        assert_eq!(length(40, 80, 92.0), 46.0);
        assert_eq!(length(1, 100_000, 92.0), BAR / 2.0);
        let [behind, ahead] = sides(Rect::from_min_size(pos2(10.0, 0.0), vec2(168.0, 56.0)));
        assert!(behind.right() < ahead.left() && behind.width() == ahead.width());
    }

    #[test]
    fn spec_0018_ca_05_the_time_since_a_commit_is_in_the_largest_unit() {
        const HOUR: i64 = 60 * 60;
        for (seconds, said) in [
            // The clock of who committed may be ahead.
            (-HOUR, "agora"),
            (59, "agora"),
            (60, "há 1 minuto"),
            (59 * 60, "há 59 minutos"),
            (HOUR, "há 1 hora"),
            (23 * HOUR, "há 23 horas"),
            (DAY, "há 1 dia"),
            (29 * DAY, "há 29 dias"),
            (30 * DAY, "há 1 mês"),
            (364 * DAY, "há 12 meses"),
            (365 * DAY, "há 1 ano"),
            (800 * DAY, "há 2 anos"),
        ] {
            assert_eq!(ago(seconds), said);
        }
    }
}
