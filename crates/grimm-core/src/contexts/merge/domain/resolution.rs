use std::ops::Range;

use super::{Chunk, ChunkKind, MergeDocument, Side, lines};

/// A place in the result: line, and byte inside the line.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Position {
    pub line: usize,
    pub column: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChunkState {
    pub chunk: Chunk,
    /// Where the chunk is now in the result, which starts as the base.
    pub result: Range<usize>,
    /// Sides, by `Side as usize`, that no longer wait for a decision.
    pub done: [bool; 2],
    /// Sides, by `Side as usize`, whose text was accepted into the result.
    pub taken: [bool; 2],
}

impl ChunkState {
    fn new(chunk: Chunk) -> Self {
        Self { result: chunk.base.clone(), done: undecided(chunk.kind), taken: [false; 2], chunk }
    }

    pub fn is_pending(&self) -> bool {
        self.done != DECIDED
    }

    pub fn is_touched(&self) -> bool {
        self.is_taken() || self.done != undecided(self.chunk.kind)
    }

    /// A side was accepted, so accepting the other one appends to it.
    pub fn is_taken(&self) -> bool {
        self.taken != [false; 2]
    }

    /// `side` changed something here.
    pub fn concerns(&self, side: Side) -> bool {
        self.chunk.kind != if side == Side::Ours { ChunkKind::Theirs } else { ChunkKind::Ours }
    }

    fn take(&mut self, side: Side) {
        self.taken[side as usize] = true;
        if self.chunk.kind == ChunkKind::Both {
            self.taken = [true; 2];
        }
    }

    fn settle(&mut self, side: Side, both: bool) {
        self.done[side as usize] = true;
        if both || self.chunk.kind == ChunkKind::Both {
            self.done = DECIDED;
        }
    }
}

const DECIDED: [bool; 2] = [true, true];

