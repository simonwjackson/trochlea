//! What may be offered today, and which of his channels lead to it.

use std::collections::{BTreeMap, BTreeSet};

use jiff::Timestamp;
use trochlea_core::{ChannelId, Day, Named, Playable, Reason, Trouble, Video, VideoId};
use trochlea_youtube::{CameOut, Card};

use crate::{
    past::Past,
    plan::{Seed, Source, Why, Window, hash},
    reads::Reads,
    votes::Background,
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
    pub unsure: Option<Unsure>,
}

/// The rounded age of a new video lies partly outside of the time in which it had to come out. Its page knows the
/// second. Without the page, the middle of its age decides.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Unsure {
    pub window: Window,
    pub likely: bool,
}

/// How a channel stands before any counting.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Standing {
    /// `watched` says how much he watched of it lately, see `rank`.
    Followed {
        watched: u32,
    },
    Unknown(Background),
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
    /// The new videos of followed channels, each with the time in which it had to come out.
    pub new: &'a [(&'a Card, Window)],
    /// Tonight's videos, and what stands beside each.
    pub beside: &'a [(&'a Seed, Vec<Card>)],
    pub background: &'a [Vec<ChannelId>],
}

impl Found<'_> {
    fn background(&self, channel: &ChannelId) -> Background {
        let count = |lists: usize| u32::try_from(lists).unwrap_or(u32::MAX);
        let there = self
            .background
            .iter()
            .filter(|channels| channels.contains(channel));
        Background {
            there: count(there.count()),
            of: count(self.background.len()),
        }
    }

    /// How many videos each of his channels has tonight.
    pub fn sources(&self) -> BTreeMap<Source, usize> {
        let mut videos = BTreeMap::new();
        for (seed, _) in self.beside {
            *videos.entry(seed.source.clone()).or_default() += 1;
        }
        videos
    }
}

/// Whether a video came out in this time. `None` when its rounded age cannot tell.
fn came_out_in((from, to): Window, came_out: CameOut) -> Option<bool> {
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
    for (seed, cards) in found.beside {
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
            let standing = Standing::Unknown(found.background(&video.channel.id));
            let reason = reason(seeds);
            offer(
                standing,
                Offer {
                    video: video.clone(),
                    playable: card.playable,
                    reason,
                    beside: seeds.len(),
                    unsure: None,
                },
            );
        }
    }
    let mut known = BTreeSet::new();
    for (card, window) in found.new {
        let video = &card.video;
        let Some(came_out) = card.came_out else {
            continue;
        };
        let inside = came_out_in(*window, came_out);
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
                    unsure: inside.is_none().then(|| Unsure {
                        window: *window,
                        likely: is_in(*window, middle(came_out)),
                    }),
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

fn middle(came_out: CameOut) -> Timestamp {
    let half = came_out.latest.duration_since(came_out.earliest) / 2;
    came_out
        .earliest
        .checked_add(half)
        .unwrap_or(came_out.latest)
}

/// Whether the exact time of a video lies in the time in which it had to come out.
pub(crate) fn is_in(window: Window, at: Timestamp) -> bool {
    came_out_in(window, CameOut::exactly(at)) == Some(true)
}

/// Why this video, from the videos it stands beside (D15). What he did himself says more than whom he follows, so
/// it is named when it leads there at least as often.
fn reason(seeds: &[&Seed]) -> Reason {
    let (mut videos, mut names) = (Vec::new(), BTreeMap::<&str, usize>::new());
    for seed in seeds {
        match &seed.why {
            Why::Watched { place } => videos.push((*place, *seed)),
            Why::Follows { name } => *names.entry(name).or_default() += 1,
        }
    }
    if videos.len() >= names.len() {
        videos.sort_by_key(|(place, _)| *place);
        let named = videos.into_iter().map(|(_, seed)| Named {
            id: seed.video.clone(),
            title: seed.title.clone(),
        });
        return Reason::BesideWatched {
            videos: named.collect(),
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
