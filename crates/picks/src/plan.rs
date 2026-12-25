//! What one night asks about.
//!
//! The feed of every followed channel is asked every night, so that a new video has its one chance the next morning
//! (D30), and so is the feed of its streams, see [`crate::streams`]. Feeds are small and come from a server of their own,
//! so they have a limit of their own: [`FEEDS`] channels.
//!
//! Everything else together has fewer than 150 requests. An import can bring years of history, so the nights take
//! turns. Whose turn it is follows from the date alone, and nothing has to be remembered:
//!
//! - **What he watched lately** is there every night: the last [`LATEST`] channels he watched something of.
//! - **The channels he follows** come round, [`FOLLOWED`] each night, each with its newest videos.
//! - **What he watched earlier** comes round in at most [`MONTH`] nights, one channel after the other.
//!
//! Each channel gives one video first. When places are left, it gives its next one, up to [`DEEP`]. Somebody who follows
//! one channel has few videos to start from even then, so they go on until the night asks about [`ENOUGH`].

use std::collections::{BTreeMap, BTreeSet};

use jiff::{ToSpan, civil::date, tz::TimeZone};
use sha2::{Digest, Sha256};
use trochlea_core::{Channel, ChannelId, Day, VideoId, day::FIRST_HOUR};

use crate::past::Watched;

/// How many followed channels are asked for their feed. More than this take turns, as before.
pub(crate) const FEEDS: usize = 300;
/// All other requests of a night together, whatever happens.
pub(crate) const REQUESTS: u32 = 149;
/// How many channels are asked for a list, in turns, when the feeds do not answer.
pub(crate) const LISTS: usize = 36;
/// How many channels are asked for a list of their streams, in turns, when the feeds of streams do not answer.
pub(crate) const LISTS_WITHOUT_SIGNAL: usize = 8;
/// What the neutral searches take: eight, and what stands beside the first video of each.
pub(crate) const NEUTRAL_REQUESTS: u32 = 16;
/// How many videos the night asks for what stands beside them.
pub(crate) const BESIDE: usize = 68;
/// Requests kept back for the pages of the picks, to see whether they play: twelve, and some that do not.
pub(crate) const CHECKS: u32 = 19;

const LATEST: usize = 16;
const FOLLOWED: usize = 20;
/// In how many nights everything has had its turn.
const MONTH: usize = 28;
const DEEP: usize = 5;
/// So many videos to start from give a page of twelve. Five of one channel lead to 40 others, and only a seventh of what
/// they offer belongs to the day (D30): six picks on average, on a real night.
pub(crate) const ENOUGH: usize = 40;

/// How much of his history the plan needs at most: every place of a month, and more than one video for some.
pub(crate) const HISTORY: u32 = 4000;

/// A stable place for an id, without an order that favours anybody.
pub(crate) fn hash(id: &str) -> [u8; 32] {
    Sha256::digest(id.as_bytes()).into()
}

/// The number of a day. It grows by one every day.
pub(crate) fn number(day: Day) -> usize {
    let days = date(2026, 1, 1)
        .until(day.date())
        .map(|span| span.get_days())
        .unwrap_or_default();
    usize::try_from(days.rem_euclid(i32::from(i16::MAX))).unwrap_or_default()
}

/// A span of time. The end does not belong to it.
pub(crate) type Window = (jiff::Timestamp, jiff::Timestamp);

/// The followed channels whose turn it is, and since how many days they were not asked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Turn {
    pub channels: Vec<Channel>,
    pub days: usize,
    /// How many channels he follows, whoever's turn it is.
    pub all: usize,
}

impl Turn {
    /// The group of a channel follows from its own id, so following somebody new moves nobody else.
    pub fn of(followed: &[Channel], at_most: usize, day: Day) -> Self {
        let group = |channel: &Channel, days: usize| {
            let start = hash(channel.id.as_str());
            usize::from(u16::from_be_bytes([start[0], start[1]])) % days
        };
        let days = (followed.len().div_ceil(at_most).max(1)..)
            .find(|days| {
                let mut sizes = vec![0_usize; *days];
                followed
                    .iter()
                    .for_each(|channel| sizes[group(channel, *days)] += 1);
                sizes.into_iter().all(|size| size <= at_most)
            })
            .unwrap_or(1);
        let mut channels: Vec<Channel> = followed
            .iter()
            .filter(|channel| group(channel, days) == number(day) % days)
            .cloned()
            .collect();
        channels.sort_by_key(|channel| hash(channel.id.as_str()));
        Self {
            channels,
            days,
            all: followed.len(),
        }
    }

