//! The active project in charts (SPEC-0009).

use chrono::{Local, TimeZone};
use eframe::egui::{
    Align2, CornerRadius, Frame, Rect, Role, ScrollArea, Sense, Shape, Stroke, StrokeKind, Ui, WidgetInfo,
    pos2, vec2,
};
use grimm_core::contexts::repository::domain::{BRANCH_AGES, Summary, WEEKS};

use crate::sections::{change_look, page};
use crate::tokens::*;
use crate::ui::{Toward, gradient, line, text};

/// Authors with a bar of their own; the others share one.
const AUTHORS: usize = 5;
const BAR_ROW: f32 = 40.0;

/// A name, its value and the colors of its bar.
pub type Bar = (String, usize, Fade);

pub fn show(ui: &mut Ui, summary: &Summary) {
    let lists: [(&str, &str, Vec<Bar>); 3] = [
        ("Autores", "Nenhum commit no período.", authors(summary)),
        ("Branches por último commit", "Nenhuma branch ainda.", branches(summary)),
        ("Alterações por tipo", "Nada alterado desde o último commit.", changes(summary)),
    ];
    let rows = lists.iter().map(|(_, _, bars)| bars.len()).max().unwrap_or(0);
    page(ui, |ui| {
        ScrollArea::vertical().id_salt("summary").auto_shrink([false, false]).show(ui, |ui| {
            ui.spacing_mut().item_spacing = vec2(SPACE_4, SPACE_4);
            panel(ui, "Commits por semana", 0.0, |ui| weeks(ui, summary));
            let list = |ui: &mut Ui, (title, empty, bars): &(&str, &str, Vec<Bar>), height: f32| {
                panel(ui, title, height, |ui| {
                    if bars.iter().all(|(_, n, _)| *n == 0) {
                        ui.label(text(*empty, TEXT_MD, Weight::Regular, TEXT_SOFT));
                    } else {
                        horizontal(ui, bars);
                    }
                });
            };
            if ui.available_width() < 720.0 {
                lists.iter().for_each(|l| list(ui, l, 0.0));
            } else {
                // As tall as the longest one.
                let height = rows as f32 * BAR_ROW + 28.0;
                ui.columns(lists.len(), |columns| {
                    columns.iter_mut().zip(&lists).for_each(|(ui, l)| list(ui, l, height));
                });
            }
        });
    });
}

pub fn panel(ui: &mut Ui, title: &str, height: f32, content: impl FnOnce(&mut Ui)) {
    // Its size is only known after the content, which goes over it.
    let back = ui.painter().add(Shape::Noop);
    let panel = Frame::new().inner_margin(SPACE_4).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.set_min_height(height);
        ui.spacing_mut().item_spacing.y = SPACE_2;
        line(ui, text(title, TEXT_MD, Weight::Semibold, TEXT));
        content(ui);
    });
    let rect = panel.response.rect;
    ui.painter().set(back, gradient(ui.ctx(), rect, RADIUS_LG, PANEL, Toward::Bottom));
    ui.painter().rect_stroke(rect, RADIUS_LG, Stroke::new(1.0, LINE), StrokeKind::Inside);
}

fn authors(summary: &Summary) -> Vec<Bar> {
    let (shown, others) = summary.authors.split_at(summary.authors.len().min(AUTHORS));
    let mut bars: Vec<Bar> = shown.iter().map(|(name, n)| (name.clone(), *n, CHART_COMMITS)).collect();
    if !others.is_empty() {
        let commits = others.iter().map(|(_, n)| n).sum();
        bars.push((format!("Outros ({})", others.len()), commits, CHART_OTHERS));
    }
    bars
}

fn branches(summary: &Summary) -> Vec<Bar> {
    let name = |index: usize| match (index.checked_sub(1).map(|i| BRANCH_AGES[i]), BRANCH_AGES.get(index)) {
        (None, Some(to)) => format!("Até {to} dias"),
        (Some(from), Some(to)) => format!("De {} a {to} dias", from + 1),
        (from, None) => format!("Mais de {} dias", from.unwrap_or_default()),
    };
    summary.branches.iter().enumerate().map(|(index, n)| (name(index), *n, CHART_AGES[index])).collect()
}

fn changes(summary: &Summary) -> Vec<Bar> {
    let bar = |(kind, n): &(_, usize)| {
        let (name, color) = change_look(*kind);
        let mut name = name.to_owned();
        name[..1].make_ascii_uppercase();
        (name, *n, state_fade(color))
    };
    summary.changes.iter().map(bar).collect()
}

