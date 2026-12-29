//! The commits of every branch, and the lines that join them (SPEC-0011).

use eframe::egui::epaint::CubicBezierShape;
use eframe::egui::{Color32, Rect, Role, Sense, Stroke, Ui, WidgetInfo, pos2, vec2};
use grimm_core::contexts::repository::domain::GraphRow;

use crate::sections::{COMMIT_COLUMNS, Cell, Pills, Width, blank, cell, page, short_date, table};
use crate::tokens::*;
use crate::ui::{focus_ring, line};

/// The width of a column of the drawing.
const LANE: f32 = 16.0;
const DOT: f32 = 4.5;

pub struct Tree {
    rows: Vec<GraphRow>,
    /// What the filter searches in each row, in lower case.
    search: Vec<String>,
    lanes: usize,
}

impl Tree {
    pub fn new(rows: Vec<GraphRow>) -> Self {
        let search = |row: &GraphRow| {
            let c = &row.commit;
            format!("{} {} {} {}", c.subject, c.author, c.hash, c.refs.join(" ")).to_lowercase()
        };
        Self {
            search: rows.iter().map(search).collect(),
            lanes: rows.iter().map(GraphRow::width).max().unwrap_or(0),
            rows,
        }
    }

    /// Returns the hash of the commit to open.
    pub fn show(&self, ui: &mut Ui, filter: &str) -> Option<String> {
        if self.rows.is_empty() {
            blank(ui, "Este repositório ainda não tem commits.");
            return None;
        }
        let filter = filter.trim();
        let wanted = filter.to_lowercase();
        let found: Vec<_> =
            (0..self.rows.len()).filter(|index| self.search[*index].contains(&wanted)).collect();
        if found.is_empty() {
            blank(ui, &format!("Nada corresponde a “{filter}”."));
            return None;
        }
        let mut opened = None;
        page(ui, |ui| {
            // The lines would join commits that the filter hides.
            let drawn = filter.is_empty();
            let room = self.lanes as f32 * LANE + SPACE_4;
            let graph = if drawn { room.min(ui.available_width() * 0.35) } else { 0.0 };
            let [subject, author, date, hash] = COMMIT_COLUMNS;
            let columns = [("", Width::Fixed(graph)), subject, author, date, hash];
            table(ui, "Árvore", &columns, 36.0, found.len(), |ui, index, rects| {
                let row = &self.rows[found[index]];
                if open(ui, row, rects[0].union(rects[4]).expand2(vec2(0.0, -0.5))) {
                    opened = Some(row.commit.hash.clone());
                }
                if drawn {
                    draw(ui, row, rects[0]);
                }
                let c = &row.commit;
                cell(ui, rects[1], |ui| {
                    let pills = Pills::new(ui, &c.refs, rects[1].width() * 0.6);
                    if pills.width > 0.0 {
                        pills.show(ui);
                    }
                    line(ui, Cell::text(&c.subject, TEXT).0);
                });
                let cells = [
                    Cell::text(&c.author, TEXT_SOFT),
                    Cell::text(&short_date(c.date), TEXT_SOFT),
                    Cell::hash(&c.hash),
                ];
                for (content, rect) in cells.into_iter().zip(&rects[2..]) {
                    cell(ui, *rect, |ui| {
                        line(ui, content.0);
                    });
                }
            });
        });
        opened
    }
}

/// The whole row is a button.
fn open(ui: &mut Ui, row: &GraphRow, rect: Rect) -> bool {
    let response = ui.interact(rect, ui.scope_id().with("open"), Sense::click());
    let kind = if row.commit.parents.len() > 1 { "Ver o merge" } else { "Ver o commit" };
    let label = format!("{kind} {}: {}", row.commit.hash, row.commit.subject);
    response.widget_info(|| WidgetInfo::labeled(Role::Button, true, &label));
    if ui.rect_contains_pointer(rect) {
        ui.painter().rect_filled(rect, RADIUS, BG_HOVER);
    }
    focus_ring(ui, rect.shrink(1.0), &response);
    response.clicked()
}

fn color(lane: usize) -> Color32 {
    LANES[lane % LANES.len()]
}

fn draw(ui: &Ui, row: &GraphRow, rect: Rect) {
    // One pixel over the rule between the rows, so that the lines are not cut.
    let rect = rect.with_min_y(rect.top() - 1.0);
    let painter = ui.painter().with_clip_rect(ui.clip_rect().intersect(rect.expand2(vec2(SPACE_2, 0.0))));
    let x = |lane: usize| rect.left() + LANE * (lane as f32 + 0.5);
    let node = pos2(x(row.lane), rect.center().y);
    let stroke = |lane: usize| Stroke::new(2.0, color(lane));
    for lane in &row.through {
        painter.vline(x(*lane), rect.y_range(), stroke(*lane));
    }
    for (lanes, edge) in [(&row.above, rect.top()), (&row.below, rect.bottom())] {
        for lane in lanes {
            let bend = pos2(x(*lane), node.y);
            let points = [pos2(x(*lane), edge), bend, bend, node];
            let curve =
                CubicBezierShape::from_points_stroke(points, false, Color32::TRANSPARENT, stroke(*lane));
            painter.add(curve);
        }
    }
    // A merge is hollow.
    let fill = if row.commit.parents.len() > 1 { BG } else { color(row.lane) };
    painter.circle(node, DOT, fill, stroke(row.lane));
}
