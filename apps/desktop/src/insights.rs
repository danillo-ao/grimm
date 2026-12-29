//! What the history says about the project (SPEC-0012).

use eframe::egui::{Align2, CornerRadius, Rect, Role, ScrollArea, Sense, Stroke, Ui, WidgetInfo, pos2, vec2};
use grimm_core::contexts::repository::domain::{Insights, PERIODS};

use crate::inspector::number;
use crate::sections::page;
use crate::summary::{Bar, day, horizontal, panel};
use crate::tokens::*;
use crate::ui::{Toward, gradient, line, text};

/// Rows with a bar of their own; the others share one.
const ROWS: usize = 10;
pub const DAYS: [&str; 7] = ["Dom", "Seg", "Ter", "Qua", "Qui", "Sex", "Sáb"];

pub fn show(ui: &mut Ui, insights: &Insights) {
    let contributors = insights.contributors.iter().map(|c| {
        let name = format!("{}, +{} −{}", c.name, number(c.added), number(c.removed));
        (name, c.commits)
    });
    let extensions = insights.extensions.iter().map(|(name, n)| {
        let name = if name.is_empty() { "Sem extensão".into() } else { format!(".{name}") };
        (name, *n)
    });
    let touched = insights.touched.iter().cloned();
    let list = |ui: &mut Ui, title: &str, empty: &str, bars: &[Bar]| {
        panel(ui, title, 0.0, |ui| {
            if bars.is_empty() {
                ui.label(text(empty, TEXT_MD, Weight::Regular, TEXT_SOFT));
            } else {
                horizontal(ui, bars);
            }
        });
    };
    let people = ranked(contributors, CHART_COMMITS);
    let kinds = ranked(extensions, CHART_FILES);
    let quiet = "Nenhum commit no período.";
    page(ui, |ui| {
        ScrollArea::vertical().id_salt("insights").auto_shrink([false, false]).show(ui, |ui| {
            ui.spacing_mut().item_spacing = vec2(SPACE_4, SPACE_4);
            let totals = format!(
                "{} e {} no HEAD. As análises cobrem os últimos 360 dias, sem contar merges.",
                counted(insights.commits, "commit"),
                counted(insights.tracked, "arquivo"),
            );
            ui.label(text(totals, TEXT_MD, Weight::Regular, TEXT_SOFT));
            panel(ui, "Linhas por período de 30 dias", 0.0, |ui| periods(ui, insights));
            panel(ui, "Commits por dia da semana e hora", 0.0, |ui| hours(ui, insights));
            ui.columns(2, |columns| {
                list(&mut columns[0], "Contribuidores, por commits", quiet, &people);
                list(&mut columns[1], "Arquivos por extensão", "Nenhum arquivo no HEAD.", &kinds);
            });
            let bars = ranked(touched, CHART_FILES);
            list(ui, "Arquivos que mais mudam, por commits", "Nenhum arquivo mudou no período.", &bars);
            ui.add_space(SPACE_2);
        });
    });
}

fn counted(n: usize, what: &str) -> String {
    format!("{} {what}{}", number(n as u64), if n == 1 { "" } else { "s" })
}

fn ranked(rows: impl Iterator<Item = (String, usize)>, colors: Fade) -> Vec<Bar> {
    let mut bars: Vec<Bar> = rows.map(|(name, n)| (name, n, colors)).collect();
    if bars.len() > ROWS {
        let others = bars.split_off(ROWS);
        let sum = others.iter().map(|(_, n, _)| n).sum();
        bars.push((format!("Outros ({})", others.len()), sum, CHART_OTHERS));
    }
    bars
}

