//! Which rows a page can have, and how many videos stand left of the cut in each.

/// Room for all rows. A page has at most six, one sheet of a list twelve.
pub(crate) const MOST_ROWS: usize = 12;
/// Room for the upright edges on one side of a row.
pub(crate) const MOST_WALLS: usize = 12;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Row {
    /// Its first video.
    pub from: usize,
    pub n: usize,
    /// How many stand left of the cut.
    pub k: usize,
}

impl Row {
    pub fn videos(&self) -> std::ops::Range<usize> {
        self.from..self.from + self.n
    }
}

/// A row never holds fewer videos than the row above it, except the last.
pub(crate) fn patterns(videos: usize, most: usize) -> Vec<Vec<Row>> {
    fn go(
        videos: usize,
        left: usize,
        low: usize,
        most: usize,
        rows: &mut Vec<Row>,
        found: &mut Vec<Vec<Row>>,
    ) {
        if left == 0 {
            found.push(rows.clone());
            return;
        }
        for n in low.min(left)..=most.min(left) {
            if (n < 2 && videos > 1) || (n < low && n != left) {
                continue;
            }
            for k in 1..n.max(2) {
                let from = videos - left;
                rows.push(Row { from, n, k });
                go(videos, left - n, n, most, rows, found);
                rows.pop();
            }
        }
    }
    let mut found = Vec::new();
    go(videos, videos, 2, most, &mut Vec::new(), &mut found);
    found
}

/// Under a first video that stands alone each picture gets at least this much width, so a phone has pairs, and one row of
/// three at the end when the number is odd. Two in a row leave room for a face and for a whole title.
const LEAST: f64 = 170.0;

/// The same under a first video that stands alone.
pub(crate) fn under(others: usize, width: f64) -> Vec<Vec<Row>> {
    let first = Row {
        from: 0,
        n: 1,
        k: 1,
    };
    if others == 0 {
        // Nothing to part, so no cut.
        return vec![vec![first]];
    }
    let widest = ((width / LEAST) as usize).max(2);
    let counts = if widest > 2 && others > 1 {
        let mut all = Vec::new();
        counts(others, 2, widest, &mut Vec::new(), &mut all);
        all
    } else if others < 2 {
        vec![vec![others]]
    } else {
        let odd = others % 2;
        let mut pairs = vec![2; (others - 3 * odd) / 2];
        pairs.extend((odd == 1).then_some(3));
        vec![pairs]
    };
    let mut found = Vec::new();
    for list in counts {
        let mut all = vec![vec![first]];
        let mut from = 1;
        for n in list {
            let longer = |rows: Vec<Row>| {
                (1..=(n.max(2) - 1)).map(move |k| {
                    let mut rows = rows.clone();
                    rows.push(Row { from, n, k });
                    rows
                })
            };
            all = all.into_iter().flat_map(longer).collect();
            from += n;
        }
        found.extend(all);
    }
    found
}

fn counts(left: usize, low: usize, most: usize, list: &mut Vec<usize>, all: &mut Vec<Vec<usize>>) {
    if left == 0 {
        all.push(list.clone());
        return;
    }
    for n in low..=most.min(left) {
        list.push(n);
        counts(left - n, n, most, list, all);
        list.pop();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sizes(rows: &[Row]) -> Vec<usize> {
        rows.iter().map(|row| row.n).collect()
    }

    #[test]
    fn rows_grow_downwards_and_hold_everybody() {
        let all = patterns(12, 6);
        assert!(all.iter().all(
            |rows| rows.iter().map(|row| row.n).sum::<usize>() == 12 && rows.len() <= MOST_ROWS
        ));
        assert!(all.iter().all(|rows| {
            rows.windows(2)
                .rev()
                .skip(1)
                .all(|pair| pair[0].n <= pair[1].n)
        }));
        assert!(all.iter().flatten().all(|row| 0 < row.k && row.k < row.n));
        assert_eq!(
            patterns(1, 4),
            [vec![Row {
                from: 0,
                n: 1,
                k: 1
            }]]
        );
    }

    #[test]
    fn a_phone_has_pairs_and_one_row_of_three() {
        let phone = under(11, 450.0);
        assert!(phone.iter().all(|rows| sizes(rows) == [1, 2, 2, 2, 2, 3]));
        assert_eq!(phone.len(), 2, "the row of three can be parted in two ways");
        assert!(
            under(11, 820.0)
                .iter()
                .any(|rows| sizes(rows) == [1, 3, 4, 4])
        );
    }
}
