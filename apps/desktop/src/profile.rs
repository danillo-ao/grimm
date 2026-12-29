//! What GitHub sums up about the connected account (SPEC-0016).

use eframe::egui::{
    Align, Align2, Color32, Layout, OpenUrl, Rect, Role, ScrollArea, Sense, Ui, WidgetInfo, pos2, vec2,
};
use grimm_core::contexts::github::domain::{Contributions, Day, Profile, Repository};

use crate::insights::DAYS;
use crate::inspector::number;
use crate::sections::page;
use crate::summary::{Bar, horizontal, panel};
use crate::tokens::*;
use crate::ui::{Button, icon, line, link, text};

const MONTHS: [&str; 12] =
    ["jan", "fev", "mar", "abr", "mai", "jun", "jul", "ago", "set", "out", "nov", "dez"];

fn open(ui: &Ui, path: &str) {
    ui.ctx().open_url(OpenUrl::new_tab(format!("https://github.com/{path}")));
}

/// Returns whether to read it again.
pub fn head(ui: &mut Ui, login: &str, profile: Option<&Profile>, reading: bool) -> bool {
    let mut again = false;
    let size = vec2(ui.available_width(), 52.0);
    ui.allocate_ui_with_layout(size, Layout::right_to_left(Align::Center), |ui| {
        ui.add_enabled_ui(!reading, |ui| {
            again = ui.add(Button::icon(icon!("refresh"), "Recarregar")).clicked();
        });
        if ui.add(Button::text("Ver no GitHub")).clicked() {
            open(ui, login);
        }
        let name = profile.map(|p| p.name.as_str()).filter(|name| !name.is_empty()).unwrap_or(login);
        let since = profile.map(|p| format!("{login}, no GitHub desde {}", p.since));
        let mut detail = since.unwrap_or_default();
        if reading {
            detail = format!("Consultando o GitHub. {detail}");
        }
        ui.with_layout(Layout::top_down(Align::Min), |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            line(ui, text(name, TEXT_XL, Weight::Semibold, TEXT));
            line(ui, text(detail, TEXT_MD, Weight::Regular, TEXT_SOFT));
        });
    });
    again
}

pub fn show(ui: &mut Ui, profile: &Profile) {
    let found = &profile.contributions;
    let quiet = "Nenhuma contribuição no último ano.";
    let list = |ui: &mut Ui, title: &str, empty: &str, bars: &[Bar]| {
        panel(ui, title, 0.0, |ui| {
            if bars.iter().all(|(_, n, _)| *n == 0) {
                ui.label(text(empty, TEXT_MD, Weight::Regular, TEXT_SOFT));
            } else {
                horizontal(ui, bars);
            }
        });
    };
    page(ui, |ui| {
        ScrollArea::vertical().id_salt("profile").auto_shrink([false, false]).show(ui, |ui| {
            ui.spacing_mut().item_spacing = vec2(SPACE_4, SPACE_4);
            person(ui, profile);
            panel(ui, "Contribuições no último ano", 0.0, |ui| {
                let total = if found.total == 0 { quiet.into() } else { contributed(found.total) + "." };
                line(ui, text(total, TEXT_MD, Weight::Regular, TEXT_SOFT));
                calendar(ui, &found.weeks);
                legend(ui);
            });
            ui.columns(2, |columns| {
                list(&mut columns[0], "Contribuições por tipo", quiet, &kinds(found));
                let repositories: Vec<Bar> = (found.by_repository.iter())
                    .map(|(name, n)| (name.clone(), *n as usize, CHART_COMMITS))
                    .collect();
                list(
                    &mut columns[1],
                    "Commits por repositório",
                    "Nenhum commit no último ano.",
                    &repositories,
                );
            });
            panel(ui, "Repositórios em destaque", 0.0, |ui| showcase(ui, &profile.showcase));
            ui.add_space(SPACE_2);
        });
    });
}

fn contributed(n: u64) -> String {
    counted(n, "contribuição", "contribuições")
}

fn counted(n: u64, one: &str, many: &str) -> String {
    format!("{} {}", number(n), if n == 1 { one } else { many })
}

fn person(ui: &mut Ui, profile: &Profile) {
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = SPACE_1;
        if !profile.bio.is_empty() {
            ui.label(text(&profile.bio, TEXT_MD, Weight::Regular, TEXT));
        }
        let organizations = match profile.organizations.as_slice() {
            [] => String::new(),
            [one] => format!("Organização: {one}"),
            many => format!("Organizações: {}", many.join(", ")),
        };
        let facts = [&profile.company, &profile.location, &profile.website, &organizations];
        let facts: Vec<_> = facts.into_iter().filter(|f| !f.is_empty()).map(String::as_str).collect();
        let numbers = format!(
            "{}, seguindo {}, {}, {}",
            counted(profile.followers, "seguidor", "seguidores"),
            number(profile.following),
            counted(profile.repositories, "repositório", "repositórios"),
            counted(profile.stars, "favorito", "favoritos"),
        );
        for value in [numbers, facts.join("; ")] {
            if !value.is_empty() {
                ui.label(text(value, TEXT_MD, Weight::Regular, TEXT_SOFT));
            }
        }
    });
}

