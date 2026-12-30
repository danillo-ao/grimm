use std::borrow::Cow;
use std::hash::Hash;
use std::ops::Range;

use similar::{Algorithm, DiffTag, capture_diff_slices};

pub mod resolution;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Ours,
    Theirs,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SideState {
    Modified,
    Added,
    Deleted,
    /// Only happens in rename conflicts: the path never existed on this side.
    Absent,
}

impl SideState {
    pub fn from_stages(in_base: bool, in_side: bool) -> Self {
        match (in_base, in_side) {
            (true, true) => Self::Modified,
            (false, true) => Self::Added,
            (true, false) => Self::Deleted,
            (false, false) => Self::Absent,
        }
    }
}

/// What keeps a file from being merged line by line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Obstacle {
    /// Deleted on a side, or never there.
    MissingSide,
    Symlink,
    Submodule,
    Binary,
    /// Text in another encoding.
    NotUtf8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConflictedFile {
    pub path: String,
    pub ours: SideState,
    pub theirs: SideState,
    /// Why only a whole side can be taken. `None` when the editor opens the file.
    pub obstacle: Option<Obstacle>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OperationKind {
    Merge,
    Rebase,
    CherryPick,
    Revert,
}

impl OperationKind {
    pub fn git_command(self) -> &'static str {
        match self {
            Self::Merge => "merge",
            Self::Rebase => "rebase",
            Self::CherryPick => "cherry-pick",
            Self::Revert => "revert",
        }
    }
}

/// What is being integrated, with the names the user knows each side by.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MergeSession {
    /// `None` when conflicts come from outside an operation, such as `git stash pop`.
    pub operation: Option<OperationKind>,
    pub ours_label: String,
    pub theirs_label: String,
    pub files: Vec<ConflictedFile>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChunkKind {
    Ours,
    Theirs,
    /// Both sides made the same change.
    Both,
    Conflict,
}

/// How much spacing counts when lines are compared.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Whitespace {
    Keep,
    Trim,
    Ignore,
}

impl Whitespace {
    fn keys<'a>(self, texts: &[&'a str]) -> Vec<Cow<'a, str>> {
        let key = |text: &'a str| match self {
            Self::Keep => text.into(),
            Self::Trim => text.trim().into(),
            Self::Ignore => text.split_whitespace().collect::<String>().into(),
        };
        texts.iter().copied().map(key).collect()
    }
}

/// A commit that changed the file on one side of the merge.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SideCommit {
    pub hash: String,
    pub author: String,
    /// Unix time, in seconds.
    pub date: i64,
    pub subject: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SideCommits {
    pub ours: Vec<SideCommit>,
    pub theirs: Vec<SideCommit>,
}

/// Line ranges over `text.split('\n')`, so a final newline shows up as a last empty line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chunk {
    pub kind: ChunkKind,
    pub base: Range<usize>,
    pub ours: Range<usize>,
    pub theirs: Range<usize>,
    /// The lines that combine both sides of a simple conflict (SPEC-0007).
    pub resolution: Option<Vec<String>>,
}

