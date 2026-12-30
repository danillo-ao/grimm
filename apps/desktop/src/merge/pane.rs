//! A scrolled column of code: selection everywhere, editing where there is a resolution to edit.

use std::borrow::Cow;
use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::ops::Range;
use std::sync::Arc;

use eframe::egui::emath::GuiRounding;
use eframe::egui::output::IMEOutput;
use eframe::egui::scroll_area::{DragScroll, ScrollSource};
use eframe::egui::text::{CCursor, LayoutJob, TextFormat};
use eframe::egui::text_selection::visuals::paint_text_cursor;
use eframe::egui::{
    Align2, Color32, CursorIcon, Event, EventFilter, Galley, IMEPurpose, Id, ImeEvent, Key, Modifiers,
    Painter, Pos2, Rect, Response, Role, ScrollArea, Sense, Stroke, StrokeKind, Ui, UiBuilder, Vec2,
    WidgetInfo, pos2, vec2,
};
use grimm_core::contexts::merge::domain::resolution::{Position, Resolution};
use unicode_segmentation::UnicodeSegmentation;

use super::layout::{Lines, Look};
use super::settings::Settings;
use super::syntax::Syntax;
use crate::tokens::*;

const FOLD_LINE: f32 = 24.0;
const PADDING: f32 = SPACE_1;

pub enum Doc<'a> {
    Fixed(&'a [String]),
    Edited(&'a mut Resolution),
}

impl Doc<'_> {
    pub fn lines(&self) -> &[String] {
        match self {
            Self::Fixed(lines) => lines,
            Self::Edited(resolution) => resolution.lines(),
        }
    }

    fn is_edited(&self) -> bool {
        matches!(self, Self::Edited(_))
    }
}

/// The lines of a change. Empty ranges are drawn as a line between two others.
pub struct Band {
    pub lines: Lines,
    pub look: Look,
    /// Leaves only a neutral outline.
    pub done: bool,
}

#[derive(Default)]
pub struct Marks {
    pub bands: Vec<Band>,
    /// Bytes that differ inside a line, in line order.
    pub words: Vec<(usize, Range<usize>, Look)>,
}

/// What decides where each line goes, besides the text.
#[derive(Clone, Copy, Default)]
pub struct Shape<'a> {
    /// Hidden lines, and the gap each one is in.
    pub folds: &'a [(Lines, usize)],
    /// Blank room before a line.
    pub pads: &'a [(usize, f32)],
}

/// Columns per level of indentation, and whether it is made of tabs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Indent {
    pub width: usize,
    pub tabs: bool,
}

impl Indent {
    /// The narrowest indentation in the text, or a whole tab.
    pub fn of(lines: &[String]) -> Self {
        let spaces = lines.iter().filter_map(|line| {
            let width = line.len() - line.trim_start_matches(' ').len();
            (width >= 2 && !line[width..].trim_start().is_empty()).then_some(width)
        });
        let width = spaces.min().unwrap_or(4).min(4);
        Self { width, tabs: lines.iter().any(|line| line.starts_with('\t')) }
    }

    fn unit(self) -> String {
        if self.tabs { "\t".into() } else { " ".repeat(self.width) }
    }
}

pub struct Pane {
    pub id: Id,
    pub rect: Rect,
    pub scroll: Vec2,
    pub caret: Position,
    /// The other end of the selection.
    pub anchor: Position,
    /// The caret moved, so it has to be on screen.
    follow: bool,
    /// Where up and down try to stay.
    goal: Option<f32>,
    /// What an input method is composing. It is shown at the caret and is not in the text yet.
    preedit: String,
    active_at: f64,
    syntax: Syntax,
    indent: Indent,
    /// Where the content starts on screen, in whole pixels.
    origin: Pos2,

    key: u64,
    version: u64,
    tops: Vec<f32>,
    heights: Vec<f32>,
    folds: Vec<(Lines, usize)>,
    /// The width of a character, of the line numbers, and of the longest line.
    advance: f32,
    gutter: f32,
    longest: f32,
    /// `None` when long lines are not wrapped.
    wrap: Option<f32>,
    /// Rows of the lines that had to be measured, by hash.
    rows: HashMap<u64, usize>,
}

fn hash(value: impl Hash) -> u64 {
    let mut hasher = DefaultHasher::new();
    value.hash(&mut hasher);
    hasher.finish()
}

/// Characters that would be invisible, or reorder the ones around them, are shown as a dot.
fn visible(text: &str) -> Cow<'_, str> {
    let hidden = |c: char| {
        (c.is_control() && c != '\t')
            || matches!(c, '\u{ad}' | '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2066}'..='\u{2069}' | '\u{feff}')
    };
    if text.is_ascii() && !text.bytes().any(|b| b.is_ascii_control() && b != b'\t') || !text.contains(hidden)
    {
        return text.into();
    }
    text.chars().map(|c| if hidden(c) { '•' } else { c }).collect()
}

fn chars(text: &str, byte: usize) -> usize {
    text[..byte].chars().count()
}

