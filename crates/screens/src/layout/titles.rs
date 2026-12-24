//! Titles: how they are shortened, and how they break into lines (D64).

/// Behind these marks a title mostly carries the name of the show.
const MARKS: [&str; 5] = [" | ", " - ", " – ", " — ", " ("];
/// A part with fewer words is mostly the name of a guest, and then the next part stays with it.
const SAYS: usize = 3;

/// The first part of a title, unless it says too little.
pub(crate) fn shorten(title: &str) -> &str {
    let mut from = 0;
    while let Some((at, mark)) = MARKS
        .iter()
        .filter_map(|mark| Some((from + title[from..].find(mark)?, mark)))
        .min_by_key(|(at, _)| *at)
    {
        let first = title[..at].trim();
        if first.split(' ').count() >= SAYS {
            return first;
        }
        from = at + mark.len();
    }
    title
}

/// The lines of a text, and the width of the widest.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Lines {
    pub lines: Vec<String>,
    pub width: f64,
}

/// The balanced break into `n` lines: the widest line is as narrow as it can be. Among equals the lines are most alike, so
/// that no word stands alone. Nothing when there are fewer words than lines.
pub(crate) fn lines(text: &str, n: usize, wide: impl Fn(&str) -> f64) -> Option<Lines> {
    let words: Vec<&str> = text.split(' ').collect();
    let breaks = Breaks::of(&words, wide(" "), &wide);
    let (ends, width) = breaks.best(n)?;
    let mut lines = Vec::with_capacity(n);
    let mut from = 0;
    for to in ends {
        lines.push(words[from..to].join(" "));
        from = to;
    }
    Some(Lines { lines, width })
}

/// The widths of the words of a text, so that it can be broken in several ways without measuring it again.
struct Breaks {
    /// How far each word begins from the first one.
    starts: Vec<f64>,
    gap: f64,
}

impl Breaks {
    fn of(words: &[&str], gap: f64, wide: &impl Fn(&str) -> f64) -> Self {
        let mut starts = Vec::with_capacity(words.len() + 1);
        let mut at = 0.0;
        starts.push(at);
        for word in words {
            at = at + wide(word) + gap;
            starts.push(at);
        }
        Self { starts, gap }
    }

    /// The word after the last one of each line, and the width of the widest line.
    fn best(&self, n: usize) -> Option<(Vec<usize>, f64)> {
        #[derive(Clone, Copy)]
        struct Way {
            widest: f64,
            from: usize,
            uneven: f64,
        }
        let words = self.starts.len() - 1;
        let span = |from: usize, to: usize| self.starts[to] - self.starts[from] - self.gap;
        // best[lines][words]: the best way to set so many words in so many lines.
        let mut best = vec![vec![None::<Way>; words + 1]; n + 1];
        best[0][0] = Some(Way {
            widest: 0.0,
            from: 0,
            uneven: 0.0,
        });
        for line in 1..=n {
            for to in 1..=words {
                for from in line - 1..to {
                    let Some(before) = best[line - 1][from] else {
                        continue;
                    };
                    let wide = span(from, to);
                    let (widest, uneven) = (before.widest.max(wide), before.uneven + wide * wide);
                    let better = best[line][to].is_none_or(|had| {
                        widest < had.widest - 0.01
                            || widest < had.widest + 0.01 && uneven < had.uneven
                    });
                    if better {
                        best[line][to] = Some(Way {
                            widest,
                            from,
                            uneven,
                        });
                    }
                }
            }
        }
        let width = best[n][words]?.widest;
        let (mut ends, mut to) = (vec![words; n], words);
        for line in (1..=n).rev() {
            ends[line - 1] = to;
            to = best[line][to]?.from;
        }
        Some((ends, width))
    }
}
