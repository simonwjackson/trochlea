//! Which channel is the strongest, by counting.
//!
//! Each of his channels that leads to another one gives it a vote. Once a channel of his has a video on the page, its
//! next vote counts half, then a third. So a subject he watches a lot of comes first, and does not take the whole
//! page. What YouTube also places beside unrelated videos would get votes from anybody, so those are taken off.

use std::{cmp::Reverse, collections::BTreeMap};

use crate::{
    plan::{Source, hash},
    pool::{Group, Offer, Standing},
    votes::{VOTE, worth},
};

/// Following a channel gives its new video a head start (D11): more than one vote, and less than two. So it beats a
/// chance find, and not what two of his channels lead to.
const FOLLOWED: i64 = 90;

#[derive(Debug)]
pub(crate) struct Ranking {
    groups: Vec<Group>,
    /// Channels that had their one place, with what they have left (D11). Endless mode comes back to them.
    later: Vec<Group>,
    /// All of his channels that the night asked about, with the number of their videos.
    sources: BTreeMap<Source, usize>,
    /// How many videos on the page each of them led to.
    used: BTreeMap<Source, i64>,
}

impl Ranking {
    pub const fn new(groups: Vec<Group>, sources: BTreeMap<Source, usize>) -> Self {
        Self {
            groups,
            sources,
            later: Vec::new(),
            used: BTreeMap::new(),
        }
    }

    pub fn has_unknown(&self) -> bool {
        self.groups
            .iter()
            .any(|group| matches!(group.standing, Standing::Unknown(_)))
    }

    fn worth(&self, source: &Source) -> i64 {
        worth(self.used.get(source).copied().unwrap_or_default())
    }

    fn strength(&self, group: &Group) -> i64 {
        let own = Source::Channel(group.channel.clone());
        let follows = matches!(group.standing, Standing::Followed { .. });
        let votes: i64 = group
            .sources
            .iter()
            // YouTube places a channel's own videos beside each other. Following it counts already.
            .filter(|source| !(follows && **source == own))
            .map(|source| self.worth(source))
            .sum();
        votes
            + match group.standing {
                Standing::Followed { watched } => FOLLOWED + VOTE * i64::from(watched),
                Standing::Unknown(background) => {
                    let sources = self.sources.iter();
                    -background
                        .by_chance(sources.map(|(source, videos)| (*videos, self.worth(source))))
                }
            }
    }

    /// The strongest channel's first choice.
    pub fn strongest(&self, only_unknown: bool) -> Option<Strongest> {
        self.groups
            .iter()
            .enumerate()
            .filter(|(_, group)| !only_unknown || matches!(group.standing, Standing::Unknown(_)))
            .filter_map(|(place, group)| Some((place, group, group.offers.first()?)))
            // The hash of the id decides between equals: by chance, but always the same.
            .max_by_key(|(_, group, offer)| {
                (
                    self.strength(group),
                    offer.beside,
                    Reverse(hash(offer.video.id.as_str())),
                )
            })
            .map(|(place, group, offer)| Strongest {
                place,
                strength: self.strength(group),
                standing: group.standing,
                offer: offer.clone(),
            })
    }

    /// It has its place on the page.
    pub fn take(&mut self, place: usize) {
        let mut group = self.groups.swap_remove(place);
        for source in &group.sources {
            *self.used.entry(source.clone()).or_default() += 1;
        }
        group.offers.remove(0);
        if !group.offers.is_empty() {
            self.later.push(group);
        }
    }

    /// It does not play. The channel's next one takes its chance.
    pub fn leave_out(&mut self, place: usize) {
        self.groups[place].offers.remove(0);
        if self.groups[place].offers.is_empty() {
            self.groups.swap_remove(place);
        }
    }

    /// Every channel had its turn, and those with more to offer come again. False when nothing is left.
    pub fn again(&mut self) -> bool {
        self.groups.append(&mut self.later);
        !self.groups.is_empty()
    }
}

#[derive(Clone, Debug)]
pub(crate) struct Strongest {
    pub place: usize,
    pub strength: i64,
    pub standing: Standing,
    pub offer: Offer,
}

#[cfg(test)]
#[path = "rank_tests.rs"]
mod tests;