fn byte(text: &str, char: usize) -> usize {
    text.char_indices().nth(char).map_or(text.len(), |(at, _)| at)
}

fn is_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_' || !c.is_ascii()
}

/// Where the run of characters like the first one ends, after any spaces.
fn word_end(text: &str) -> usize {
    let start = text.len() - text.trim_start().len();
    let first = text[start..].chars().next().is_some_and(is_word);
    let end = text[start..].find(|c: char| c.is_whitespace() || is_word(c) != first);
    end.map_or(text.len(), |end| start + end)
}

fn word_start(text: &str) -> usize {
    let text = text.trim_end();
    let last = text.chars().next_back().is_some_and(is_word);
    let before = text.char_indices().rev().find(|(_, c)| c.is_whitespace() || is_word(*c) != last);
    before.map_or(0, |(at, c)| at + c.len_utf8())
}

fn indentation(line: &str) -> usize {
    line.len() - line.trim_start_matches([' ', '\t']).len()
}

/// The text between two positions.
fn slice(lines: &[String], range: Range<Position>) -> String {
    let Range { start, end } = range;
    if start.line == end.line {
        return lines[start.line][start.column..end.column].into();
    }
    let middle = lines[start.line + 1..end.line].iter().map(String::as_str);
    let parts = std::iter::once(&lines[start.line][start.column..]).chain(middle);
    parts.chain([&lines[end.line][..end.column]]).collect::<Vec<_>>().join("\n")
}

/// Where the characters of `range` are inside the galley, one rectangle per row.
fn places(galley: &Galley, range: Range<usize>) -> Vec<Rect> {
    let mut first = 0;
    let mut found = Vec::new();
    for row in &galley.rows {
        let count = row.char_count_excluding_newline().0;
        let (from, to) = (range.start.max(first), range.end.min(first + count));
        if from < to {
            let x = |at: usize| row.pos.x + row.x_offset((at - first).into());
            let top = row.pos.y;
            found.push(Rect::from_min_max(pos2(x(from), top), pos2(x(to), top + CODE_LINE)));
        }
        first += count;
    }
    found
}

/// The box of a word that differs. It is shorter than the line, to stay off the edges of the band.
fn word_box(place: Rect) -> Rect {
    place.expand2(vec2(1.0, -2.0))
}

impl Pane {
    pub fn new(id: Id, path: &str, indent: Indent) -> Self {
        Self {
            id,
            rect: Rect::ZERO,
            scroll: Vec2::ZERO,
            caret: Position::default(),
            anchor: Position::default(),
            follow: false,
            goal: None,
            preedit: String::new(),
            active_at: 0.0,
            syntax: Syntax::of(path),
            indent,
            origin: Pos2::ZERO,
            key: 0,
            version: 0,
            tops: vec![0.0, 0.0],
            heights: vec![0.0],
            folds: Vec::new(),
            advance: 8.0,
            gutter: 0.0,
            longest: 0.0,
            wrap: None,
            rows: HashMap::new(),
        }
    }

    // Places. Everything below is in content coordinates unless it says otherwise.

    /// Finds out where each line goes. `version` grows when the text changes.
    pub fn measure(
        &mut self,
        ui: &Ui,
        rect: Rect,
        lines: &[String],
        version: u64,
        shape: Shape,
        settings: &Settings,
    ) {
        self.rect = rect;
        self.advance = ui.fonts_mut(|f| f.glyph_width(&code_font(), '0'));
        let digits = lines.len().to_string().len().max(2) as f32;
        self.gutter = if settings.numbers { digits * self.advance + 2.0 * SPACE_2 } else { 0.0 };
        let wrap = settings.wrap.then(|| (rect.width() - self.gutter - 2.0 * SPACE_3).max(self.advance));
        if wrap != self.wrap {
            self.wrap = wrap;
            self.rows.clear();
        }
        let pads: Vec<_> = shape.pads.iter().map(|(line, room)| (line, room.to_bits())).collect();
        let key = hash((version, lines.len(), shape.folds, pads, wrap.map(f32::to_bits)));
        if key == self.key {
            return;
        }
        let edited = version != self.version;
        // Folding or wrapping keeps the line that was at the top.
        let at_top = (self.key != 0 && !edited).then(|| self.line_at(self.scroll.y));
        (self.key, self.version) = (key, version);
        if edited {
            self.syntax.changed(lines);
        }
        self.folds = shape.folds.to_vec();
        self.caret = self.outside_folds(lines, self.clamp(lines, self.caret), true);
        self.anchor = self.clamp(lines, self.anchor);

        self.heights = lines.iter().map(|line| self.rows_of(ui, line) as f32 * CODE_LINE).collect();
        for (hidden, _) in &self.folds {
            self.heights[hidden.clone()].fill(0.0);
            self.heights[hidden.start] = FOLD_LINE;
        }
        let mut pads = shape.pads.iter().peekable();
        let mut top = PADDING;
        self.tops.clear();
        for line in 0..=lines.len() {
            while let Some((_, room)) = pads.next_if(|(before, _)| *before <= line) {
                top += room;
            }
            self.tops.push(top);
            top += self.heights.get(line).unwrap_or(&0.0);
        }
        let longest = lines.iter().map(|line| line.chars().count()).max().unwrap_or(0);
        self.longest = longest as f32 * self.advance;
        if let Some(line) = at_top
            && self.scroll.y > 0.0
        {
            self.scroll.y = self.top(line);
        }
        self.scroll_to(self.scroll.y);
    }

