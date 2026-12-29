use std::collections::HashSet;

use eframe::egui::{Context, Id, Key, Modifiers, Rect, Sense, Stroke, Ui, UiBuilder, vec2};
use grimm_core::contexts::merge::domain::{MergeDocument, lines, word_changes};

use super::by_line;
use super::dialogs::wide;
use super::layout::{Lines, Look, folds};
use super::pane::{Band, Doc, Indent, Marks, Pane, Shape};
use super::settings::Settings;
use crate::tokens::*;
use crate::ui::{line, modal, modal_head, text};

/// Two versions side by side, read-only. It compares what was there when it opened.
pub struct Compare {
    names: [String; 2],
    lines: [Vec<String>; 2],
    /// Where each difference is in the two versions.
    changes: Vec<[Lines; 2]>,
    marks: [Marks; 2],
    panes: [Pane; 2],
    unfolded: HashSet<usize>,
    /// Blank room that keeps matching lines side by side, and the shape it was computed for.
    pads: [Vec<(usize, f32)>; 2],
    padded_for: Option<(f32, usize)>,
    leader: Option<usize>,
    current: Option<usize>,
}

impl Compare {
    pub fn new(path: &str, versions: [(String, String); 2], settings: &Settings) -> Self {
        let [(a_name, a), (b_name, b)] = versions;
        // With one version as the base and the other as a side, every chunk is a difference.
        let document = MergeDocument::new(&a, &b, &a, settings.whitespace);
        let changes: Vec<_> = document.chunks.into_iter().map(|c| [c.base, c.ours]).collect();
        let lines = [&a, &b].map(|text| lines(text).into_iter().map(String::from).collect::<Vec<_>>());
        let mut marks: [Marks; 2] = Default::default();
        for change in &changes {
            for (marks, lines) in marks.iter_mut().zip(change) {
                marks.bands.push(Band { lines: lines.clone(), look: Look::Modified, done: false });
            }
            if settings.words && change.iter().all(|lines| !lines.is_empty()) {
                let [one, other] = [0, 1].map(|i| lines[i][change[i].clone()].join("\n"));
                let words = word_changes(&one, &other, settings.whitespace);
                let found = [
                    by_line(&one, change[0].start, words.iter().map(|w| w.0.clone())),
                    by_line(&other, change[1].start, words.iter().map(|w| w.1.clone())),
                ];
                for (marks, words) in marks.iter_mut().zip(found) {
                    marks.words.extend(words.into_iter().map(|(line, range)| (line, range, Look::Modified)));
                }
            }
        }
        let indent = Indent::of(&lines[0]);
        Self {
            panes: [0, 1].map(|i| Pane::new(Id::unique(("compare pane", i)), path, indent)),
            names: [a_name, b_name],
            lines,
            changes,
            marks,
            unfolded: HashSet::new(),
            pads: Default::default(),
            padded_for: None,
            leader: None,
            current: None,
        }
    }

    /// Returns whether it was closed.
    pub fn show(&mut self, ctx: &Context, settings: &Settings) -> bool {
        let mut closed = false;
        let title = format!("{} e {}", self.names[0], self.names[1]);
        let dismissed = modal(ctx, "compare", wide(ctx), |ui, opened| {
            closed = modal_head(ui, &title, opened);
            let count = match self.changes.len() {
                0 => "As duas versões são iguais.".into(),
                1 => "1 diferença".into(),
                n => format!("{n} diferenças"),
            };
            ui.label(text(count, TEXT_MD, Weight::Regular, TEXT_SOFT));
            let size = vec2(ui.available_width(), ctx.content_rect().height() * 0.68);
            let (area, _) = ui.allocate_exact_size(size, Sense::hover());
            let (head, body) = area.split_top_bottom_at_y(area.top() + 28.0);
            ui.painter().rect_filled(body, 0, BG);
            let columns = |rect: Rect| <[Rect; 2]>::from(rect.split_left_right_at_fraction(0.5));
            for (rect, name) in columns(head).into_iter().zip(&self.names) {
                ui.scope_builder(UiBuilder::new().max_rect(rect.shrink2(vec2(SPACE_3, 0.0))), |ui| {
                    line(ui, text(name, TEXT_MD, Weight::Semibold, TEXT));
                });
            }
            self.panes(ui, columns(body), opened, settings);
            ui.painter().vline(body.center().x, body.y_range(), Stroke::new(1.0, LINE));
        });
        closed || dismissed
    }

