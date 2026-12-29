use super::Commit;

/// A commit and the lines around it (SPEC-0011). Lanes are the columns of the drawing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GraphRow {
    pub commit: Commit,
    pub lane: usize,
    /// Lanes that arrive at the commit from its children.
    pub above: Vec<usize>,
    /// Lanes that leave for its parents, in their order.
    pub below: Vec<usize>,
    /// Lanes that pass by. One of them may also be in `below`, when a parent was already expected there.
    pub through: Vec<usize>,
}

impl GraphRow {
    /// How many lanes the row takes.
    pub fn width(&self) -> usize {
        let lanes = self.above.iter().chain(&self.below).chain(&self.through);
        lanes.fold(self.lane, |most, lane| most.max(*lane)) + 1
    }
}

/// `commits` must bring every child before its parents.
pub fn graph(commits: Vec<Commit>) -> Vec<GraphRow> {
    // The parent each lane is on its way to.
    let mut lanes: Vec<Option<String>> = Vec::new();
    let free = |lanes: &mut Vec<Option<String>>| {
        lanes.iter().position(Option::is_none).unwrap_or_else(|| {
            lanes.push(None);
            lanes.len() - 1
        })
    };
    let row = |commit: Commit| {
        let above: Vec<_> =
            (0..lanes.len()).filter(|lane| lanes[*lane].as_ref() == Some(&commit.hash)).collect();
        let lane = above.first().copied().unwrap_or_else(|| free(&mut lanes));
        let passes = |other: &usize| lanes[*other].is_some() && !above.contains(other);
        let through = (0..lanes.len()).filter(passes).collect();
        let mut below = Vec::new();
        for (index, parent) in commit.parents.iter().enumerate() {
            let expected = lanes.iter().position(|awaited| awaited.as_ref() == Some(parent));
            let to = if index == 0 { lane } else { expected.unwrap_or_else(|| free(&mut lanes)) };
            lanes[to] = Some(parent.clone());
            below.push(to);
        }
        // Only now, or a line that arrives here and another that leaves would look like the same one.
        for lane in above.iter().filter(|lane| !below.contains(lane)) {
            lanes[*lane] = None;
        }
        GraphRow { commit, lane, above, below, through }
    };
    commits.into_iter().map(row).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rows(commits: &[(&str, &[&str])]) -> Vec<GraphRow> {
        let commit = |(hash, parents): &(&str, &[&str])| Commit {
            hash: (*hash).into(),
            parents: parents.iter().map(|p| (*p).into()).collect(),
            author: String::new(),
            date: 0,
            refs: Vec::new(),
            subject: String::new(),
        };
        graph(commits.iter().map(commit).collect())
    }

    #[test]
    fn spec_0011_ca_02_a_merge_opens_a_lane_that_ends_where_the_branch_was_born() {
        let rows = rows(&[("m", &["b", "f"]), ("f", &["a"]), ("b", &["a"]), ("a", &[])]);
        let [m, f, b, a] = rows.as_slice() else { panic!() };
        assert_eq!((m.lane, &m.above[..], &m.below[..]), (0, &[][..], &[0, 1][..]));
        assert_eq!((f.lane, &f.above[..], &f.through[..]), (1, &[1][..], &[0][..]));
        assert_eq!((b.lane, &b.through[..]), (0, &[1][..]));
        assert_eq!((a.lane, &a.above[..], &a.below[..], a.width()), (0, &[0, 1][..], &[][..], 2));
    }

    #[test]
    fn spec_0011_ca_02_a_merge_joins_the_lane_that_already_leads_to_its_parent() {
        // `x` is a branch over `f`, and `m` merges `f` too.
        let rows = rows(&[("x", &["f"]), ("m", &["b", "f"]), ("b", &["a"]), ("f", &["a"]), ("a", &[])]);
        assert_eq!((rows[1].lane, &rows[1].below[..], &rows[1].through[..]), (1, &[1, 0][..], &[0][..]));
        // `y` was born at the merge `m`, and does not go on as the line of `f`.
        let rows = self::rows(&[("n", &["m"]), ("y", &["m"]), ("m", &["b", "f"]), ("f", &["b"]), ("b", &[])]);
        assert_eq!((&rows[2].above[..], &rows[2].below[..]), (&[0, 1][..], &[0, 2][..]));
        // Unrelated histories use the lanes that are free again.
        let rows = self::rows(&[("a", &[]), ("b", &[])]);
        assert_eq!((rows[0].lane, rows[1].lane), (0, 0));
    }
}