    fn rows_of(&mut self, ui: &Ui, line: &str) -> usize {
        let Some(wrap) = self.wrap else { return 1 };
        let plain = line.is_ascii() && !line.contains('\t');
        if plain && line.len() as f32 * self.advance <= wrap {
            return 1;
        }
        *self.rows.entry(hash(line)).or_insert_with(|| {
            let format = TextFormat { line_height: Some(CODE_LINE), ..TextFormat::simple(code_font(), TEXT) };
            let mut job = LayoutJob::single_section(visible(line).into_owned(), format);
            job.wrap.max_width = wrap;
            ui.painter().layout_job(job).rows.len()
        })
    }

    /// Fractions of a line are welcome.
    pub fn top(&self, line: f32) -> f32 {
        let last = self.tops.len() - 1;
        let index = (line as usize).min(last);
        let next = self.tops[(index + 1).min(last)];
        self.tops[index] + (next - self.tops[index]) * (line - index as f32).clamp(0.0, 1.0)
    }

    /// The opposite of `top`.
    pub fn line_at(&self, top: f32) -> f32 {
        let next = self.tops.partition_point(|t| *t <= top).clamp(1, self.tops.len() - 1);
        let (from, to) = (self.tops[next - 1], self.tops[next]);
        (next - 1) as f32 + if to > from { ((top - from) / (to - from)).clamp(0.0, 1.0) } else { 0.0 }
    }

    /// Where a line starts on screen, in the frame being drawn.
    pub fn y(&self, line: usize) -> f32 {
        self.origin.y + self.tops[line.min(self.tops.len() - 1)]
    }

    fn size(&self) -> Vec2 {
        let width = if self.wrap.is_some() { 0.0 } else { self.gutter + self.longest + 3.0 * SPACE_3 };
        vec2(width, self.tops[self.tops.len() - 1] + PADDING)
    }

    pub fn scroll_to(&mut self, top: f32) {
        let most = (self.size() - self.rect.size()).max(Vec2::ZERO);
        self.scroll = vec2(self.scroll.x.clamp(0.0, most.x), top.clamp(0.0, most.y));
    }

    /// Brings lines to the upper third, unless they are already on screen.
    pub fn reveal(&mut self, lines: &Lines) {
        let (top, bottom) = (self.top(lines.start as f32), self.top(lines.end as f32));
        let height = self.rect.height();
        if top < self.scroll.y || bottom > self.scroll.y + height {
            self.scroll_to(top - height / 3.0);
        }
    }

    /// Keeps the caret on screen after it moved. Returns whether that scrolled the pane.
    pub fn follow(&mut self, ui: &Ui, lines: &[String]) -> bool {
        if !std::mem::take(&mut self.follow) {
            return false;
        }
        let before = self.scroll;
        let caret = self.caret_rect(ui, lines);
        let size = self.rect.size();
        let top = self.scroll.y.min(caret.top() - CODE_LINE).max(caret.bottom() + CODE_LINE - size.y);
        let left = self.scroll.x.min(caret.left() - self.gutter - SPACE_6);
        self.scroll.x = left.max(caret.right() + SPACE_6 - size.x);
        self.scroll_to(top);
        self.scroll != before
    }

    /// Settles where things are drawn in this frame.
    pub fn place(&mut self, ui: &Ui) {
        self.origin = (self.rect.min - self.scroll).round_to_pixels(ui.pixels_per_point());
    }

    fn fold_at(&self, line: usize) -> Option<&(Lines, usize)> {
        self.folds.iter().find(|(hidden, _)| hidden.contains(&line))
    }

    fn clamp(&self, lines: &[String], at: Position) -> Position {
        let line = at.line.min(lines.len() - 1);
        let mut column = at.column.min(lines[line].len());
        while !lines[line].is_char_boundary(column) {
            column -= 1;
        }
        Position { line, column }
    }

    /// The caret steps over hidden lines instead of entering them.
    fn outside_folds(&self, lines: &[String], at: Position, forward: bool) -> Position {
        let Some((hidden, _)) = self.fold_at(at.line) else { return at };
        let after = Position { line: hidden.end, column: 0 };
        let before = hidden.start.checked_sub(1).map(|line| Position { line, column: lines[line].len() });
        match before {
            Some(before) if !forward || hidden.end >= lines.len() => before,
            _ if hidden.end < lines.len() => after,
            _ => at,
        }
    }

    pub fn selection(&self) -> Range<Position> {
        self.anchor.min(self.caret)..self.anchor.max(self.caret)
    }

    fn has_selection(&self) -> bool {
        self.anchor != self.caret
    }