/// Added lines go up and removed ones go down, on the same scale.
fn periods(ui: &mut Ui, insights: &Insights) {
    let most = insights.periods.iter().map(|(a, r)| *a.max(r)).max().unwrap_or(0);
    if most == 0 {
        ui.label(text("Nenhuma linha mudou no período.", TEXT_MD, Weight::Regular, TEXT_SOFT));
        return;
    }
    let note = "Adicionadas para cima, removidas para baixo. A data é o primeiro dia de cada período.";
    line(ui, text(note, TEXT_SM, Weight::Regular, TEXT_SOFT));
    let (area, _) = ui.allocate_exact_size(vec2(ui.available_width(), 220.0), Sense::hover());
    // Below the zero there is as much room as the removed lines need.
    let less = insights.periods.iter().map(|(_, r)| *r).max().unwrap_or(0);
    let more = insights.periods.iter().map(|(a, _)| *a).max().unwrap_or(0);
    // The values above and below, and the dates.
    let scale = (area.height() - 2.0 * 20.0 - 24.0) / (more + less) as f32;
    let zero = area.top() + 20.0 + more as f32 * scale;
    let slot = area.width() / PERIODS as f32;
    let font = ui_font(TEXT_SM, Weight::Regular);
    for (index, (added, removed)) in insights.periods.iter().copied().enumerate() {
        let left = area.left() + index as f32 * slot;
        let place = Rect::from_min_max(pos2(left, area.top()), pos2(left + slot, area.bottom()));
        let (from, to) = insights.period(index);
        let label = format!(
            "{} a {}: {} linhas adicionadas, {} removidas",
            day(from),
            day(to),
            number(added),
            number(removed)
        );
        let response = ui.interact(place, ui.scope_id().with(index), Sense::hover());
        response.widget_info(|| WidgetInfo::labeled(Role::Image, true, &label));
        let x = place.center().x;
        let [low, high] = state_fade(ADDED);
        let [dim, bright] = state_fade(DELETED);
        let up = CornerRadius { nw: 4, ne: 4, sw: 0, se: 0 };
        let down = CornerRadius { nw: 0, ne: 0, sw: 4, se: 4 };
        for (n, side, radius, colors, anchor, sign) in [
            (added, -1.0, up, [high, low], Align2::CENTER_BOTTOM, "+"),
            (removed, 1.0, down, [dim, bright], Align2::CENTER_TOP, "−"),
        ] {
            if n == 0 {
                continue;
            }
            let end = zero + side * (n as f32 * scale).max(2.0);
            let bar = Rect::from_x_y_ranges(x - 12.0..=x + 12.0, zero.min(end)..=zero.max(end));
            ui.painter().add(gradient(ui.ctx(), bar, radius, colors, Toward::Bottom));
            let value = format!("{sign}{}", number(n));
            ui.painter().text(pos2(x, end + side * 2.0), anchor, value, font.clone(), TEXT);
        }
        ui.painter().text(pos2(x, area.bottom()), Align2::CENTER_BOTTOM, day(from), font.clone(), TEXT_SOFT);
        response.on_hover_text(label);
    }
    ui.painter().hline(area.x_range(), zero, Stroke::new(1.0, LINE_STRONG));
}

fn hours(ui: &mut Ui, insights: &Insights) {
    let most = insights.hours.iter().flatten().max().copied().unwrap_or(0);
    if most == 0 {
        ui.label(text("Nenhum commit no período.", TEXT_MD, Weight::Regular, TEXT_SOFT));
        return;
    }
    line(ui, text("No fuso de quem fez o commit.", TEXT_SM, Weight::Regular, TEXT_SOFT));
    const ROW: f32 = 28.0;
    let (area, _) = ui.allocate_exact_size(vec2(ui.available_width(), 8.0 * ROW), Sense::hover());
    let names = 40.0;
    let slot = (area.width() - names) / 24.0;
    let font = ui_font(TEXT_SM, Weight::Regular);
    for hour in 0..24 {
        let at = pos2(area.left() + names + (hour as f32 + 0.5) * slot, area.top() + ROW / 2.0);
        ui.painter().text(at, Align2::CENTER_CENTER, hour, font.clone(), TEXT_SOFT);
    }
    for (index, (name, commits)) in DAYS.iter().zip(&insights.hours).enumerate() {
        let top = area.top() + (index + 1) as f32 * ROW;
        let at = pos2(area.left(), top + ROW / 2.0);
        ui.painter().text(at, Align2::LEFT_CENTER, name, font.clone(), TEXT_SOFT);
        for (hour, n) in commits.iter().copied().enumerate() {
            let left = area.left() + names + hour as f32 * slot;
            let place = Rect::from_min_size(pos2(left, top), vec2(slot, ROW)).shrink(1.0);
            if n == 0 {
                // Quiet, so that the hours with work are what is seen.
                ui.painter().rect_filled(place, 3.0, BG_RAISED.gamma_multiply(0.5));
                continue;
            }
            let label = format!("{name}, {hour}h: {}", counted(n, "commit"));
            let response = ui.interact(place, ui.scope_id().with((index, hour)), Sense::hover());
            response.widget_info(|| WidgetInfo::labeled(Role::Image, true, &label));
            let share = if most == 1 { 1.0 } else { (n - 1) as f32 / (most - 1) as f32 };
            let [fill, ink] = CHART_HOURS[(share * 3.0).round() as usize];
            ui.painter().rect_filled(place, 3.0, fill);
            if response.hovered() {
                ui.painter().text(place.center(), Align2::CENTER_CENTER, n, font.clone(), ink);
            }
            response.on_hover_text(label);
        }
    }
}