pub fn day(unix: i64) -> String {
    Local.timestamp_opt(unix, 0).single().map(|d| d.format("%d/%m").to_string()).unwrap_or_default()
}

fn weeks(ui: &mut Ui, summary: &Summary) {
    let total: usize = summary.weeks.iter().sum();
    if total == 0 {
        let empty = format!("Nenhum commit nas últimas {WEEKS} semanas.");
        ui.label(text(empty, TEXT_MD, Weight::Regular, TEXT_SOFT));
        return;
    }
    let commits = |n: usize| if n == 1 { "1 commit".into() } else { format!("{n} commits") };
    let note = format!("{} em {WEEKS} semanas. A data é o primeiro dia de cada uma.", commits(total));
    line(ui, text(note, TEXT_SM, Weight::Regular, TEXT_SOFT));

    let most = summary.weeks.iter().max().copied().unwrap_or(1) as f32;
    let (area, _) = ui.allocate_exact_size(vec2(ui.available_width(), 200.0), Sense::hover());
    let base = area.bottom() - 24.0;
    let tallest = base - area.top() - 20.0;
    let slot = area.width() / WEEKS as f32;
    for (index, n) in summary.weeks.iter().copied().enumerate() {
        let left = area.left() + index as f32 * slot;
        let place = Rect::from_min_max(pos2(left, area.top()), pos2(left + slot, area.bottom()));
        let (from, to) = summary.week(index);
        let label = format!("{} a {}: {}", day(from), day(to), commits(n));
        let response = ui.interact(place, ui.scope_id().with(index), Sense::hover());
        response.widget_info(|| WidgetInfo::labeled(Role::Image, true, &label));

        let x = place.center().x;
        let top = base - (n as f32 / most * tallest).max(if n > 0 { 2.0 } else { 0.0 });
        let bar = Rect::from_x_y_ranges(x - 12.0..=x + 12.0, top..=base);
        let [low, high] = if response.hovered() { CHART_COMMITS_OVER } else { CHART_COMMITS };
        let radius = CornerRadius { nw: 4, ne: 4, sw: 0, se: 0 };
        let font = ui_font(TEXT_SM, Weight::Regular);
        let value = if n > 0 { TEXT } else { TEXT_SOFT };
        let track = bar.with_min_y(base - tallest);
        ui.painter().add(gradient(ui.ctx(), track, radius, TRACK, Toward::Bottom));
        if n > 0 {
            ui.painter().add(gradient(ui.ctx(), bar, radius, [high, low], Toward::Bottom));
        }
        ui.painter().text(pos2(x, top - 2.0), Align2::CENTER_BOTTOM, n, font.clone(), value);
        ui.painter().text(pos2(x, area.bottom()), Align2::CENTER_BOTTOM, day(from), font, TEXT_SOFT);
        response.on_hover_text(label);
    }
    ui.painter().hline(area.x_range(), base, Stroke::new(1.0, LINE_STRONG));
}

/// One bar per row, under its name and its value.
pub fn horizontal(ui: &mut Ui, bars: &[Bar]) {
    let most = bars.iter().map(|(_, n, _)| *n).max().unwrap_or(0).max(1) as f32;
    ui.spacing_mut().item_spacing.y = 0.0;
    for (name, n, colors) in bars {
        let (row, response) = ui.allocate_exact_size(vec2(ui.available_width(), BAR_ROW), Sense::hover());
        let label = format!("{name}: {n}");
        response.widget_info(|| WidgetInfo::labeled(Role::Image, true, &label));
        let font = ui_font(TEXT_MD, Weight::Regular);
        let value = ui.painter().layout_no_wrap(n.to_string(), font.clone(), TEXT);
        let mut job = eframe::egui::text::LayoutJob::simple_singleline(name.clone(), font, TEXT_SOFT);
        let room = row.width() - value.size().x - SPACE_3;
        job.wrap = eframe::egui::text::TextWrapping::truncate_at_width(room);
        let name = ui.painter().layout_job(job);
        let y = row.top() + SPACE_1;
        ui.painter().galley(pos2(row.left(), y), name, TEXT_SOFT);
        ui.painter().galley(pos2(row.right() - value.size().x, y), value, TEXT);
        let track = Rect::from_x_y_ranges(row.x_range(), row.bottom() - 12.0..=row.bottom() - 6.0);
        ui.painter().rect_filled(track, 3.0, LINE);
        if *n > 0 {
            let width = (track.width() * *n as f32 / most).max(track.height());
            let bar = track.with_max_x(track.left() + width);
            ui.painter().add(gradient(ui.ctx(), bar, 3.0, *colors, Toward::Right));
        }
        response.on_hover_text(label);
    }
}
