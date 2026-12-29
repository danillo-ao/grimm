use std::hash::{DefaultHasher, Hash, Hasher};
use std::ops::Range;
use std::str::FromStr;
use std::sync::LazyLock;
use std::time::{Duration, Instant};

use eframe::egui;
use syntect::highlighting::{
    Color, HighlightIterator, HighlightState, Highlighter, ScopeSelectors, StyleModifier, Theme, ThemeItem,
    ThemeSettings,
};
use syntect::parsing::{ParseState, ScopeStack, SyntaxReference, SyntaxSet};

use crate::tokens::*;

static SYNTAXES: LazyLock<SyntaxSet> = LazyLock::new(two_face::syntax::extra_newlines);

static THEME: LazyLock<Theme> = LazyLock::new(|| {
    let color = |c: egui::Color32| Color { r: c.r(), g: c.g(), b: c.b(), a: 255 };
    let rules = [
        ("keyword, storage", SYNTAX_KEYWORD),
        ("keyword.operator", TEXT),
        ("keyword.operator.word, keyword.operator.logical.python", SYNTAX_KEYWORD),
        ("string, constant.character.escape", SYNTAX_STRING),
        ("constant.numeric, constant.language", SYNTAX_NUMBER),
        ("comment", SYNTAX_COMMENT),
        ("entity.name, support.type, support.class, entity.other.attribute-name", SYNTAX_TYPE),
        (
            "entity.name.function, entity.name.tag, entity.name.section, support.function, variable.function, \
             markup.heading",
            SYNTAX_FUNCTION,
        ),
    ];
    Theme {
        settings: ThemeSettings { foreground: Some(color(TEXT)), ..Default::default() },
        scopes: rules
            .into_iter()
            .map(|(scope, foreground)| ThemeItem {
                scope: ScopeSelectors::from_str(scope).expect("valid selector"),
                style: StyleModifier { foreground: Some(color(foreground)), ..Default::default() },
            })
            .collect(),
        ..Default::default()
    }
});

/// Reading the grammars takes a while the first time: call it outside the interface thread.
pub fn warm_up() {
    LazyLock::force(&SYNTAXES);
    LazyLock::force(&THEME);
}

type Span = (Range<usize>, egui::Color32);

struct Highlighted {
    hash: u64,
    spans: Vec<Span>,
    /// What the next line starts from.
    after: (ParseState, HighlightState),
}

/// The colors of a text, found from the top down as far as someone looks.
#[derive(Default)]
pub struct Syntax {
    language: Option<&'static SyntaxReference>,
    lines: Vec<Highlighted>,
}

fn hash(line: &str) -> u64 {
    let mut hasher = DefaultHasher::new();
    line.hash(&mut hasher);
    hasher.finish()
}

impl Syntax {
    /// Longer lines are data, not code, and take too long.
    const MAX_LINE: usize = 2_000;

    pub fn of(path: &str) -> Self {
        let name = path.rsplit('/').next().unwrap_or(path);
        let extension = name.rsplit('.').next().unwrap_or(name);
        let find = |text| SYNTAXES.find_syntax_by_extension(text);
        Self { language: find(name).or_else(|| find(extension)), lines: Vec::new() }
    }

    /// Forgets everything from the first line that changed.
    pub fn changed(&mut self, lines: &[String]) {
        let same = self.lines.iter().zip(lines).take_while(|(known, line)| known.hash == hash(line)).count();
        self.lines.truncate(same);
    }

    /// Colors the lines up to `end`. Returns `false` when it ran out of time and needs another go.
    pub fn reach(&mut self, lines: &[String], end: usize) -> bool {
        let Some(language) = self.language else { return true };
        let highlighter = Highlighter::new(&THEME);
        let start = Instant::now();
        for line in &lines[self.lines.len().min(end)..end] {
            if start.elapsed() > Duration::from_millis(6) {
                return false;
            }
            let (mut parser, mut state) = match self.lines.last() {
                Some(last) => last.after.clone(),
                None => (ParseState::new(language), HighlightState::new(&highlighter, ScopeStack::new())),
            };
            let mut spans = Vec::new();
            if line.len() <= Self::MAX_LINE {
                let text = format!("{line}\n");
                let Ok(ops) = parser.parse_line(&text, &SYNTAXES) else {
                    // A broken grammar is not worth a message: everything works without colors.
                    self.language = None;
                    return true;
                };
                let mut at = 0;
                for (style, piece) in HighlightIterator::new(&mut state, &ops, &text, &highlighter) {
                    let Color { r, g, b, .. } = style.foreground;
                    let range = at..(at + piece.len()).min(line.len());
                    at += piece.len();
                    if !range.is_empty() {
                        spans.push((range, egui::Color32::from_rgb(r, g, b)));
                    }
                }
            }
            self.lines.push(Highlighted { hash: hash(line), spans, after: (parser, state) });
        }
        true
    }

    pub fn spans(&self, line: usize) -> &[Span] {
        self.lines.get(line).map_or(&[], |l| &l.spans)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn color_of(syntax: &Syntax, line: usize, column: usize) -> egui::Color32 {
        syntax.spans(line).iter().find(|(range, _)| range.contains(&column)).unwrap().1
    }

    #[test]
    fn colors_follow_the_language_and_survive_an_edit_above() {
        let mut lines: Vec<String> =
            ["/* a", "b */", "export const total: number = 1"].map(Into::into).to_vec();
        let mut syntax = Syntax::of("src/pedido.ts");
        while !syntax.reach(&lines, 3) {}
        assert_eq!(color_of(&syntax, 1, 0), SYNTAX_COMMENT);
        assert_eq!(color_of(&syntax, 2, 8), SYNTAX_KEYWORD);
        assert_eq!(color_of(&syntax, 2, 29), SYNTAX_NUMBER);
        lines[0] = "a".into();
        syntax.changed(&lines);
        assert!(syntax.spans(2).is_empty());
        while !syntax.reach(&lines, 3) {}
        assert_ne!(color_of(&syntax, 1, 0), SYNTAX_COMMENT);
        assert!(Syntax::of("Makefile").language.is_some());
        assert!(Syntax::of("dados.xyz").reach(&lines, 3));
    }
}