    fn text_left(&self) -> f32 {
        self.gutter + SPACE_3
    }

    fn galley(&self, ui: &Ui, lines: &[String], index: usize) -> Arc<Galley> {
        let line = &lines[index];
        let mut job = LayoutJob::default();
        job.wrap.max_width = self.wrap.unwrap_or(f32::INFINITY);
        let composing = (index == self.caret.line && !self.preedit.is_empty()).then_some(self.caret.column);
        let mut add = |text: &str, color: Color32, underline: Stroke| {
            let format = TextFormat {
                line_height: Some(CODE_LINE),
                underline,
                ..TextFormat::simple(code_font(), color)
            };
            job.append(&visible(text), 0.0, format);
        };
        let mut piece = |range: Range<usize>, color: Color32| match composing {
            Some(at) if range.contains(&at) || (at == range.end && at == line.len()) => {
                add(&line[range.start..at], color, Stroke::NONE);
                add(&self.preedit, TEXT, Stroke::new(1.0, TEXT));
                add(&line[at..range.end], color, Stroke::NONE);
            }
            _ => add(&line[range], color, Stroke::NONE),
        };
        let mut at = 0;
        for (range, color) in self.syntax.spans(index) {
            if at < range.start {
                piece(at..range.start, TEXT);
            }
            piece(range.clone(), *color);
            at = range.end;
        }
        if at < line.len() || line.is_empty() {
            piece(at..line.len(), TEXT);
        }
        ui.painter().layout_job(job)
    }

    fn caret_rect(&self, ui: &Ui, lines: &[String]) -> Rect {
        let Position { line, column } = self.caret;
        let index = chars(&lines[line], column) + self.preedit.chars().count();
        let caret = self.galley(ui, lines, line).pos_from_cursor(CCursor::new(index));
        caret.translate(vec2(self.text_left(), self.tops[line]))
    }

    /// The position under a point of the screen.
    pub fn position_at(&self, ui: &Ui, lines: &[String], pos: Pos2) -> Position {
        let at = pos - (self.rect.min - self.scroll);
        let line = (self.line_at(at.y) as usize).min(lines.len() - 1);
        if let Some((hidden, _)) = self.fold_at(line) {
            return Position { line: hidden.start, column: 0 };
        }
        let inside = at - vec2(self.text_left(), self.tops[line]);
        // Past the end of the line, blank room included, is still the last row.
        let inside = vec2(inside.x, inside.y.clamp(0.0, self.heights[line] - 1.0));
        let cursor = self.galley(ui, lines, line).cursor_from_pos(inside);
        Position { line, column: byte(&lines[line], cursor.index.0) }
    }

    // Input.

    pub fn input(&mut self, ui: &mut Ui, doc: &mut Doc, label: &str) -> Response {
        let response = ui.interact(self.rect, self.id, Sense::click_and_drag());
        response.widget_info(|| WidgetInfo::labeled(Role::MultilineTextInput, true, label));
        self.pointer(ui, doc, &response);
        if response.has_focus() {
            self.keyboard(ui, doc);
        } else {
            self.preedit.clear();
        }
        response
    }

    fn pointer(&mut self, ui: &Ui, doc: &Doc, response: &Response) {
        if response.hovered() {
            ui.set_cursor_icon(CursorIcon::Text);
        }
        let Some(pos) = response.interact_pointer_pos() else { return };
        let lines = doc.lines();
        let (pressed, shift) = ui.input(|i| (i.pointer.primary_pressed(), i.modifiers.shift));
        if pressed && response.is_pointer_button_down_on() {
            if !self.preedit.is_empty() {
                self.preedit.clear();
                ui.memory_mut(|m| m.interrupt_ime());
            }
            response.request_focus();
            self.caret = self.position_at(ui, lines, pos);
            if !shift {
                self.anchor = self.caret;
            }
            self.moved(ui);
            self.follow = false;
        } else if response.triple_clicked() {
            self.anchor = Position { line: self.caret.line, column: 0 };
            self.caret =
                self.step(lines, Position { column: lines[self.caret.line].len(), ..self.anchor }, true);
        } else if response.double_clicked() {
            let line = &lines[self.caret.line];
            let column = self.caret.column;
            let (before, after) = line.split_at(column);
            let like = |text: &str| text.chars().next().map(is_word);
            // Between two words, the one that starts here wins.
            let end = column + if after.starts_with(char::is_whitespace) { 0 } else { word_end(after) };
            let joined =
                before.chars().next_back().map(is_word) == like(after) || after.is_empty() || end == column;
            let spaced = before.ends_with(char::is_whitespace);
            let start = if joined && !spaced { word_start(before) } else { column };
            self.anchor = Position { column: start, ..self.caret };
            self.caret.column = end;
        } else if response.dragged_by(eframe::egui::PointerButton::Primary) {
            let caret = self.position_at(ui, lines, pos);
            if caret != self.caret {
                self.caret = caret;
                self.moved(ui);
            } else if !self.rect.contains(pos) {
                self.follow = true;
                ui.request_repaint();
            }
        }
    }