impl Chunk {
    pub fn range(&self, side: Side) -> &Range<usize> {
        match side {
            Side::Ours => &self.ours,
            Side::Theirs => &self.theirs,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Choice {
    Ours,
    Theirs,
    /// Ours first, then theirs.
    Both,
}

/// Three versions of a file, normalized to LF, and where they differ.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MergeDocument {
    pub base: String,
    pub ours: String,
    pub theirs: String,
    /// Where the result starts: the base plus the changes that are only spacing and were ignored.
    pub start: String,
    pub chunks: Vec<Chunk>,
    crlf: bool,
}

pub fn lines(text: &str) -> Vec<&str> {
    text.split('\n').collect()
}

impl MergeDocument {
    pub fn new(base: &str, ours: &str, theirs: &str, whitespace: Whitespace) -> Self {
        // shortcut: a file mixing LF and CRLF is saved with its majority ending, split per line if that ever matters
        let crlf = ours.matches("\r\n").count() * 2 > ours.matches('\n').count();
        let [base, ours, theirs] = [base, ours, theirs].map(|text| text.replace("\r\n", "\n"));
        let [b, o, t] = [&base, &ours, &theirs].map(|text| lines(text));
        let mut chunks = three_way(&whitespace.keys(&b), &whitespace.keys(&o), &whitespace.keys(&t));
        for chunk in chunks.iter_mut().filter(|c| c.kind == ChunkKind::Conflict) {
            chunk.resolution =
                combine(&b[chunk.base.clone()], &o[chunk.ours.clone()], &t[chunk.theirs.clone()]);
        }
        let start = settle(&b, &o, &t, &chunks).join("\n");
        Self { base, ours, theirs, start, chunks, crlf }
    }

    pub fn conflicts(&self) -> impl Iterator<Item = &Chunk> {
        self.chunks.iter().filter(|c| c.kind == ChunkKind::Conflict)
    }

    /// Applies every change that does not conflict and `choose`s a side for each one that does.
    pub fn compose<E>(&self, choose: impl FnMut(&Chunk) -> Result<Choice, E>) -> Result<String, E> {
        let [start, ours, theirs] = [&self.start, &self.ours, &self.theirs].map(|text| lines(text));
        Ok(compose(&start, &ours, &theirs, &self.chunks, choose)?.join("\n"))
    }

    /// Restores the line ending the file had on our side.
    pub fn encode(&self, content: &str) -> String {
        let content = content.replace("\r\n", "\n");
        if self.crlf { content.replace('\n', "\r\n") } else { content }
    }
}

/// Git writes these at the start of a line, seven characters long.
pub fn has_conflict_markers(content: &[u8]) -> bool {
    let starts = |marker: &[u8]| content.split(|b| *b == b'\n').any(|line| line.starts_with(marker));
    starts(b"<<<<<<< ") && starts(b">>>>>>> ")
}

/// The base with the spacing each side changed outside the chunks; ours wins when both did.
/// Outside the chunks the three versions match one to one, spacing aside.
fn settle<'a>(base: &[&'a str], ours: &[&'a str], theirs: &[&'a str], chunks: &[Chunk]) -> Vec<&'a str> {
    let mut result = base.to_vec();
    let mut at = (0, 0, 0);
    let ends = chunks.iter().map(|c| (c.base.start, (c.base.end, c.ours.end, c.theirs.end)));
    for (gap_end, next) in ends.chain([(base.len(), at)]) {
        for (i, unit) in result[at.0..gap_end].iter_mut().enumerate() {
            let (our, their) = (ours[at.1 + i], theirs[at.2 + i]);
            *unit = if our == *unit { their } else { our };
        }
        at = next;
    }
    result
}

