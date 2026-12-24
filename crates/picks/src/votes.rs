//! What a vote is worth, and how many votes mean nothing.

/// One vote. It can be halved, cut in three, and so on up to six, without a rest.
pub(crate) const VOTE: i64 = 60;

/// What a vote of a channel of his is worth when it has so many videos on the page already.
pub(crate) const fn worth(used: i64) -> i64 {
    VOTE / (1 + used)
}

/// How often a channel stands beside unrelated videos: `there` of `of` times.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Background {
    pub there: u32,
    pub of: u32,
}

impl Background {
    /// The votes that a channel would get by chance. They are taken off.
    ///
    /// Each of his channels has some videos tonight, and what its vote is worth. If they led to this channel as often
    /// as unrelated videos do, at least one of them would do so with this chance. In the pick test, with eight channels
    /// and six videos each, a flat two votes for every unrelated video did nearly the same. But a flat number does not
    /// grow with what the night asks.
    pub fn by_chance(self, sources: impl Iterator<Item = (usize, i64)>) -> i64 {
        if self.there == 0 {
            return 0;
        }
        let elsewhere = 1.0 - f64::from(self.there) / f64::from(self.of);
        let votes: f64 = sources
            .map(|(videos, worth)| {
                let never = elsewhere.powi(i32::try_from(videos).unwrap_or(i32::MAX));
                (1.0 - never) * worth as f64
            })
            .sum();
        votes.round() as i64
    }
}