fn kinds(found: &Contributions) -> Vec<Bar> {
    let kinds = [
        ("Commits", found.commits, CHART_COMMITS),
        ("Pull requests", found.pull_requests, CHART_COMMITS),
        ("Revisões", found.reviews, CHART_COMMITS),
        ("Issues", found.issues, CHART_COMMITS),
        ("Repositórios criados", found.repositories, CHART_COMMITS),
        ("Privadas, sem detalhes", found.private, CHART_OTHERS),
    ];
    kinds.into_iter().map(|(name, n, colors)| (name.into(), n as usize, colors)).collect()
}

/// The same tones as the hours of the insights.
fn tone(level: u8) -> Color32 {
    match level {
        0 => BG_RAISED.gamma_multiply(0.5),
        level => CHART_HOURS[usize::from(level.min(4)) - 1][0],
    }
}

/// `29/12/2026`, out of what GitHub writes as `2026-12-29`.
fn date(day: &Day) -> String {
    day.date.rsplit('-').collect::<Vec<_>>().join("/")
}

/// From 0, January.
fn month(week: &[Day]) -> Option<usize> {
    week.first()?.date.get(5..7)?.parse::<usize>().ok()?.checked_sub(1).filter(|m| *m < 12)
}

/// The weeks where a month starts, without the ones that have no room for a name.
fn months(weeks: &[Vec<Day>]) -> Vec<(usize, &'static str)> {
    let mut starts: Vec<(usize, usize)> = Vec::new();
    for (index, week) in weeks.iter().enumerate() {
        if let Some(month) = month(week)
            && starts.last().is_none_or(|(_, last)| *last != month)
        {
            starts.push((index, month));
        }
    }
    let ends = starts.iter().skip(1).map(|(index, _)| *index).chain([weeks.len()]);
    let roomy = starts.iter().zip(ends).filter(|((index, _), end)| end - index >= 3);
    roomy.map(|((index, month), _)| (*index, MONTHS[*month])).collect()
}

/// One column per week and one row per day of the week, as on GitHub.
fn calendar(ui: &mut Ui, weeks: &[Vec<Day>]) {
    const NAMES: f32 = 40.0;
    const HEAD: f32 = 20.0;
    let width = ui.available_width();
    let slot = ((width - NAMES) / weeks.len().max(1) as f32).min(22.0);
    let (area, _) = ui.allocate_exact_size(vec2(width, HEAD + 7.0 * slot), Sense::hover());
    let corner = area.min + vec2(NAMES, HEAD);
    let font = ui_font(TEXT_SM, Weight::Regular);
    for (index, name) in months(weeks) {
        let at = pos2(corner.x + index as f32 * slot, area.top());
        ui.painter().text(at, Align2::LEFT_TOP, name, font.clone(), TEXT_SOFT);
    }
    // Every other one: in a narrow window a row is shorter than its name.
    for row in [1, 3, 5] {
        let at = pos2(area.left(), corner.y + (row as f32 + 0.5) * slot);
        ui.painter().text(at, Align2::LEFT_CENTER, DAYS[row], font.clone(), TEXT_SOFT);
    }
    for (column, week) in weeks.iter().enumerate() {
        for day in week {
            let at = corner + vec2(column as f32 * slot, f32::from(day.weekday) * slot);
            let place = Rect::from_min_size(at, vec2(slot, slot));
            let label = match day.count {
                0 => format!("{}: nenhuma contribuição", date(day)),
                n => format!("{}: {}", date(day), contributed(n)),
            };
            let response = ui.interact(place, ui.scope_id().with(&day.date), Sense::hover());
            response.widget_info(|| WidgetInfo::labeled(Role::Image, true, &label));
            ui.painter().rect_filled(place.shrink(1.0), 3.0, tone(day.level));
            response.on_hover_text(label);
        }
    }
}

fn legend(ui: &mut Ui) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = SPACE_1;
        ui.label(text("Menos", TEXT_SM, Weight::Regular, TEXT_SOFT));
        for level in 0..=4 {
            let (rect, _) = ui.allocate_exact_size(vec2(14.0, 14.0), Sense::hover());
            ui.painter().rect_filled(rect, 3.0, tone(level));
        }
        ui.label(text("Mais", TEXT_SM, Weight::Regular, TEXT_SOFT));
    });
}

fn showcase(ui: &mut Ui, repositories: &[Repository]) {
    if repositories.is_empty() {
        ui.label(text("Nenhum repositório em destaque.", TEXT_MD, Weight::Regular, TEXT_SOFT));
        return;
    }
    for pair in repositories.chunks(2) {
        ui.columns(2, |columns| {
            for (ui, repository) in columns.iter_mut().zip(pair) {
                ui.spacing_mut().item_spacing.y = 2.0;
                let name = &repository.name;
                if link(ui, name, &format!("Abrir {name} no GitHub")).clicked() {
                    open(ui, name);
                }
                let facts = [
                    repository.language.clone(),
                    if repository.private { "privado".into() } else { String::new() },
                    some(repository.stars, "estrela", "estrelas"),
                    some(repository.forks, "fork", "forks"),
                ];
                let facts: Vec<_> = facts.into_iter().filter(|f| !f.is_empty()).collect();
                for (value, color) in [(&repository.description, TEXT), (&facts.join(", "), TEXT_SOFT)] {
                    if !value.is_empty() {
                        line(ui, text(value, TEXT_MD, Weight::Regular, color));
                    }
                }
                ui.add_space(SPACE_2);
            }
        });
    }
}

fn some(n: u64, one: &str, many: &str) -> String {
    if n == 0 { String::new() } else { counted(n, one, many) }
}