    fn moved(&mut self, ui: &Ui) {
        self.follow = true;
        self.goal = None;
        self.active_at = ui.input(|i| i.time);
    }

    /// Moves the caret there and drops the selection.
    pub fn go_to(&mut self, ui: &Ui, at: Position) {
        (self.caret, self.anchor) = (at, at);
        self.moved(ui);
    }

    fn keyboard(&mut self, ui: &Ui, doc: &mut Doc) {
        let filter = EventFilter {
            tab: doc.is_edited(),
            horizontal_arrows: true,
            vertical_arrows: true,
            escape: false,
        };
        ui.memory_mut(|m| m.set_focus_lock_filter(self.id, filter));
        for event in ui.input(|i| i.filtered_events(&filter)) {
            match event {
                Event::Copy => self.copy(ui, doc),
                Event::Cut => {
                    self.copy(ui, doc);
                    if self.has_selection() {
                        self.replace(ui, doc, "");
                    }
                }
                Event::Paste(text) => self.replace(ui, doc, &text),
                Event::Text(text) if self.preedit.is_empty() && !matches!(&*text, "\n" | "\r") => {
                    self.replace(ui, doc, &text);
                }
                Event::Ime(event) if doc.is_edited() => self.compose(ui, doc, event),
                Event::Key { key, pressed: true, modifiers, .. } if self.preedit.is_empty() => {
                    self.key(ui, doc, key, modifiers);
                }
                _ => {}
            }
        }
    }

    fn copy(&self, ui: &Ui, doc: &Doc) {
        if self.has_selection() {
            ui.copy_text(slice(doc.lines(), self.selection()));
        }
    }

    fn compose(&mut self, ui: &Ui, doc: &mut Doc, event: ImeEvent) {
        match event {
            ImeEvent::Preedit { text, .. } => {
                if !text.is_empty() && self.has_selection() {
                    self.replace(ui, doc, "");
                }
                if !(text.is_empty() && self.preedit.is_empty()) {
                    self.preedit = text;
                    self.moved(ui);
                }
            }
            ImeEvent::Commit(text) => {
                self.preedit.clear();
                if !matches!(&*text, "" | "\n" | "\r") {
                    self.replace(ui, doc, &text);
                }
            }
            _ => {}
        }
    }

    /// Puts `text` in the place of the selection.
    fn replace(&mut self, ui: &Ui, doc: &mut Doc, text: &str) {
        self.edit(ui, doc, self.selection(), text);
    }

    fn edit(&mut self, ui: &Ui, doc: &mut Doc, range: Range<Position>, text: &str) {
        if let Doc::Edited(resolution) = doc {
            let end = resolution.edit(range, text);
            self.go_to(ui, end);
        }
    }

    fn key(&mut self, ui: &Ui, doc: &mut Doc, key: Key, m: Modifiers) {
        let mac = ui.ctx().os().is_mac();
        let by_word = if mac { m.alt } else { m.ctrl };
        let far = mac && m.mac_cmd;
        let lines = doc.lines();
        let line = &lines[self.caret.line];
        let caret = self.caret;
        let selection = self.selection();
        let last = Position { line: lines.len() - 1, column: lines[lines.len() - 1].len() };
        let line_start = {
            let text = indentation(line);
            Position { column: if caret.column == text { 0 } else { text }, ..caret }
        };
        let line_end = Position { column: line.len(), ..caret };
        let horizontal = |forward: bool| match (far, by_word) {
            (true, _) if forward => line_end,
            (true, _) => line_start,
            (_, true) => self.word(lines, forward),
            _ => self.step(lines, caret, forward),
        };
        let vertical = |rows: isize| self.vertical(ui, lines, rows);
        let page = (self.rect.height() / CODE_LINE) as isize - 1;
        let mut goal = None;
        let to = match key {
            Key::A if m.command && !m.shift => {
                (self.anchor, self.caret) = (Position::default(), last);
                self.active_at = ui.input(|i| i.time);
                return;
            }
            // Without Shift, a selection collapses to the side of the arrow.
            Key::ArrowLeft if self.has_selection() && !m.shift && !by_word && !far => selection.start,
            Key::ArrowRight if self.has_selection() && !m.shift && !by_word && !far => selection.end,
            Key::ArrowLeft => horizontal(false),
            Key::ArrowRight => horizontal(true),
            Key::ArrowUp if far => Position::default(),
            Key::ArrowDown if far => last,
            Key::Home if m.command => Position::default(),
            Key::End if m.command => last,
            Key::Home => line_start,
            Key::End => line_end,
            Key::ArrowUp | Key::ArrowDown | Key::PageUp | Key::PageDown => {
                let rows = match key {
                    Key::ArrowUp => -1,
                    Key::ArrowDown => 1,
                    Key::PageUp => -page,
                    _ => page,
                };
                let (to, x) = vertical(rows);
                goal = Some(x);
                to
            }
            Key::Enter => {
                let indent = line[..indentation(line).min(selection.start.column)].to_owned();
                let indent = if selection.start.line == caret.line { indent } else { String::new() };
                return self.replace(ui, doc, &format!("\n{indent}"));
            }
            Key::Tab => return self.shift_lines(ui, doc, !m.shift),
            Key::Backspace | Key::Delete => {
                let to = if self.has_selection() { self.anchor } else { horizontal(key == Key::Delete) };
                let to = if far && key == Key::Backspace { Position { column: 0, ..caret } } else { to };
                return self.edit(ui, doc, to.min(caret)..to.max(caret), "");
            }
            _ => return,
        };
        let to = self.outside_folds(lines, to, to >= caret);
        self.caret = to;
        if !m.shift {
            self.anchor = to;
        }
        self.moved(ui);
        self.goal = goal;
    }

