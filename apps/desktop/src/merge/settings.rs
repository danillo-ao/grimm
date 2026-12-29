use grimm_core::contexts::merge::domain::Whitespace;
use serde_json::{Value, json};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Settings {
    pub whitespace: Whitespace,
    /// Marks the words that differ, not only the lines.
    pub words: bool,
    pub collapse: bool,
    /// Unchanged lines left visible next to a change when collapsing.
    pub context: usize,
    pub sync: bool,
    pub apply_on_open: bool,
    pub wrap: bool,
    pub spaces: bool,
    pub guides: bool,
    pub numbers: bool,
}

pub const CONTEXTS: [(usize, &str); 4] = [(1, "1"), (2, "2"), (4, "4"), (8, "8")];

/// How each one is saved, and what the person reads.
pub const WHITESPACES: [(Whitespace, &str, &str); 3] = [
    (Whitespace::Keep, "keep", "Considerar espaços"),
    (Whitespace::Trim, "trim", "Ignorar espaços nas pontas"),
    (Whitespace::Ignore, "ignore", "Ignorar todos os espaços"),
];

impl Default for Settings {
    fn default() -> Self {
        Self {
            whitespace: Whitespace::Keep,
            words: true,
            collapse: false,
            context: 4,
            sync: true,
            apply_on_open: false,
            wrap: false,
            spaces: false,
            guides: false,
            numbers: true,
        }
    }
}

impl Settings {
    pub const KEY: &str = "grimm.merge";

    /// Anything missing or unknown falls back to the default.
    pub fn parse(raw: &str) -> Self {
        let saved: Value = serde_json::from_str(raw).unwrap_or_default();
        let default = Self::default();
        let flag = |name: &str, default: bool| saved[name].as_bool().unwrap_or(default);
        let whitespace = WHITESPACES.iter().find(|(_, name, _)| saved["whitespace"] == *name);
        let context = CONTEXTS.iter().find(|(n, _)| saved["context"] == *n);
        Self {
            whitespace: whitespace.map_or(default.whitespace, |(w, ..)| *w),
            words: flag("words", default.words),
            collapse: flag("collapse", default.collapse),
            context: context.map_or(default.context, |(n, _)| *n),
            sync: flag("sync", default.sync),
            apply_on_open: flag("applyOnOpen", default.apply_on_open),
            wrap: flag("wrap", default.wrap),
            spaces: flag("spaces", default.spaces),
            guides: flag("guides", default.guides),
            numbers: flag("numbers", default.numbers),
        }
    }

    pub fn to_json(&self) -> String {
        let whitespace = WHITESPACES.iter().find(|(w, ..)| *w == self.whitespace).map(|(_, name, _)| name);
        json!({
            "whitespace": whitespace,
            "words": self.words,
            "collapse": self.collapse,
            "context": self.context,
            "sync": self.sync,
            "applyOnOpen": self.apply_on_open,
            "wrap": self.wrap,
            "spaces": self.spaces,
            "guides": self.guides,
            "numbers": self.numbers,
        })
        .to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spec_0007_ca_09_missing_or_corrupt_settings_fall_back_to_the_default() {
        assert_eq!(Settings::parse(""), Settings::default());
        assert_eq!(Settings::parse(r#"{"wrap":"#), Settings::default());
        assert_eq!(
            Settings::parse(r#"{"wrap":true,"sync":"não","whitespace":"x","context":3,"outro":1}"#),
            Settings { wrap: true, ..Settings::default() }
        );
        let changed =
            Settings { whitespace: Whitespace::Ignore, context: 8, words: false, ..Settings::default() };
        assert_eq!(Settings::parse(&changed.to_json()), changed);
    }
}
