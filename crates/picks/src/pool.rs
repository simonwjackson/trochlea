//! What may be offered today, and which of his channels lead to it.

use std::collections::{BTreeMap, BTreeSet};

use jiff::Timestamp;
use trochlea_core::{ChannelId, Day, Playable, Reason, Trouble, Video, VideoId};
use trochlea_youtube::{CameOut, Card};

use crate::{
    past::Past,
    plan::{Seed, Source, Why, hash},
    reads::Reads,
    votes::by_chance,
};

/// Shorter videos of unknown channels are never picked (D15).
const SHORTEST: u32 = 180;

/// A video that may be offered.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Offer {
    pub video: Video,
    pub playable: Playable,
    pub reason: Reason,
    /// How many of tonight's videos it stands beside.
    pub beside: usize,
    /// A rounded age lies partly outside of the time in which it had to come out. Its page knows better.
    pub unsure: bool,
}

/// How a channel stands before any counting.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Standing {
    /// `watched` says how much he watched of it lately, see `rank`.
    Followed { watched: u32 },
    /// `by_chance` is what it would get from anybody, see `votes`.
    Unknown { by_chance: i64 },
}

/// A channel with something to offer today.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Group {
    pub channel: ChannelId,
    pub standing: Standing,
    /// Which of his channels lead to this one.
    pub sources: BTreeSet<Source>,
    /// The first choice first. Never empty.
    pub offers: Vec<Offer>,
}

/// What an unknown video must be, whoever leads to it (D15). The day of the week comes on top.
pub(crate) fn suits(video: &Video, playable: Playable, reads: &Reads) -> bool {
    let long_enough = video.seconds.is_some_and(|seconds| seconds >= SHORTEST);
    playable != Playable::No && !video.was_live && long_enough && reads.can_read(&video.title)
}

/// Everything that is known before the choice.
#[derive(Debug)]
pub(crate) struct Found<'a> {
    pub day: Day,
    pub reads: &'a Reads,
    pub followed: &'a BTreeMap<ChannelId, Standing>,
    /// The new videos of followed channels, and the time in which they had to come out.
    pub new: &'a [Card],
    pub window: (Timestamp, Timestamp),
    /// Tonight's videos, and what stands beside each.
    pub beside: &'a [(&'a Seed, Vec<Card>)],
    pub background: &'a [Vec<ChannelId>],
}

impl Found<'_> {
    /// Beside how many of the unrelated videos this channel stands, from 0 to 1.
    fn background_share(&self, channel: &ChannelId) -> f64 {
        let there = self
            .background
            .iter()
            .filter(|channels| channels.contains(channel))
            .count();
        there as f64 / self.background.len().max(1) as f64
    }
}

/// Whether a video came out in this time. `None` when its rounded age cannot tell.
fn came_out_in((from, to): (Timestamp, Timestamp), came_out: CameOut) -> Option<bool> {
    let inside = |at: Timestamp| from <= at && at < to;
    match (inside(came_out.earliest), inside(came_out.latest)) {
        (true, true) => Some(true),
        _ if came_out.latest < from || to <= came_out.earliest => Some(false),
        _ => None,
    }
}

