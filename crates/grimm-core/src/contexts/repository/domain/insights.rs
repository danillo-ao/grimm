use std::collections::HashMap;
use std::hash::Hash;
use std::path::Path;

use super::{DAY, FileStat};

const PERIOD: i64 = 30 * DAY;
/// How many periods of 30 days `Insights` looks back.
pub const PERIODS: usize = 12;
/// The files `Insights` names.
const TOUCHED: usize = 10;

/// A commit of the history and what it changed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Activity {
    pub author: String,
    pub date: i64,
    /// On the clock of the author: 0 is Sunday.
    pub weekday: usize,
    pub hour: usize,
    pub files: Vec<FileStat>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Contributor {
    pub name: String,
    pub commits: usize,
    pub added: u64,
    pub removed: u64,
}

/// What the history tells about the project (SPEC-0012).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Insights {
    /// Unix seconds of the end of the last period, exclusive.
    pub end: i64,
    /// Commits of the whole history.
    pub commits: usize,
    /// Files in the HEAD.
    pub tracked: usize,
    /// Lines added and removed in each period, the oldest first.
    pub periods: [(u64, u64); PERIODS],
    /// The most frequent first.
    pub contributors: Vec<Contributor>,
    /// Commits by weekday, from Sunday, and hour.
    pub hours: [[usize; 24]; 7],
    /// The files that most commits changed.
    pub touched: Vec<(String, usize)>,
    /// Files of the HEAD by extension, in lower case. Empty for the ones without it.
    pub extensions: Vec<(String, usize)>,
}

impl Insights {
    /// When the first period starts.
    pub fn start(end: i64) -> i64 {
        end - PERIODS as i64 * PERIOD
    }

    pub fn new(end: i64, commits: usize, history: &[Activity], files: &[String]) -> Self {
        let mut periods = [(0, 0); PERIODS];
        let mut hours = [[0; 24]; 7];
        let mut contributors: HashMap<&str, Contributor> = HashMap::new();
        let mut touched = HashMap::new();
        for commit in history.iter().filter(|c| (Self::start(end)..end).contains(&c.date)) {
            let lines = commit.files.iter().filter_map(|f| f.lines);
            let (added, removed) =
                lines.fold((0, 0), |(a, r), (more, less)| (a + u64::from(more), r + u64::from(less)));
            let period = &mut periods[((commit.date - Self::start(end)) / PERIOD) as usize];
            *period = (period.0 + added, period.1 + removed);
            hours[commit.weekday % 7][commit.hour % 24] += 1;
            let by = contributors.entry(&commit.author).or_default();
            by.commits += 1;
            by.added += added;
            by.removed += removed;
            for file in &commit.files {
                *touched.entry(file.path.as_str()).or_default() += 1;
            }
        }
        let mut contributors: Vec<_> =
            contributors.into_iter().map(|(name, c)| Contributor { name: name.into(), ..c }).collect();
        contributors.sort_by(|a, b| b.commits.cmp(&a.commits).then_with(|| a.name.cmp(&b.name)));
        let mut touched = ranked(touched);
        touched.truncate(TOUCHED);
        let mut extensions = HashMap::new();
        for file in files {
            let extension = Path::new(file).extension().map(|e| e.to_string_lossy().to_lowercase());
            *extensions.entry(extension.unwrap_or_default()).or_default() += 1;
        }
        let (tracked, extensions) = (files.len(), ranked(extensions));
        Self { end, commits, tracked, periods, contributors, hours, touched, extensions }
    }

    /// The first and the last second of a period.
    pub fn period(&self, index: usize) -> (i64, i64) {
        let start = Self::start(self.end) + index as i64 * PERIOD;
        (start, start + PERIOD - 1)
    }
}

/// The largest first and, among equals, by name.
fn ranked<T: Into<String> + Eq + Hash>(counts: HashMap<T, usize>) -> Vec<(String, usize)> {
    let mut ranked: Vec<_> = counts.into_iter().map(|(name, n)| (name.into(), n)).collect();
    ranked.sort_by(|(a, m), (b, n)| n.cmp(m).then_with(|| a.cmp(b)));
    ranked
}

#[cfg(test)]
mod tests {
    use super::*;

    fn commit(date: i64, author: &str, files: &[(&str, Option<(u32, u32)>)]) -> Activity {
        let file =
            |(path, lines): &(&str, _)| FileStat { path: (*path).into(), original_path: None, lines: *lines };
        let files = files.iter().map(file).collect();
        Activity { author: author.into(), date, weekday: 6, hour: 23, files }
    }

    #[test]
    fn spec_0012_ca_01_and_ca_02_lines_fall_in_their_period_and_contributors_are_ranked() {
        let end = 100 * PERIOD;
        let start = Insights::start(end);
        let lines = |a, r| [("a", Some((a, r)))];
        let history = [
            commit(end, "futuro", &lines(1, 1)),
            commit(end - 1, "Caio", &lines(10, 1)),
            commit(end - PERIOD, "Bia", &lines(20, 2)),
            commit(end - PERIOD - 1, "Ana", &lines(5, 0)),
            commit(start, "Caio", &lines(7, 3)),
            commit(start - 1, "antes", &lines(1, 1)),
        ];
        let insights = Insights::new(end, 6, &history, &[]);
        assert_eq!(insights.periods[0], (7, 3));
        assert_eq!(insights.periods[10..], [(5, 0), (30, 3)]);
        assert_eq!(insights.period(PERIODS - 1), (end - PERIOD, end - 1));
        let all: Vec<_> =
            insights.contributors.iter().map(|c| (c.name.as_str(), c.commits, c.added, c.removed)).collect();
        assert_eq!(all, [("Caio", 2, 17, 4), ("Ana", 1, 5, 0), ("Bia", 1, 20, 2)]);
        assert_eq!(insights.hours[6][23], 4);
    }

    #[test]
    fn spec_0012_ca_04_files_are_ranked_by_commits_and_extensions_by_files() {
        let history = [
            commit(1, "Ana", &[("b.png", None), ("a.rs", Some((1, 0)))]),
            commit(2, "Ana", &[("b.png", None)]),
        ];
        let files = ["x/A.RS", "b.rs", ".gitignore", "Makefile", "c.d/sem", "e.md"].map(String::from);
        let insights = Insights::new(3, 2, &history, &files);
        assert_eq!(insights.touched, [("b.png".into(), 2), ("a.rs".into(), 1)]);
        let expected = [("", 3), ("rs", 2), ("md", 1)].map(|(name, n)| (name.to_owned(), n));
        assert_eq!((insights.tracked, insights.extensions), (6, expected.into()));
    }
}