fn compose<'a, E>(
    start: &[&'a str],
    ours: &[&'a str],
    theirs: &[&'a str],
    chunks: &[Chunk],
    mut choose: impl FnMut(&Chunk) -> Result<Choice, E>,
) -> Result<Vec<&'a str>, E> {
    let mut result = Vec::new();
    let mut next = 0;
    for chunk in chunks {
        result.extend(&start[next..chunk.base.start]);
        next = chunk.base.end;
        let choice = match chunk.kind {
            ChunkKind::Ours | ChunkKind::Both => Choice::Ours,
            ChunkKind::Theirs => Choice::Theirs,
            ChunkKind::Conflict => choose(chunk)?,
        };
        if choice != Choice::Theirs {
            result.extend(&ours[chunk.ours.clone()]);
        }
        if choice != Choice::Ours {
            result.extend(&theirs[chunk.theirs.clone()]);
        }
    }
    result.extend(&start[next..]);
    Ok(result)
}

/// Splits into words and single symbols, each one carrying the spacing before it. Two changes only
/// count as apart when something other than spacing is unchanged between them.
fn words(text: &str) -> Vec<&str> {
    let is_word = |c: char| c.is_alphanumeric() || c == '_';
    let mut units = Vec::new();
    let (mut start, mut previous) = (0, ' ');
    for (i, c) in text.char_indices() {
        if !previous.is_whitespace() && !(is_word(previous) && is_word(c)) {
            units.push(&text[start..i]);
            start = i;
        }
        previous = c;
    }
    if start < text.len() {
        units.push(&text[start..]);
    }
    units
}

/// Merges a conflict word by word. `None` when both sides changed the same place.
fn combine(base: &[&str], ours: &[&str], theirs: &[&str]) -> Option<Vec<String>> {
    // shortcut: larger conflicts are never simple, because comparing words is quadratic at worst
    const MAX_BYTES: usize = 60_000;
    let texts =
        [base, ours, theirs].map(|lines| lines.iter().map(|line| format!("{line}\n")).collect::<String>());
    if texts.iter().map(String::len).sum::<usize>() > MAX_BYTES {
        return None;
    }
    let [base, ours, theirs] = texts.each_ref().map(|text| words(text));
    let text = [Whitespace::Keep, Whitespace::Ignore].into_iter().find_map(|spacing| {
        let chunks = three_way(&spacing.keys(&base), &spacing.keys(&ours), &spacing.keys(&theirs));
        // Taking one side must not drop spacing the other one changed there.
        let blocked = chunks.iter().any(|c| match c.kind {
            ChunkKind::Ours => theirs[c.theirs.clone()] != base[c.base.clone()],
            ChunkKind::Theirs => ours[c.ours.clone()] != base[c.base.clone()],
            ChunkKind::Both => false,
            ChunkKind::Conflict => true,
        });
        let start = (!blocked).then(|| settle(&base, &ours, &theirs, &chunks))?;
        compose(&start, &ours, &theirs, &chunks, |_| Err(())).ok().map(|units| units.concat())
    })?;
    if text.is_empty() {
        return Some(Vec::new());
    }
    Some(lines(text.strip_suffix('\n')?).into_iter().map(Into::into).collect())
}

/// The byte ranges of two texts that differ, word by word, without the spacing the policy ignores.
pub fn word_changes(a: &str, b: &str, whitespace: Whitespace) -> Vec<(Range<usize>, Range<usize>)> {
    // shortcut: longer texts get no word marks, because comparing words is quadratic at worst
    const MAX_BYTES: usize = 60_000;
    if a.len() + b.len() > MAX_BYTES {
        return Vec::new();
    }
    let [places_a, places_b] = [a, b].map(|text| {
        let mut places = tokens(text);
        places.retain(|r| whitespace != Whitespace::Ignore || !is_spacing(&text[r.clone()]));
        places
    });
    let units = |text: &str, places: &[Range<usize>]| -> Vec<String> {
        places.iter().map(|r| text[r.clone()].to_owned()).collect()
    };
    let span = |text: &str, places: &[Range<usize>], changed: Range<usize>| {
        let start = places.get(changed.start).map_or(text.len(), |r| r.start);
        start..places[..changed.end].last().map_or(start, |r| r.end).max(start)
    };
    capture_diff_slices(Algorithm::Patience, &units(a, &places_a), &units(b, &places_b))
        .iter()
        .map(|op| op.as_tag_tuple())
        .filter(|(tag, ..)| *tag != DiffTag::Equal)
        .map(|(_, old, new)| (span(a, &places_a, old), span(b, &places_b, new)))
        .filter(|(old, new)| whitespace != Whitespace::Trim || !is_edge_spacing(a, old, b, new))
        .map(|(old, new)| {
            let [bare_old, bare_new] = [bare(a, &old), bare(b, &new)];
            // With spacing around both, the spacing itself may be what changed.
            if bare_old == old || bare_new == new { (bare_old, bare_new) } else { (old, new) }
        })
        .collect()
}

/// The range without the spacing around its words. Spacing alone stays.
fn bare(text: &str, range: &Range<usize>) -> Range<usize> {
    let part = &text[range.clone()];
    let start = range.start + part.len() - part.trim_start().len();
    if part.trim().is_empty() { range.clone() } else { start..start + part.trim().len() }
}

/// A line break is never only spacing: it changes which lines match.
fn is_spacing(text: &str) -> bool {
    text.trim().is_empty() && !text.contains('\n')
}

/// Words, spacing, line breaks and single symbols.
fn tokens(text: &str) -> Vec<Range<usize>> {
    let class = |c: char| match c {
        '\n' => None,
        c if c.is_alphanumeric() || c == '_' => Some(true),
        c if c.is_whitespace() => Some(false),
        _ => None,
    };
    let mut places: Vec<Range<usize>> = Vec::new();
    let mut previous = None;
    for (i, c) in text.char_indices() {
        let end = i + c.len_utf8();
        match places.last_mut() {
            Some(last) if class(c).is_some() && class(c) == previous => last.end = end,
            _ => places.push(i..end),
        }
        previous = class(c);
    }
    places
}

/// The change is only spacing at the ends of a line.
fn is_edge_spacing(a: &str, old: &Range<usize>, b: &str, new: &Range<usize>) -> bool {
    let (before, after) = (&a[old.clone()], &b[new.clone()]);
    if before.contains('\n') || after.contains('\n') {
        return false;
    }
    let ends = |text: &str, at: usize| {
        let end = text[at..].find('\n').map_or(text.len(), |i| at + i);
        (text[..at].rfind('\n').map_or(0, |i| i + 1), end)
    };
    let line = |text: &str, at: usize| {
        let (start, end) = ends(text, at);
        text[start..end].trim().to_owned()
    };
    let at_edge = |text: &str, r: &Range<usize>| {
        let (start, end) = (ends(text, r.start).0, ends(text, r.end).1);
        text[start..r.start].trim().is_empty() || text[r.end..end].trim().is_empty()
    };
    (is_spacing(before) && is_spacing(after) && at_edge(a, old) && at_edge(b, new))
        || line(a, old.start) == line(b, new.start)
}

fn three_way<T: Hash + Ord>(base: &[T], ours: &[T], theirs: &[T]) -> Vec<Chunk> {
    let changes = |side: &[T]| -> Vec<(Range<usize>, Range<usize>)> {
        capture_diff_slices(Algorithm::Patience, base, side)
            .iter()
            .map(|op| op.as_tag_tuple())
            .filter(|(tag, ..)| *tag != DiffTag::Equal)
            .map(|(_, old, new)| (old, new))
            .collect()
    };
    let (ours_changes, theirs_changes) = (changes(ours), changes(theirs));
    let mut pending = [ours_changes.iter().peekable(), theirs_changes.iter().peekable()];
    // How far each side has drifted from the base after the changes already consumed.
    let mut drift = [0isize; 2];
    let mut chunks = Vec::new();

    while let Some(start) = pending.iter_mut().filter_map(|p| p.peek().map(|c| c.0.start)).min() {
        let mut end = start;
        let mut touched = [false; 2];
        let drift_before = drift;
        // Changes that overlap or touch belong together, so an unchanged line always separates chunks.
        loop {
            let mut grew = false;
            for side in 0..2 {
                while let Some((old, new)) = pending[side].next_if(|c| c.0.start <= end) {
                    end = end.max(old.end);
                    drift[side] = new.end as isize - old.end as isize;
                    touched[side] = true;
                    grew = true;
                }
            }
            if !grew {
                break;
            }
        }
        let range =
            |side: usize| start.strict_add_signed(drift_before[side])..end.strict_add_signed(drift[side]);
        let (ours_range, theirs_range) = (range(0), range(1));
        let kind = match touched {
            [true, false] => ChunkKind::Ours,
            [false, true] => ChunkKind::Theirs,
            _ if ours[ours_range.clone()] == theirs[theirs_range.clone()] => ChunkKind::Both,
            _ => ChunkKind::Conflict,
        };
        chunks.push(Chunk {
            kind,
            base: start..end,
            ours: ours_range,
            theirs: theirs_range,
            resolution: None,
        });
    }
    chunks
}

#[cfg(test)]
mod tests {
    use std::convert::Infallible;

    use super::*;

    fn compose(doc: &MergeDocument, choice: Choice) -> String {
        doc.compose(|_| Ok::<_, Infallible>(choice)).unwrap()
    }

    fn document(base: &str, ours: &str, theirs: &str) -> MergeDocument {
        MergeDocument::new(base, ours, theirs, Whitespace::Keep)
    }

    fn kinds(doc: &MergeDocument) -> Vec<ChunkKind> {
        doc.chunks.iter().map(|c| c.kind).collect()
    }

    #[test]
    fn spec_0003_ca_01_chunks_are_classified() {
        let doc = document("a\nb\nc\nd\ne\nf\ng\n", "A\nb\nc\nX\ne\nf\nG\n", "a\nb\nC\nY\ne\nf\nG\n");
        // Line `c` changed only on their side, but it touches the conflict on `d`.
        assert_eq!(kinds(&doc), [ChunkKind::Ours, ChunkKind::Conflict, ChunkKind::Both]);

        let doc = document("a\nb\nc\n", "A\nb\nc\n", "a\nb\nC\n");
        assert_eq!(kinds(&doc), [ChunkKind::Ours, ChunkKind::Theirs]);
    }

    #[test]
    fn spec_0003_ca_02_composing_takes_the_choice_and_every_clean_change() {
        let doc = document("a\nb\nc\nd\ne\n", "A\nb\nX\nd\ne\n", "a\nb\nY\nd\nE\n");
        assert_eq!(compose(&doc, Choice::Ours), "A\nb\nX\nd\nE\n");
        assert_eq!(compose(&doc, Choice::Theirs), "A\nb\nY\nd\nE\n");
        assert_eq!(compose(&doc, Choice::Both), "A\nb\nX\nY\nd\nE\n");
    }

    /// Whatever the inputs, a side that is the only one to change must come out intact, and chunks
    /// must be ordered, in bounds and separated by unchanged text.
    #[test]
    fn spec_0003_ca_01_chunks_hold_their_invariants_for_every_small_file() {
        let files: Vec<String> = (0..4usize.pow(4))
            .map(|n| {
                (0..4).filter_map(|i| ["a\n", "b\n", "c", ""].get(n / 4usize.pow(i) % 4)).copied().collect()
            })
            .collect();
        let check = |base: &String| {
            for ours in &files {
                assert_eq!(&compose(&document(base, ours, base), Choice::Theirs), ours);
                assert_eq!(&compose(&document(base, base, ours), Choice::Ours), ours);
                for theirs in files.iter().step_by(11) {
                    let doc = document(base, ours, theirs);
                    let (b, o, t) = (lines(base), lines(ours), lines(theirs));
                    let mut at = (0, 0, 0);
                    for (i, c) in doc.chunks.iter().enumerate() {
                        assert!(i == 0 || c.base.start > at.0);
                        assert_eq!(b[at.0..c.base.start], o[at.1..c.ours.start]);
                        assert_eq!(b[at.0..c.base.start], t[at.2..c.theirs.start]);
                        at = (c.base.end, c.ours.end, c.theirs.end);
                    }
                    assert_eq!(b[at.0..], o[at.1..]);
                    assert_eq!(b[at.0..], t[at.2..]);
                }
            }
        };
        let bases: Vec<_> = files.iter().step_by(7).collect();
        std::thread::scope(|scope| {
            for some in bases.chunks(bases.len().div_ceil(4)) {
                scope.spawn(|| some.iter().for_each(|base| check(base)));
            }
        });
    }

    #[test]
    fn spec_0003_ca_07_line_endings_follow_our_side() {
        let doc = document("a\nb\n", "a\r\nx\r\n", "a\ny\n");
        assert_eq!(doc.ours, "a\nx\n");
        assert_eq!(doc.encode("a\nz\n"), "a\r\nz\r\n");
        assert_eq!(document("a\n", "b\n", "c\r\n").encode("d\n"), "d\n");
    }

    #[test]
    fn spec_0007_ca_01_ignored_spacing_makes_no_chunk_and_stays_in_the_start() {
        let versions = ("if a {\nb\nc\nd\n", "  if a {\nb\nX\nd\n", "if  a {\nb\nc\n  d\n");
        let read = |spacing| MergeDocument::new(versions.0, versions.1, versions.2, spacing);

        let ignored = read(Whitespace::Ignore);
        assert_eq!(kinds(&ignored), [ChunkKind::Ours]);
        assert_eq!(ignored.start, "  if a {\nb\nc\n  d\n");
        assert_eq!(compose(&ignored, Choice::Ours), "  if a {\nb\nX\n  d\n");

        // Spacing inside the line still counts for `Trim`, but only their side changed it.
        assert_eq!(kinds(&read(Whitespace::Trim)), [ChunkKind::Theirs, ChunkKind::Ours]);
        assert_eq!(kinds(&read(Whitespace::Keep)), [ChunkKind::Conflict, ChunkKind::Conflict]);
        assert_eq!(read(Whitespace::Keep).start, versions.0);
    }

    fn resolution(base: &str, ours: &str, theirs: &str) -> Option<String> {
        let doc = document(base, ours, theirs);
        assert_eq!(kinds(&doc), [ChunkKind::Conflict]);
        doc.chunks[0].resolution.as_ref().map(|lines| lines.join("\n"))
    }

    #[test]
    fn spec_0007_ca_02_a_conflict_is_simple_when_words_apart_changed() {
        let base = "let total = sum(a, b);";
        let simple = |ours, theirs| resolution(base, ours, theirs);
        assert_eq!(
            simple("let price = sum(a, b);", "let total = sum(a, c);").as_deref(),
            Some("let price = sum(a, c);")
        );
        // Our reindentation and their rename are kept together.
        assert_eq!(
            simple("    let total = sum(a, b);", "let total = sum(a, c);").as_deref(),
            Some("    let total = sum(a, c);")
        );
        // The same edit, spaced differently.
        assert_eq!(
            simple("let total = sum(x, b);", "let total = sum( x, b);").as_deref(),
            Some("let total = sum(x, b);")
        );
        // Same word, neighbouring words, and different insertions at the same place.
        assert_eq!(simple("let x = sum(a, b);", "let y = sum(a, b);"), None);
        assert_eq!(simple("var total = sum(a, b);", "let price = sum(a, b);"), None);
        assert_eq!(simple("let total = sum(a, b, x);", "let total = sum(a, b, y);"), None);
        // Their rename would drop the spacing we changed right before the word.
        assert_eq!(simple("let  total = sum(a, b);", "let price = sum(a, b);"), None);
        assert_eq!(resolution("a\nb", "a\nx", "a"), None);
    }

    /// A combined conflict must hold every word both sides kept or added.
    #[test]
    fn spec_0007_ca_02_word_units_rebuild_the_text() {
        for text in ["", " ", "a", "  olá, mundo_1 \n\tx->y;\n", "a\n\n"] {
            assert_eq!(words(text).concat(), text);
        }
        assert_eq!(words(" ab_1 =c"), [" ab_1", " =", "c"]);
    }

    #[test]
    fn spec_0007_ca_06_only_the_words_that_differ_are_marked() {
        use Whitespace::{Ignore, Keep, Trim};
        let marked = |a: &'static str, b: &'static str, spacing| -> Vec<(&str, &str)> {
            word_changes(a, b, spacing).into_iter().map(|(x, y)| (&a[x], &b[y])).collect()
        };
        assert_eq!(marked("const total = 1", "const price = 1", Keep), [("total", "price")]);
        assert_eq!(marked("ação(ção)", "ação(são)", Keep), [("ção", "são")]);
        assert_eq!(marked("igual", "igual", Keep), []);
        assert_eq!(marked("  a = b", "a = b", Keep).len(), 1);
        assert_eq!(marked("  a = b", "a = b  ", Trim), []);
        assert_eq!(marked("  total = 1", "price = 1", Trim).len(), 1);
        assert_eq!(marked("soma(a, b)", "soma(a,  b)", Trim).len(), 1);
        assert_eq!(marked("  a = b", "a  = b", Ignore), []);
        assert_eq!(marked("a b", "a\nb", Ignore).len(), 1);
    }

    #[test]
    fn spec_0025_ca_01_spacing_around_a_word_is_not_marked() {
        let marked = |a: &'static str, b: &'static str| -> Vec<(&str, &str)> {
            word_changes(a, b, Whitespace::Keep).into_iter().map(|(x, y)| (&a[x], &b[y])).collect()
        };
        assert_eq!(marked("fim", "fim da 1.1.0"), [("", "da 1.1.0")]);
        assert_eq!(marked("fim da 1.1.0\n", "fim"), [("da 1.1.0", "")]);
        assert_eq!(marked("frete;", "frete é;"), [("", "é")]);
        // Spacing that changed on its own, or along with the word.
        assert_eq!(marked("a b", "a  b"), [(" ", "  ")]);
        assert_eq!(marked("a b", "a  c"), [(" b", "  c")]);
    }

    #[test]
    fn markers_are_only_the_ones_git_writes() {
        assert!(has_conflict_markers(b"a\n<<<<<<< HEAD\nx\n=======\ny\n>>>>>>> b\n"));
        assert!(!has_conflict_markers(b"Title\n=======\n>>>>>>> quoted\n"));
    }
}