fn undecided(kind: ChunkKind) -> [bool; 2] {
    [kind == ChunkKind::Theirs, kind == ChunkKind::Ours]
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Decision {
    pub chunk: usize,
    pub side: Side,
}

/// Lines that took the place of others.
#[derive(Debug)]
struct Splice {
    at: usize,
    removed: Vec<String>,
    inserted: usize,
}

/// One undo step: how to leave it, and the chunks there were on the other side of it.
#[derive(Debug)]
struct Step {
    splices: Vec<Splice>,
    chunks: Vec<ChunkState>,
    /// Where the cursor goes when this step is reverted, and when it is applied again.
    caret: Option<(Position, Position)>,
}

/// The result being written: its text, what was decided about each chunk, and how to undo both.
///
/// Invariants: there is always at least one line, and the chunks are ordered, inside the text and
/// do not overlap.
#[derive(Debug)]
pub struct Resolution {
    sides: [Vec<String>; 2],
    start: Vec<String>,
    lines: Vec<String>,
    chunks: Vec<ChunkState>,
    undo: Vec<Step>,
    redo: Vec<Step>,
    /// What leaving would not lose.
    kept: (Vec<String>, Vec<bool>),
    version: u64,
}

fn owned(text: &str) -> Vec<String> {
    lines(text).into_iter().map(Into::into).collect()
}

impl Resolution {
    /// `apply_clean` starts with every change that does not conflict already accepted.
    pub fn new(document: &MergeDocument, apply_clean: bool) -> Self {
        let start = owned(&document.start);
        let mut resolution = Self {
            sides: [owned(&document.ours), owned(&document.theirs)],
            lines: start.clone(),
            start,
            chunks: document.chunks.iter().cloned().map(ChunkState::new).collect(),
            undo: Vec::new(),
            redo: Vec::new(),
            kept: Default::default(),
            version: 0,
        };
        if apply_clean {
            resolution.accept_clean(None);
        }
        resolution.kept = (resolution.lines.clone(), resolution.taken());
        resolution
    }

    pub fn lines(&self) -> &[String] {
        &self.lines
    }

    pub fn side(&self, side: Side) -> &[String] {
        &self.sides[side as usize]
    }

    pub fn chunks(&self) -> &[ChunkState] {
        &self.chunks
    }

    pub fn content(&self) -> String {
        self.lines.join("\n")
    }

    /// Grows with every change, so that what is derived from the resolution can be cached.
    pub fn version(&self) -> u64 {
        self.version
    }

    fn taken(&self) -> Vec<bool> {
        self.chunks.iter().map(ChunkState::is_taken).collect()
    }

    /// Leaving now would lose something.
    pub fn is_dirty(&self) -> bool {
        self.kept.0 != self.lines || self.kept.1 != self.taken()
    }

    /// Pending chunks that `side` (or either one) can settle without touching a conflict.
    pub fn clean(&self, side: Option<Side>) -> Vec<Decision> {
        let decision = |(chunk, c): (usize, &ChunkState)| {
            let from = match c.chunk.kind {
                _ if !c.is_pending() => return None,
                ChunkKind::Conflict => return None,
                ChunkKind::Both => side.unwrap_or(Side::Ours),
                ChunkKind::Ours => Side::Ours,
                ChunkKind::Theirs => Side::Theirs,
            };
            (side.is_none() || side == Some(from)).then_some(Decision { chunk, side: from })
        };
        self.chunks.iter().enumerate().filter_map(decision).collect()
    }

    /// A simple conflict nobody has touched yet: resolving it cannot discard anything.
    pub fn is_simple(&self, chunk: usize) -> bool {
        let c = &self.chunks[chunk];
        c.chunk.resolution.is_some()
            && c.done == [false, false]
            && self.lines[c.result.clone()] == self.start[c.chunk.base.clone()]
    }

    /// Applies each side in turn. `only` also dismisses the other side.
    pub fn accept(&mut self, picks: &[Decision], only: bool) {
        self.step(picks.is_empty(), |r, splices| r.take(picks, only, splices));
    }

    pub fn accept_clean(&mut self, side: Option<Side>) {
        self.accept(&self.clean(side), false);
    }

    /// The whole version of one side becomes the result.
    pub fn accept_file(&mut self, side: Side) {
        self.step(false, |r, splices| {
            splices.push(r.splice(0..r.lines.len(), r.sides[side as usize].clone()));
            for c in &mut r.chunks {
                c.result = c.chunk.range(side).clone();
                c.done = DECIDED;
                c.taken = [false; 2];
                c.take(side);
            }
        });
    }

    pub fn ignore(&mut self, picks: &[Decision]) {
        self.step(picks.is_empty(), |r, _| {
            for pick in picks {
                r.chunks[pick.chunk].settle(pick.side, false);
            }
        });
    }

    /// Combines the simple conflicts among `only`. Without it, in the whole file, along with every
    /// clean change.
    pub fn resolve_simple(&mut self, only: Option<&[usize]>) {
        let clean = if only.is_some() { Vec::new() } else { self.clean(None) };
        let simple = self.among(only, |r, i| r.is_simple(i));
        self.step(clean.is_empty() && simple.is_empty(), |r, splices| {
            r.take(&clean, false, splices);
            for i in simple {
                let combined = r.chunks[i].chunk.resolution.clone().unwrap_or_default();
                splices.push(r.rewrite(i, r.chunks[i].result.clone(), combined));
                (r.chunks[i].done, r.chunks[i].taken) = (DECIDED, [true; 2]);
            }
        });
    }

    /// Puts decided chunks back to how the file was opened.
    pub fn reopen(&mut self, only: Option<&[usize]>) {
        let touched = self.among(only, |r, i| r.chunks[i].is_touched());
        self.step(touched.is_empty(), |r, splices| {
            for i in touched {
                let start = r.start[r.chunks[i].chunk.base.clone()].to_vec();
                splices.push(r.rewrite(i, r.chunks[i].result.clone(), start));
                let c = &mut r.chunks[i];
                (c.done, c.taken) = (undecided(c.chunk.kind), [false; 2]);
            }
        });
    }

    /// Replaces `range` as if it was typed, and returns where the new text ends.
    pub fn edit(&mut self, range: Range<Position>, text: &str) -> Position {
        let text = text.replace("\r\n", "\n").replace('\r', "\n");
        let Range { start, end } = range;
        if start == end && text.is_empty() {
            return end;
        }
        let inserted = lines(&text);
        let last = inserted.len() - 1;
        let caret = Position {
            line: start.line + last,
            column: inserted[last].len() + if last == 0 { start.column } else { 0 },
        };
        let mut new: Vec<String> = inserted.into_iter().map(Into::into).collect();
        new[0].insert_str(0, &self.lines[start.line][..start.column]);
        new[last].push_str(&self.lines[end.line][end.column..]);

        // Typing on goes to the same undo step, one word at a time.
        let one_line = last == 0 && start.line == end.line;
        let joins = one_line
            && !text.starts_with(char::is_whitespace)
            && self.undo.last().and_then(|step| step.caret).is_some_and(|(_, after)| after == end)
            && matches!(&self.undo.last().unwrap().splices[..],
                [s] if s.at == start.line && s.removed.len() == 1 && s.inserted == 1);
        let before = self.chunks.clone();
        self.follow(start, end, last, &text);
        let splice = self.splice(start.line..end.line + 1, new);
        if joins {
            let step = self.undo.last_mut().unwrap();
            step.caret = step.caret.map(|(first, _)| (first, caret));
            self.redo.clear();
            self.version += 1;
        } else {
            self.push(Step { splices: vec![splice], chunks: before, caret: Some((end, caret)) });
        }
        caret
    }

    /// Returns where the undone text was, when the step was typed.
    pub fn undo(&mut self) -> Option<Position> {
        let step = self.undo.pop()?;
        let caret = step.caret.map(|(before, _)| before);
        let inverse = self.revert(step);
        self.redo.push(inverse);
        caret
    }

    pub fn redo(&mut self) -> Option<Position> {
        let step = self.redo.pop()?;
        let caret = step.caret.map(|(_, after)| after);
        let inverse = self.revert(step);
        self.undo.push(inverse);
        caret
    }

    fn revert(&mut self, step: Step) -> Step {
        self.version += 1;
        let undo = |s: Splice| self.splice(s.at..s.at + s.inserted, s.removed);
        let splices = step.splices.into_iter().rev().map(undo).collect();
        Step { splices, chunks: std::mem::replace(&mut self.chunks, step.chunks), caret: step.caret }
    }

    fn push(&mut self, step: Step) {
        self.undo.push(step);
        self.redo.clear();
        self.version += 1;
    }

    fn step(&mut self, nothing: bool, change: impl FnOnce(&mut Self, &mut Vec<Splice>)) {
        if nothing {
            return;
        }
        let (chunks, mut splices) = (self.chunks.clone(), Vec::new());
        change(self, &mut splices);
        self.push(Step { splices, chunks, caret: None });
    }

    fn among(&self, only: Option<&[usize]>, wanted: impl Fn(&Self, usize) -> bool) -> Vec<usize> {
        let candidates = only.map_or_else(|| (0..self.chunks.len()).collect(), <[usize]>::to_vec);
        candidates.into_iter().filter(|i| wanted(self, *i)).collect()
    }

    fn take(&mut self, picks: &[Decision], only: bool, splices: &mut Vec<Splice>) {
        for &Decision { chunk: i, side } in picks {
            let c = &self.chunks[i];
            let lines = self.sides[side as usize][c.chunk.range(side).clone()].to_vec();
            // Below what the chunk already has, instead of in its place.
            let target = if c.is_taken() { c.result.end..c.result.end } else { c.result.clone() };
            splices.push(self.rewrite(i, target, lines));
            self.chunks[i].take(side);
            self.chunks[i].settle(side, only);
        }
    }

    /// Replaces `target`, the end of chunk `i`, and shifts the chunks after it.
    fn rewrite(&mut self, i: usize, target: Range<usize>, lines: Vec<String>) -> Splice {
        let end = target.start + lines.len();
        self.chunks[i].result.end = end;
        for c in &mut self.chunks[i + 1..] {
            c.result = c.result.start - target.end + end..c.result.end - target.end + end;
        }
        self.splice(target, lines)
    }

    fn splice(&mut self, range: Range<usize>, mut new: Vec<String>) -> Splice {
        if new.is_empty() && range.len() == self.lines.len() {
            new.push(String::new());
        }
        let (at, inserted) = (range.start, new.len());
        Splice { at, inserted, removed: self.lines.splice(range, new).collect() }
    }

    /// Moves the chunks along with an edit that leaves `breaks` line breaks where `start..end` was.
    fn follow(&mut self, start: Position, end: Position, breaks: usize, text: &str) {
        let shift = |line: usize| line + breaks + start.line - end.line;
        // Whole lines were replaced: the line after them was not touched.
        let whole = end.line > start.line
            && (start.column, end.column) == (0, 0)
            && (text.is_empty() || text.ends_with('\n'));
        let after = end.line + usize::from(!whole);
        let mut floor = 0;
        for c in &mut self.chunks {
            let Range { start: mut from, end: mut to } = c.result.clone();
            if start.line < to {
                if after <= from {
                    (from, to) = (shift(from), shift(to));
                } else {
                    from = from.min(start.line);
                    to = shift(to.max(after));
                }
            }
            // An edit across two chunks belongs to the first one.
            from = from.max(floor);
            to = to.max(from);
            floor = to;
            c.result = from..to;
        }
    }
}

#[cfg(test)]
mod tests {
    use Side::{Ours, Theirs};

    use super::super::Whitespace;
    use super::*;

    fn chunk(kind: ChunkKind, base: Range<usize>, ours: Range<usize>, theirs: Range<usize>) -> Chunk {
        Chunk { kind, base, ours, theirs, resolution: None }
    }

    fn resolution(base: &str, ours: &str, theirs: &str) -> Resolution {
        Resolution::new(&MergeDocument::new(base, ours, theirs, Whitespace::Keep), false)
    }

    /// One clean change per side around a conflict.
    fn sample() -> Resolution {
        let r = resolution("a\nb\nc\nd\ne\n", "A\nA2\nb\nX\nd\ne\n", "a\nb\nY\nd\n");
        assert_eq!(
            r.chunks.iter().map(|c| c.chunk.clone()).collect::<Vec<_>>(),
            [
                chunk(ChunkKind::Ours, 0..1, 0..2, 0..1),
                chunk(ChunkKind::Conflict, 2..3, 3..4, 2..3),
                chunk(ChunkKind::Theirs, 4..5, 5..6, 4..4),
            ]
        );
        r
    }

    fn simple(combined: &[&str]) -> Resolution {
        let mut r = sample();
        r.chunks[1].chunk.resolution = Some(combined.iter().map(|&l| l.into()).collect());
        r
    }

    fn at(line: usize, column: usize) -> Position {
        Position { line, column }
    }

    impl Resolution {
        fn pick(mut self, chunk: usize, side: Side) -> Self {
            self.accept(&[Decision { chunk, side }], false);
            self
        }
        fn skip(mut self, chunk: usize, side: Side) -> Self {
            self.ignore(&[Decision { chunk, side }]);
            self
        }
        /// Text the result has inside a chunk.
        fn inside(&self, chunk: usize) -> &[String] {
            &self.lines[self.chunks[chunk].result.clone()]
        }
        fn pending(&self) -> Vec<bool> {
            self.chunks.iter().map(ChunkState::is_pending).collect()
        }
    }

    #[test]
    fn spec_0004_ca_01_accepting_a_side_replaces_the_chunk() {
        let r = sample().pick(0, Ours);
        assert_eq!(r.content(), "A\nA2\nb\nc\nd\ne\n");
        assert!(!r.chunks[0].is_pending());
        assert_eq!(r.inside(1), ["c"]);
    }

    #[test]
    fn spec_0004_ca_02_both_sides_stay_in_the_order_they_were_accepted() {
        assert_eq!(sample().pick(1, Ours).pick(1, Theirs).inside(1), ["X", "Y"]);
        assert_eq!(sample().pick(1, Theirs).pick(1, Ours).inside(1), ["Y", "X"]);
    }

    #[test]
    fn spec_0004_ca_03_ignoring_both_sides_keeps_the_base() {
        let r = sample().skip(1, Ours);
        assert!(r.chunks[1].is_pending());
        let r = r.skip(1, Theirs);
        assert!(!r.chunks[1].is_pending());
        assert_eq!(r.content(), "a\nb\nc\nd\ne\n");
        assert!(!r.is_dirty());
    }

    #[test]
    fn spec_0004_ca_04_clean_changes_never_touch_conflicts() {
        let mut r = sample();
        r.accept_clean(None);
        assert_eq!(r.content(), "A\nA2\nb\nc\nd\n");
        assert_eq!(r.pending(), [false, true, false]);
        let mut r = sample();
        r.accept_clean(Some(Ours));
        assert_eq!(r.content(), "A\nA2\nb\nc\nd\ne\n");
    }

    #[test]
    fn spec_0004_ca_05_typing_shifts_the_following_chunks() {
        let mut r = sample();
        r.edit(at(0, 1)..at(0, 1), "\nnova\noutra");
        assert_eq!((r.inside(1), r.inside(2)), (&["c".to_owned()][..], &["e".to_owned()][..]));
        // Deletes whole lines before the conflict.
        r.edit(at(0, 0)..at(4, 0), "");
        assert_eq!(r.inside(1), ["c"]);
        assert_eq!(r.pick(1, Theirs).content(), "Y\nd\ne\n");
    }

    #[test]
    fn spec_0004_ca_05_and_ca_06_any_edit_keeps_the_chunks_in_order_and_can_be_undone() {
        let mut seed = 7u64;
        let mut random = |n: usize| {
            seed = seed * 48271 % 2147483647;
            seed as usize % n
        };
        for _ in 0..500 {
            let mut r = sample();
            let (text, chunks) = (r.content(), r.chunks.clone());
            for _ in 0..6 {
                let mut place = || {
                    let line = random(r.lines.len());
                    at(line, random(r.lines[line].len() + 1))
                };
                let (a, b) = (place(), place());
                let text = ["", "x", "\n", "x\ny\n"][random(4)];
                let caret = r.edit(a.min(b)..a.max(b), text);
                assert!(caret.column <= r.lines[caret.line].len());
                let (i, side) = (random(3), if random(2) == 0 { Ours } else { Theirs });
                if !r.chunks[i].done[side as usize] {
                    r = r.pick(i, side);
                }
                let mut floor = 0;
                for c in &r.chunks {
                    assert!(c.result.start >= floor && c.result.end >= c.result.start);
                    floor = c.result.end;
                }
                assert!(floor <= r.lines.len() && !r.lines.is_empty());
            }
            let after = (r.content(), r.chunks.clone());
            while !r.undo.is_empty() {
                r.undo();
            }
            assert_eq!((r.content(), &r.chunks), (text, &chunks));
            while !r.redo.is_empty() {
                r.redo();
            }
            assert_eq!((r.content(), r.chunks), after);
        }
    }

    #[test]
    fn spec_0004_ca_06_undo_restores_the_text_and_the_chunk() {
        let mut r = sample().pick(1, Ours).skip(1, Theirs);
        r.undo();
        assert_eq!(r.chunks[1].done, [true, false]);
        r.undo();
        assert_eq!((r.content(), &r.chunks), (sample().content(), &sample().chunks));
        r.redo();
        assert_eq!(r.inside(1), ["X"]);
        assert_eq!(r.chunks[1].done, [true, false]);
    }

    #[test]
    fn spec_0008_ca_03_typing_is_undone_word_by_word() {
        let mut r = resolution("", "", "");
        let mut caret = at(0, 0);
        for key in ["o", "l", "á", " ", "v", "o", "c", "ê"] {
            caret = r.edit(caret..caret, key);
        }
        assert_eq!((r.content().as_str(), caret), ("olá você", at(0, 10)));
        // Erasing what was just typed belongs to the same word.
        assert_eq!(r.edit(at(0, 8)..caret, ""), at(0, 8));
        assert_eq!(r.content(), "olá voc");
        assert_eq!(r.undo(), Some(at(0, 4)));
        assert_eq!(r.content(), "olá");
        assert_eq!(r.undo(), Some(at(0, 0)));
        assert_eq!(r.content(), "");
        r.redo();
        assert_eq!(r.content(), "olá");
        r.edit(at(0, 4)..at(0, 4), "\r\nfim");
        assert_eq!(r.content(), "olá\nfim");
        assert_eq!(r.redo(), None);
    }

    #[test]
    fn spec_0004_ca_07_inserting_and_deleting_at_the_ends_of_the_file() {
        for (base, ours) in
            [("a", "a\nb"), ("a\nb", "a"), ("a\n", "z\na\n"), ("z\na\n", "a\n"), ("", "a\n"), ("a\n", "")]
        {
            assert_eq!(resolution(base, ours, base).pick(0, Ours).content(), ours, "{base:?}");
        }
    }

    #[test]
    fn emptying_the_result_leaves_one_empty_line() {
        let mut r = resolution("a\nb", "b", "a\nb");
        r.edit(at(0, 1)..at(1, 1), "");
        let r = r.pick(0, Ours);
        assert_eq!(r.lines, [""]);
    }

    #[test]
    fn accepting_the_file_of_one_side_resolves_everything() {
        let mut r = sample();
        r.accept_file(Theirs);
        assert_eq!(r.content(), "a\nb\nY\nd\n");
        assert_eq!(r.pending(), [false; 3]);
        assert_eq!(r.inside(1), ["Y"]);
        r.undo();
        assert_eq!(r.content(), sample().content());
    }

    #[test]
    fn spec_0007_ca_03_resolving_simple_conflicts_applies_the_clean_changes_too() {
        let mut r = simple(&["XY"]);
        r.resolve_simple(None);
        assert_eq!(r.content(), "A\nA2\nb\nXY\nd\n");
        assert_eq!(r.pending(), [false; 3]);
        r.undo();
        assert_eq!(r.content(), "a\nb\nc\nd\ne\n");
        assert_eq!(r.pending(), [true; 3]);
    }

    #[test]
    fn spec_0007_ca_03_hard_decided_or_edited_conflicts_are_left_alone() {
        let mut hard = sample();
        hard.resolve_simple(None);
        assert_eq!((hard.inside(1), hard.chunks[1].is_pending()), (&["c".to_owned()][..], true));

        let mut half = simple(&["XY"]).skip(1, Ours);
        half.resolve_simple(None);
        assert_eq!(half.inside(1), ["c"]);

        let mut typed = simple(&["XY"]);
        typed.edit(at(2, 0)..at(2, 0), "minha ");
        typed.resolve_simple(Some(&[0, 1, 2]));
        assert_eq!(typed.content(), "a\nb\nminha c\nd\ne\n");
    }

    #[test]
    fn spec_0007_ca_03_a_combination_may_be_empty() {
        let mut r = simple(&[]);
        r.resolve_simple(Some(&[1]));
        assert_eq!(r.content(), "a\nb\nd\ne\n");
        assert!(!r.chunks[1].is_pending());
    }

    #[test]
    fn spec_0007_ca_04_keeping_only_one_side_dismisses_the_other() {
        let mut r = sample();
        r.accept(&[Decision { chunk: 1, side: Theirs }], true);
        assert_eq!(r.inside(1), ["Y"]);
        assert!(!r.chunks[1].is_pending());
    }

    #[test]
    fn spec_0007_ca_05_reopening_only_affects_the_chosen_changes() {
        let mut r = sample().pick(0, Ours).pick(1, Ours).pick(1, Theirs).skip(2, Theirs);
        r.reopen(Some(&[1]));
        assert_eq!(r.content(), "A\nA2\nb\nc\nd\ne\n");
        assert_eq!(r.pending(), [false, true, false]);
        r.reopen(None);
        assert_eq!((r.content(), &r.chunks), (sample().content(), &sample().chunks));
    }

    #[test]
    fn opening_with_the_clean_changes_applied_is_not_dirty() {
        let doc = MergeDocument::new("a\nb\nc\n", "A\nb\nc\n", "a\nb\nC\n", Whitespace::Keep);
        let mut r = Resolution::new(&doc, true);
        assert_eq!((r.content().as_str(), r.is_dirty()), ("A\nb\nC\n", false));
        r.edit(at(1, 0)..at(1, 0), "x");
        assert!(r.is_dirty());
        r.undo();
        assert!(!r.is_dirty());
    }

    #[test]
    fn spec_0024_ca_01_each_side_knows_if_it_was_accepted() {
        let taken = |r: &Resolution| r.chunks.iter().map(|c| c.taken).collect::<Vec<_>>();
        let (none, ours, theirs, both) = ([false; 2], [true, false], [false, true], [true; 2]);
        assert_eq!(taken(&sample().skip(1, Ours).pick(1, Theirs)), [none, theirs, none]);
        assert_eq!(taken(&sample().pick(1, Ours).pick(1, Theirs)), [none, both, none]);

        let mut r = sample();
        r.accept(&[Decision { chunk: 1, side: Ours }], true);
        assert_eq!(taken(&r), [none, ours, none]);
        r.accept_file(Theirs);
        assert_eq!(taken(&r), [theirs; 3]);
        r.reopen(None);
        assert_eq!(taken(&r), [none; 3]);

        let mut r = simple(&["XY"]);
        r.resolve_simple(Some(&[1]));
        assert_eq!(taken(&r), [none, both, none]);

        // The same change on both sides: accepting one accepts the other.
        assert_eq!(taken(&resolution("a\n", "b\n", "b\n").pick(0, Ours)), [both]);
    }
}
