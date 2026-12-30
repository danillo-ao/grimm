//! Where things go when panes are side by side: matching lines, folds and colors.

use std::collections::HashSet;
use std::ops::Range;

use eframe::egui::Color32;
use grimm_core::contexts::merge::domain::{Chunk, ChunkKind};

use crate::tokens::*;

pub type Lines = Range<usize>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Look {
    Conflict,
    Added,
    Deleted,
    Modified,
}

impl Look {
    pub fn of(chunk: &Chunk) -> Self {
        let side = if chunk.kind == ChunkKind::Theirs { &chunk.theirs } else { &chunk.ours };
        match chunk.kind {
            ChunkKind::Conflict => Self::Conflict,
            _ if chunk.base.is_empty() => Self::Added,
            _ if side.is_empty() => Self::Deleted,
            _ => Self::Modified,
        }
    }

    pub fn fill(self) -> Color32 {
        match self {
            Self::Conflict => ALERT_FILL,
            Self::Added => ADDED_FILL,
            Self::Deleted => DELETED_FILL,
            Self::Modified => MODIFIED_FILL,
        }
    }

    pub fn edge(self) -> Color32 {
        match self {
            Self::Conflict => ALERT,
            Self::Added => ADDED,
            Self::Deleted => DELETED,
            Self::Modified => MODIFIED,
        }
    }

    /// The fill and the edge of a band. Once settled they fade, so what is left to decide stands out.
    pub fn band(self, done: bool) -> [Color32; 2] {
        let opacity = if done { SETTLED } else { 1.0 };
        [self.fill(), self.edge()].map(|color| color.gamma_multiply(opacity))
    }

    /// Added and deleted text has nothing to compare word by word.
    pub fn word(self) -> Color32 {
        if self == Self::Conflict { ALERT_WORD } else { MODIFIED_WORD }
    }
}

/// Maps a line position (fractions included) between two panes, piecewise linear along the chunks.
pub fn map_line(line: f32, pairs: impl Iterator<Item = (Lines, Lines)>, total: (usize, usize)) -> f32 {
    let (mut a0, mut b0) = (0.0, 0.0);
    let ends = pairs.flat_map(|(a, b)| [(a.start, b.start), (a.end, b.end)]).chain([total]);
    for (a1, b1) in ends.map(|(a, b)| (a as f32, b as f32)) {
        if line <= a1 {
            return if a1 == a0 { b1 } else { b0 + (line - a0) / (a1 - a0) * (b1 - b0) };
        }
        (a0, b0) = (a1, b1);
    }
    total.1 as f32
}

/// An unchanged stretch hidden in every pane.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fold {
    /// Position between chunks: 0 comes before the first one.
    pub gap: usize,
    pub hidden: [Lines; 3],
}

/// Fewer lines than this are not worth hiding.
const MIN_FOLD: usize = 4;

/// Unchanged stretches, minus `context` lines next to each chunk. Each chunk is where it is in
/// each pane.
pub fn folds(chunks: &[[Lines; 3]], total: [usize; 3], context: usize, open: &HashSet<usize>) -> Vec<Fold> {
    if chunks.is_empty() {
        return Vec::new();
    }
    let fold = |gap: usize| {
        let (before, after) = (gap.checked_sub(1).map(|i| &chunks[i]), chunks.get(gap));
        let hidden = [0, 1, 2].map(|pane| {
            let start = before.map_or(0, |c| c[pane].end + context);
            let end = after.map_or(total[pane], |c| c[pane].start.saturating_sub(context));
            start..end
        });
        // Lines typed or removed here: hiding would cover the edit.
        let edited = hidden.iter().any(|r| r.end + hidden[1].start != hidden[1].end + r.start);
        let small = hidden[1].len() < MIN_FOLD;
        (!edited && !small && !open.contains(&gap)).then_some(Fold { gap, hidden })
    };
    (0..=chunks.len()).filter_map(fold).collect()
}

#[cfg(test)]
mod tests {
    use grimm_core::contexts::merge::domain::resolution::{Position, Resolution};
    use grimm_core::contexts::merge::domain::{MergeDocument, Whitespace};

    use super::*;

    #[test]
    fn spec_0004_ca_08_lines_match_along_the_chunks() {
        let at = |line: usize| map_line(line as f32, [(2..4, 2..10)].into_iter(), (20, 26));
        assert_eq!([0, 2, 3, 4, 12, 20, 25].map(at), [0.0, 2.0, 6.0, 10.0, 18.0, 26.0, 26.0]);
    }

    #[test]
    fn spec_0007_ca_07_folding_hides_the_same_lines_in_every_pane() {
        let base: Vec<String> = (0..30).map(|i| i.to_string()).collect();
        let with = |new: &[&str]| {
            let mut lines = base.clone();
            lines.splice(10..11, new.iter().map(|&l| l.into()));
            lines
        };
        let (ours, theirs) = (with(&["X", "X2"]), with(&["Y"]));
        let texts = [&base, &ours, &theirs].map(|lines| lines.join("\n"));
        let mut r =
            Resolution::new(&MergeDocument::new(&texts[0], &texts[1], &texts[2], Whitespace::Keep), false);
        let fold = |r: &Resolution, open: &[usize]| {
            let chunks: Vec<_> = r
                .chunks()
                .iter()
                .map(|c| [c.chunk.ours.clone(), c.result.clone(), c.chunk.theirs.clone()])
                .collect();
            folds(&chunks, [31, r.lines().len(), 30], 2, &open.iter().copied().collect())
        };
        let found = fold(&r, &[]);
        assert_eq!(
            found,
            [Fold { gap: 0, hidden: [0..8, 0..8, 0..8] }, Fold { gap: 1, hidden: [14..31, 13..30, 13..30] }]
        );
        for Fold { hidden, .. } in found {
            assert_eq!(ours[hidden[0].clone()], base[hidden[1].clone()]);
        }
        let gaps = |r: &Resolution, open: &[usize]| fold(r, open).iter().map(|f| f.gap).collect::<Vec<_>>();
        assert_eq!(gaps(&r, &[0]), [1]);
        // A line typed in the result keeps that stretch open.
        r.edit(Position::default()..Position::default(), "nova\n");
        assert_eq!(gaps(&r, &[]), [1]);
    }
}