    fn measure(&mut self, ui: &Ui, rects: [Rect; 2], settings: &Settings) {
        let gaps = if settings.collapse {
            let chunks: Vec<_> =
                self.changes.iter().map(|[a, b]| [a.clone(), b.clone(), b.clone()]).collect();
            let [a, b] = [0, 1].map(|i| self.lines[i].len());
            folds(&chunks, [a, b, b], settings.context, &self.unfolded)
        } else {
            Vec::new()
        };
        let hidden = [0, 1].map(|i| gaps.iter().map(|f| (f.hidden[i].clone(), f.gap)).collect::<Vec<_>>());
        let shape = (rects[0].width(), self.unfolded.len());
        if self.padded_for != Some(shape) {
            // First without room, to find out how much is missing.
            self.pads = Default::default();
            self.place(ui, rects, &hidden, settings);
            self.pads = align(&self.changes, |pane, line| self.panes[pane].top(line as f32));
            self.padded_for = Some(shape);
        }
        self.place(ui, rects, &hidden, settings);
    }

    fn place(&mut self, ui: &Ui, rects: [Rect; 2], hidden: &[Vec<(Lines, usize)>; 2], settings: &Settings) {
        for (i, pane) in self.panes.iter_mut().enumerate() {
            let shape = Shape { folds: &hidden[i], pads: &self.pads[i] };
            pane.measure(ui, rects[i], &self.lines[i], 0, shape, settings);
        }
    }

    fn panes(&mut self, ui: &mut Ui, rects: [Rect; 2], opened: bool, settings: &Settings) {
        self.measure(ui, rects, settings);
        let back = ui.input_mut(|i| i.consume_key(Modifiers::SHIFT, Key::F7));
        let forward = opened || ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::F7));
        if (back || forward) && !self.changes.is_empty() {
            let total = self.changes.len();
            let next = match self.current {
                Some(current) if forward => (current + 1) % total,
                Some(current) => (current + total - 1) % total,
                None => 0,
            };
            self.current = Some(next);
            self.panes[1].reveal(&self.changes[next][1]);
            self.leader = Some(1);
        }
        for (i, pane) in self.panes.iter_mut().enumerate() {
            let label = format!("{}, somente leitura", self.names[i]);
            pane.input(ui, &mut Doc::Fixed(&self.lines[i]), &label);
            if pane.follow(ui, &self.lines[i]) {
                self.leader = Some(i);
            }
        }
        // Both sides have the same height, so the same offset is the same place.
        if let Some(leader) = self.leader.take() {
            let top = self.panes[leader].scroll.y;
            self.panes[1 - leader].scroll_to(top);
        }
        for (i, pane) in self.panes.iter_mut().enumerate() {
            pane.place(ui);
            let (scrolled, opened) = pane.paint(ui, &Doc::Fixed(&self.lines[i]), &self.marks[i], settings);
            if scrolled {
                self.leader = Some(i);
            }
            self.unfolded.extend(opened);
        }
    }
}

/// Room to add before some lines so that every change starts and ends at the same height.
fn align(changes: &[[Lines; 2]], top: impl Fn(usize, usize) -> f32) -> [Vec<(usize, f32)>; 2] {
    let mut pads: [Vec<(usize, f32)>; 2] = Default::default();
    let mut added = [0.0, 0.0];
    for [a, b] in changes {
        for ends in [[a.start, b.start], [a.end, b.end]] {
            let [one, other] = [0, 1].map(|pane| top(pane, ends[pane]) + added[pane]);
            let short = usize::from(other < one);
            let room = (one - other).abs();
            if room > 0.0 {
                pads[short].push((ends[short], room));
                added[short] += room;
            }
        }
    }
    pads
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn changes_start_and_end_at_the_same_height() {
        let changes = [[1..2, 1..4], [5..7, 7..7]];
        let pads = align(&changes, |_, line| line as f32 * 20.0);
        assert_eq!(pads, [vec![(2, 40.0)], vec![(7, 40.0)]]);
    }
}
