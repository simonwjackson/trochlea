//! What a vote is worth, and how many votes mean nothing.

/// One vote. It can be halved, cut in three, and so on up to six, without a rest.
pub(crate) const VOTE: i64 = 60;

/// How many votes a channel would get by chance.
///
/// It stood beside this share of unrelated videos. A channel of his with so many videos tonight would then lead to it
/// at least once with this chance. In the pick test, eight channels with six videos each, a flat two votes for each
/// unrelated video did nearly the same. But a flat number does not grow with what the night asks.
pub(crate) fn by_chance(share: f64, videos_of_each_source: impl Iterator<Item = usize>) -> i64 {
    let votes: f64 = videos_of_each_source
        .map(|videos| 1.0 - (1.0 - share).powi(i32::try_from(videos).unwrap_or(i32::MAX)))
        .sum();
    (votes * VOTE as f64).round() as i64
}