    /// The span in which a video came out that gets its one chance today (D30): from the morning on which its channel
    /// was asked before, to this morning. No moment belongs to two days, and none to no day.
    pub fn window(&self, day: Day, zone: &TimeZone) -> Option<Window> {
        let morning = |date: jiff::civil::Date| {
            Some(
                date.at(FIRST_HOUR, 0, 0, 0)
                    .to_zoned_datetime(zone.clone())
                    .ok()?
                    .timestamp(),
            )
        };
        let days = i64::try_from(self.days).ok()?;
        Some((
            morning(day.date().checked_sub(days.days()).ok()?)?,
            morning(day.date())?,
        ))
    }
}

/// Whose video it is. Votes are counted by this, so that one channel has one vote however much he watched of it.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) enum Source {
    Channel(ChannelId),
    /// An export did not say whose video it was.
    Video(VideoId),
}

impl Source {
    fn as_str(&self) -> &str {
        match self {
            Self::Channel(id) => id.as_str(),
            Self::Video(id) => id.as_str(),
        }
    }
}

/// A video that the night starts from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Seed {
    pub video: VideoId,
    pub title: String,
    pub source: Source,
    pub why: Why,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Why {
    Follows {
        name: String,
    },
    /// Its place in his history: 0 is the latest.
    Watched {
        place: usize,
    },
}

/// The videos of one channel, the first choice first.
type Seeds = Vec<Seed>;

fn seed_of(watched: &Watched, place: usize) -> Seed {
    let source = match &watched.channel {
        Some(channel) => Source::Channel(channel.id.clone()),
        None => Source::Video(watched.id.clone()),
    };
    Seed {
        video: watched.id.clone(),
        title: watched.title.clone(),
        source,
        why: Why::Watched { place },
    }
}

/// One part of a list that comes round in as many nights as it has parts of this size.
fn part_of<T: Clone>(all: &[T], size: usize, night: usize) -> Vec<T> {
    if size == 0 {
        return Vec::new();
    }
    let nights = all.len().div_ceil(size).max(1);
    all.iter()
        .skip(night % nights)
        .step_by(nights)
        .cloned()
        .collect()
}

/// The videos to start from tonight, at most `places`, the most important first.
///
/// `newest` are the followed channels of this night, each with its newest videos.
pub(crate) fn seeds(
    watched: &[Watched],
    newest: &[(Channel, Vec<(VideoId, String)>)],
    turn: &Turn,
    places: usize,
    day: Day,
) -> Vec<Seed> {
    // His history as channels, the latest first.
    let (mut channels, mut at) = (Vec::<Seeds>::new(), BTreeMap::new());
    for (place, video) in watched.iter().enumerate() {
        let seed = seed_of(video, place);
        let index = *at.entry(seed.source.clone()).or_insert(channels.len());
        if index == channels.len() {
            channels.push(Vec::new());
        }
        channels[index].push(seed);
    }
    let mut earlier = channels.split_off(channels.len().min(LATEST));
    let latest = channels;

    let followed: Vec<Seeds> = newest
        .iter()
        .filter(|(_, videos)| !videos.is_empty())
        .map(|(channel, videos)| {
            let seed = |(video, title): &(VideoId, String)| Seed {
                video: video.clone(),
                title: title.clone(),
                source: Source::Channel(channel.id.clone()),
                why: Why::Follows {
                    name: channel.name.clone(),
                },
            };
            videos.iter().map(seed).collect()
        })
        .collect();
    let followed = part_of(&followed, FOLLOWED, number(day) / turn.days);

    // Counted without tonight's group, whose size differs from night to night: the round of what he watched earlier
    // must be equally long every night, or somebody is left out.
    let left = places.saturating_sub(latest.len() + turn.all.min(FOLLOWED));
    earlier.truncate(left * MONTH);
    earlier.sort_by_key(|seeds| hash(seeds[0].source.as_str()));
    let earlier = part_of(&earlier, left, number(day));

    let (mut chosen, mut known) = (Vec::new(), BTreeSet::new());
    let all = || latest.iter().chain(&followed).chain(&earlier);
    let deepest = all().map(Vec::len).max().unwrap_or_default();
    for depth in 0..deepest {
        let places = if depth < DEEP {
            places
        } else {
            places.min(ENOUGH)
        };
        for seeds in all() {
            if let Some(seed) = seeds.get(depth)
                && chosen.len() < places
                && known.insert(seed.video.clone())
            {
                chosen.push(seed.clone());
            }
        }
    }
    chosen
}

#[cfg(test)]
#[path = "plan_tests.rs"]
mod tests;