    /// One character (as people count them) to a side, through the ends of the lines.
    fn step(&self, lines: &[String], at: Position, forward: bool) -> Position {
        let (before, after) = lines[at.line].split_at(at.column);
        if forward {
            match after.graphemes(true).next() {
                Some(next) => Position { column: at.column + next.len(), ..at },
                None if at.line + 1 < lines.len() => Position { line: at.line + 1, column: 0 },
                None => at,
            }
        } else {
            match before.graphemes(true).next_back() {
                Some(previous) => Position { column: at.column - previous.len(), ..at },
                None if at.line > 0 => Position { line: at.line - 1, column: lines[at.line - 1].len() },
                None => at,
            }
        }
    }

    fn word(&self, lines: &[String], forward: bool) -> Position {
        let at = self.caret;
        let (before, after) = lines[at.line].split_at(at.column);
        if (if forward { after } else { before }).is_empty() {
            return self.step(lines, at, forward);
        }
        Position { column: if forward { at.column + word_end(after) } else { word_start(before) }, ..at }
    }

    /// `rows` down (or up) on screen, close to the column where the movement started.
    fn vertical(&self, ui: &Ui, lines: &[String], rows: isize) -> (Position, f32) {
        let Position { mut line, column } = self.caret;
        let mut galley = self.galley(ui, lines, line);
        let caret = galley.pos_from_cursor(CCursor::new(chars(&lines[line], column)));
        let x = self.goal.unwrap_or(caret.left());
        let mut row = (caret.center().y / CODE_LINE) as usize;
        for _ in 0..rows.unsigned_abs() {
            if rows > 0 && row + 1 < galley.rows.len() {
                row += 1;
                continue;
            }
            if rows < 0 && row > 0 {
                row -= 1;
                continue;
            }
            let hidden = |line: usize| self.fold_at(line).map(|(hidden, _)| hidden);
            let next = if rows > 0 {
                hidden(line + 1).map_or(line + 1, |hidden| hidden.end)
            } else {
                let Some(above) = line.checked_sub(1) else { return (Position::default(), x) };
                match hidden(above) {
                    Some(hidden) if hidden.start == 0 => return (Position { line, column: 0 }, x),
                    Some(hidden) => hidden.start - 1,
                    None => above,
                }
            };
            if next >= lines.len() {
                return (Position { line, column: lines[line].len() }, x);
            }
            line = next;
            galley = self.galley(ui, lines, line);
            row = if rows > 0 { 0 } else { galley.rows.len() - 1 };
        }
        let cursor = galley.cursor_from_pos(vec2(x, (row as f32 + 0.5) * CODE_LINE));
        (Position { line, column: byte(&lines[line], cursor.index.0) }, x)
    }

    /// One level of indentation more, or less, in every line of the selection.
    fn shift_lines(&mut self, ui: &Ui, doc: &mut Doc, more: bool) {
        let Doc::Edited(resolution) = doc else { return };
        let lines = resolution.lines();
        let Range { start, end } = self.selection();
        // A selection that stops at the start of a line does not reach it.
        let last = if end.line > start.line && end.column == 0 { end.line - 1 } else { end.line };
        let unit = self.indent.unit();
        let mut moves = Vec::new();
        let shifted: Vec<String> = lines[start.line..=last]
            .iter()
            .map(|line| {
                let spaces = line.bytes().take(self.indent.width).take_while(|b| *b == b' ').count();
                let less = if line.starts_with('\t') { 1 } else { spaces };
                if !more {
                    moves.push(-(less as isize));
                    line[less..].into()
                } else if line.is_empty() && last > start.line {
                    moves.push(0);
                    String::new()
                } else {
                    moves.push(unit.len() as isize);
                    format!("{unit}{line}")
                }
            })
            .collect();
        if moves.iter().all(|m| *m == 0) {
            return;
        }
        let whole =
            Position { line: start.line, column: 0 }..Position { line: last, column: lines[last].len() };
        resolution.edit(whole, &shifted.join("\n"));
        for at in [&mut self.caret, &mut self.anchor] {
            if let Some(by) = at.line.checked_sub(start.line).and_then(|i| moves.get(i)) {
                at.column = at.column.saturating_add_signed(*by);
            }
        }
        self.moved(ui);
    }

    // Drawing.