/// All channels with an offer for today.
pub(crate) fn groups(found: &Found, past: &impl Past) -> Result<Vec<Group>, Trouble> {
    let (mut sources, mut led) = (
        BTreeMap::<&ChannelId, BTreeSet<Source>>::new(),
        BTreeMap::<&VideoId, (&Card, Vec<&Seed>)>::new(),
    );
    let mut videos_of = BTreeMap::<&Source, usize>::new();
    for (seed, cards) in found.beside {
        *videos_of.entry(&seed.source).or_default() += 1;
        for card in cards {
            let channel = &card.video.channel.id;
            // A live stream or a very short video says little about its channel, so it does not count for it.
            if !found.followed.contains_key(channel)
                && !suits(&card.video, card.playable, found.reads)
            {
                continue;
            }
            sources
                .entry(channel)
                .or_default()
                .insert(seed.source.clone());
            let seeds = &mut led.entry(&card.video.id).or_insert((card, Vec::new())).1;
            if !seeds.contains(seed) {
                seeds.push(seed);
            }
        }
    }
    let allowed = |video: &Video| {
        Ok::<_, Trouble>(
            !past.is_done_with(&video.id)? && !past.is_refused(&video.id, &video.channel.id)?,
        )
    };

    let mut groups = BTreeMap::<ChannelId, Group>::new();
    let mut offer = |standing: Standing, offer: Offer| {
        let channel = offer.video.channel.id.clone();
        let sources = sources.get(&channel).cloned().unwrap_or_default();
        let group = groups.entry(channel.clone()).or_insert_with(|| Group {
            channel,
            standing,
            sources,
            offers: Vec::new(),
        });
        group.offers.push(offer);
    };
    for (card, seeds) in led.values() {
        let video = &card.video;
        if !found.followed.contains_key(&video.channel.id)
            && found.day.may_offer(&video.id)
            && allowed(video)?
        {
            let standing = Standing::Unknown {
                by_chance: by_chance(
                    found.background_share(&video.channel.id),
                    videos_of.values().copied(),
                ),
            };
            let reason = reason(seeds);
            offer(
                standing,
                Offer {
                    video: video.clone(),
                    playable: card.playable,
                    reason,
                    beside: seeds.len(),
                    unsure: false,
                },
            );
        }
    }
    let mut known = BTreeSet::new();
    for card in found.new {
        let video = &card.video;
        let inside = card
            .came_out
            .map_or(Some(false), |came_out| came_out_in(found.window, came_out));
        let Some(standing) = found.followed.get(&video.channel.id) else {
            continue;
        };
        if inside != Some(false)
            && card.playable != Playable::No
            && known.insert(&video.id)
            && allowed(video)?
        {
            let beside = led.get(&video.id).map_or(0, |(_, seeds)| seeds.len());
            offer(
                *standing,
                Offer {
                    video: video.clone(),
                    playable: card.playable,
                    reason: Reason::NewFromFollowed,
                    beside,
                    unsure: inside.is_none(),
                },
            );
        }
    }
    let mut groups: Vec<Group> = groups.into_values().collect();
    for group in &mut groups {
        group.offers.sort_by_cached_key(|offer| {
            (
                std::cmp::Reverse(offer.beside),
                hash(offer.video.id.as_str()),
            )
        });
    }
    Ok(groups)
}

/// Whether the exact time of a video lies in the time in which it had to come out.
pub(crate) fn is_in(window: (Timestamp, Timestamp), at: Timestamp) -> bool {
    came_out_in(window, CameOut::exactly(at)) == Some(true)
}

/// Why this video, from the videos it stands beside (D15). What he did himself says more than whom he follows, so
/// it is named when it leads there at least as often.
fn reason(seeds: &[&Seed]) -> Reason {
    let (mut titles, mut names) = (Vec::new(), BTreeMap::<&str, usize>::new());
    for seed in seeds {
        match &seed.why {
            Why::Watched { place } => titles.push((*place, seed.title.clone())),
            Why::Follows { name } => *names.entry(name).or_default() += 1,
        }
    }
    if titles.len() >= names.len() {
        titles.sort();
        return Reason::BesideWatched {
            titles: titles.into_iter().map(|(_, title)| title).collect(),
        };
    }
    let mut channels: Vec<_> = names.into_iter().collect();
    channels.sort_by_key(|(name, count)| (std::cmp::Reverse(*count), *name));
    Reason::BesideFollowed {
        channels: channels
            .into_iter()
            .map(|(name, _)| name.to_owned())
            .collect(),
    }
}

#[cfg(test)]
#[path = "pool_tests.rs"]
mod tests;