    /// Draws the pane and lets it scroll, which shows in the next frame. Returns whether it did,
    /// and the gap whose fold was opened.
    pub fn paint(
        &mut self,
        ui: &mut Ui,
        doc: &Doc,
        marks: &Marks,
        settings: &Settings,
    ) -> (bool, Option<usize>) {
        let rect = self.rect;
        let mut opened = None;
        let mut child = ui.new_child(UiBuilder::new().max_rect(rect).id_salt(self.id));
        child.shrink_clip_rect(rect);
        let source = ScrollSource { drag: DragScroll::Never, ..ScrollSource::ALL };
        let output = ScrollArea::new([self.wrap.is_none(), true])
            .auto_shrink(false)
            .scroll_source(source)
            .scroll_offset(self.scroll)
            .show_viewport(&mut child, |ui, _| {
                ui.allocate_space(self.size());
                opened = self.paint_lines(ui, doc, marks, settings);
            });
        let offset = output.state.clamped_offset();
        let scrolled = (offset - self.scroll).abs().max_elem() > 0.01;
        if scrolled {
            self.scroll = offset;
            ui.request_repaint();
        }
        if ui.memory(|m| m.has_focus(self.id)) {
            let top = Rect::from_min_size(rect.min, vec2(rect.width(), 2.0));
            ui.painter().rect_filled(top, 0, FOCUS);
        }
        (scrolled, opened)
    }

    fn paint_lines(&mut self, ui: &mut Ui, doc: &Doc, marks: &Marks, settings: &Settings) -> Option<usize> {
        let lines = doc.lines();
        let rect = self.rect;
        let first = self.line_at(self.scroll.y) as usize;
        let end = (self.line_at(self.scroll.y + rect.height()) as usize + 1).min(lines.len());
        if !self.syntax.reach(lines, end) {
            ui.request_repaint();
        }

        let painter = ui.painter().with_clip_rect(rect);
        for band in &marks.bands {
            if band.lines.end >= first && band.lines.start <= end {
                self.paint_band(&painter, band);
            }
        }

        let text = painter.with_clip_rect(rect.with_min_x(rect.left() + self.gutter));
        let selection = self.selection();
        let from = marks.words.partition_point(|(line, ..)| *line < first);
        let mut words = marks.words[from..].iter().peekable();
        for index in first..end {
            if self.fold_at(index).is_some() {
                continue;
            }
            let line = &lines[index];
            let at = pos2(self.origin.x + self.text_left(), self.y(index));
            let galley = self.galley(ui, lines, index);
            // Lines that a fold hides may have marks too.
            while words.next_if(|(marked, ..)| *marked < index).is_some() {}
            while let Some((_, range, look)) = words.next_if(|(marked, ..)| *marked == index) {
                for place in places(&galley, chars(line, range.start)..chars(line, range.end)) {
                    let place = place.translate(at.to_vec2());
                    // Softer than the edge of the band, which comes first.
                    let edge = Stroke::new(1.0, look.edge().gamma_multiply(0.7));
                    text.rect(word_box(place), RADIUS_SM, look.word(), edge, StrokeKind::Inside);
                }
            }
            if selection.start < selection.end && (selection.start.line..=selection.end.line).contains(&index)
            {
                let start =
                    if index == selection.start.line { chars(line, selection.start.column) } else { 0 };
                let goes_on = index < selection.end.line;
                let stop = if goes_on { line.chars().count() } else { chars(line, selection.end.column) };
                let mut found = places(&galley, start..stop);
                if goes_on {
                    // The line break is selected too.
                    let edge = galley.pos_from_cursor(CCursor::new(stop)).left_top();
                    found.push(Rect::from_min_size(edge, vec2(self.advance / 2.0, CODE_LINE)));
                }
                for place in found {
                    text.rect_filled(place.translate(at.to_vec2()), 0, SELECTION);
                }
            }
            self.paint_spaces(&text, &galley, line, at, settings);
            // Wide characters make a line longer than its count.
            self.longest = self.longest.max(if self.wrap.is_none() { galley.size().x } else { 0.0 });
            text.galley(at, galley, TEXT);
            if settings.numbers {
                let right = pos2(rect.left() + self.gutter - SPACE_2, at.y + CODE_LINE / 2.0);
                painter.text(right, Align2::RIGHT_CENTER, index + 1, code_font(), TEXT_SOFT);
            }
        }

        if doc.is_edited() && ui.memory(|m| m.has_focus(self.id)) {
            let caret = self.caret_rect(ui, lines).translate(self.origin.to_vec2());
            let idle = ui.input(|i| i.time) - self.active_at;
            paint_text_cursor(ui, &text, caret, idle);
            if ui.memory(|m| m.owns_ime_events(self.id)) {
                ui.output_mut(|o| {
                    o.ime = Some(IMEOutput {
                        purpose: IMEPurpose::Normal,
                        rect,
                        cursor_rect: caret,
                        should_interrupt_composition: false,
                    });
                });
            }
        }
        self.paint_folds(ui, first..end)
    }

    fn paint_band(&self, painter: &Painter, band: &Band) {
        let Range { start, end } = band.lines;
        let top = self.y(start);
        let edge = Stroke::new(1.0, band.look.outline(band.done));
        let x = self.rect.x_range();
        if start == end {
            painter.hline(x, top - 0.5, edge);
            return;
        }
        let bottom = self.y(end - 1) + self.heights[end - 1];
        if !band.done {
            painter.rect_filled(Rect::from_x_y_ranges(x, top..=bottom), 0, band.look.fill());
        }
        painter.hline(x, top + 0.5, edge);
        painter.hline(x, bottom - 0.5, edge);
    }

    fn paint_spaces(&self, painter: &Painter, galley: &Galley, line: &str, at: Pos2, settings: &Settings) {
        if settings.guides {
            let tab = 4;
            let columns: usize =
                line[..indentation(line)].chars().map(|c| if c == '\t' { tab } else { 1 }).sum();
            let level = if line.starts_with('\t') { tab } else { self.indent.width };
            for column in (0..columns).step_by(level) {
                let x = at.x + column as f32 * self.advance + 0.5;
                painter.vline(x, at.y..=at.y + CODE_LINE, Stroke::new(1.0, LINE));
            }
        }
        if !settings.spaces || !line.contains([' ', '\t']) {
            return;
        }
        let glyphs = galley.rows.iter().flat_map(|row| row.glyphs.iter().map(move |glyph| (row.pos, glyph)));
        for (row, glyph) in glyphs {
            let left = at + row.to_vec2() + vec2(glyph.pos.x, CODE_LINE / 2.0);
            match glyph.chr {
                ' ' => {
                    painter.circle_filled(left + vec2(glyph.advance_width / 2.0, 1.0), 1.0, TEXT_OFF);
                }
                '\t' => {
                    let to = left.x + glyph.advance_width - 3.0;
                    painter.hline(left.x + 3.0..=to, left.y, Stroke::new(1.0, TEXT_OFF));
                }
                _ => {}
            }
        }
    }

    fn paint_folds(&self, ui: &mut Ui, visible: Lines) -> Option<usize> {
        let mut opened = None;
        for (hidden, gap) in &self.folds {
            if !visible.contains(&hidden.start) {
                continue;
            }
            let size = vec2(self.rect.width(), FOLD_LINE);
            let rect = Rect::from_min_size(pos2(self.rect.left(), self.y(hidden.start)), size);
            let text = format!("{} linhas iguais", hidden.len());
            let response = ui.interact(rect, self.id.with(gap), Sense::click());
            response.widget_info(|| WidgetInfo::labeled(Role::Button, true, &text));
            let (fill, color) = if response.hovered() { (BG_HOVER, TEXT) } else { (BG_SIDE, TEXT_SOFT) };
            ui.painter().rect_filled(rect, 0, fill);
            let left = pos2(rect.left() + SPACE_3, rect.center().y);
            ui.painter().text(left, Align2::LEFT_CENTER, text, ui_font(TEXT_SM, Weight::Regular), color);
            crate::ui::focus_ring(ui, rect.shrink(3.0), &response);
            if response.on_hover_text("Mostrar este trecho").clicked() {
                opened = Some(*gap);
            }
        }
        opened
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_are_found_from_both_ends() {
        assert_eq!(word_end("  foo.bar"), 5);
        assert_eq!(word_end(".bar"), 1);
        assert_eq!(word_start("foo.bar  "), 4);
        assert_eq!(word_start("ação"), 0);
        assert_eq!((word_end(""), word_start("")), (0, 0));
    }

    #[test]
    fn spec_0025_ca_03_the_box_of_a_word_stays_inside_the_line() {
        let line = Rect::from_min_size(pos2(40.0, 100.0), vec2(30.0, CODE_LINE));
        let word = word_box(line);
        assert!(word.top() - 1.0 > line.top() && word.bottom() + 1.0 < line.bottom());
        assert!(word.x_range().contains(line.left()) && word.x_range().contains(line.right()));
    }

    #[test]
    fn indentation_comes_from_the_text() {
        let indent = |text: &str| Indent::of(&text.lines().map(Into::into).collect::<Vec<_>>());
        assert_eq!(indent("a\n  b\n    c"), Indent { width: 2, tabs: false });
        assert_eq!(indent("a\n   \n * b"), Indent { width: 4, tabs: false });
        assert_eq!(indent("a\n\tb"), Indent { width: 4, tabs: true });
    }

    #[test]
    fn hidden_characters_are_shown() {
        assert_eq!(visible("a\u{202e}b\u{200b}\tc"), "a•b•\tc");
    }

    #[test]
    fn the_text_between_two_positions() {
        let lines: Vec<String> = ["um", "dois", "três"].map(Into::into).to_vec();
        let at = |line, column| Position { line, column };
        assert_eq!(slice(&lines, at(0, 1)..at(2, 2)), "m\ndois\ntr");
        assert_eq!(slice(&lines, at(1, 1)..at(1, 3)), "oi");
    }
}
