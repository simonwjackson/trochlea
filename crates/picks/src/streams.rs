//! Finished streams of the channels he follows. Once a stream is over, it counts as a normal video.
//!
//! Two questions are needed. The feed of a channel's streams is small and outside of the usual limit, but it names what
//! runs and what is still to come in the same way as what is over. So it is only a signal. The list of the channel says
//! which is which, and is asked only when the signal shows something of the last 14 days that nobody knows yet, or that
//! has changed since the list said that it is not over.
//!
//! Most channels never stream. YouTube has no feed for them, and they are asked again only once a week. Which channels
//! these are follows from no date and no id, so the New page keeps their ids from one night to the next.

use std::collections::BTreeSet;

use jiff::{SignedDuration, Timestamp};
use serde::{Deserialize, Serialize};
use trochlea_core::{Channel, ChannelId, Trouble, VideoId};
use trochlea_youtube::{CameOut, Card, Signal};

use crate::{
    choose::Night,
    new_page::NEW_FOR,
    night::{Asking, Limit},
    past::Past,
    plan::{
        BESIDE, CHECKS, LISTS_WITHOUT_SIGNAL, NEUTRAL_REQUESTS, REQUESTS, Turn, Window, hash,
        number,
    },
};

/// All that a night may ask before it looks for what stands beside his videos. The rest of the limit is kept for that.
const FOR_NEW: u32 = REQUESTS - CHECKS - BESIDE as u32 - NEUTRAL_REQUESTS;
const WEEK: u16 = 7;
/// The list and the feed may differ by this much about when a stream was over.
const NEARLY: SignedDuration = SignedDuration::from_hours(3);

/// What one night tells the next one about streams. It names only channels he follows and videos of theirs.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Streamers {
    /// They never streamed.
    pub never: BTreeSet<ChannelId>,
    /// The list said that these run, or are still to come.
    pub not_over: Vec<Known>,
    /// The signal showed these when there was no request left for them.
    pub waiting: Vec<Known>,
}

/// A stream that the next night has to know, as the signal showed it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Known {
    pub channel: ChannelId,
    pub signal: Signal,
}

/// A channel that is asked for its list.
#[derive(Debug)]
struct Ask {
    channel: Channel,
    /// A stream of this channel has its one chance today when it was over since then (D30).
    since: Timestamp,
    /// What nobody knows. Empty when the feed did not answer.
    signals: Vec<Signal>,
}

/// Whom to ask, in this order, and what stays as it was.
#[derive(Debug, Default)]
struct Plan {
    asks: Vec<Ask>,
    never: BTreeSet<ChannelId>,
    not_over: Vec<Known>,
    /// These waited since an earlier night, so they have their chance today, however old they are.
    waited: BTreeSet<VideoId>,
}

/// The finished streams of a night.
#[derive(Clone, Debug, Default)]
pub(crate) struct Finished {
    /// Those that nobody knew, each with the time in which it had to be over to have its one chance today.
    pub channels: Vec<(Channel, Vec<(Card, Window)>)>,
    pub streamers: Streamers,
}

/// Asks the followed channels of this night for their finished streams. `without_feeds` when the feed server is down.
pub(crate) fn finished(
    night: &Night,
    turn: &Turn,
    without_feeds: bool,
    past: &impl Past,
    asking: &mut Asking,
) -> Result<Finished, Trouble> {
    let (yesterday, today) = turn
        .window(night.day, night.now.time_zone())
        .ok_or(Trouble::NotFound)?;
    let oldest = today.checked_sub(NEW_FOR).unwrap_or(Timestamp::MIN);
    let plan = plan(
        night,
        turn,
        without_feeds,
        (yesterday, oldest),
        past,
        asking,
    )?;

    let name = |ask: &Ask| format!("streams {}", ask.channel.id.as_str());
    let answers = asking.each(&plan.asks, Limit::Others(FOR_NEW), name, |youtube, ask| {
        youtube.finished_streams(&ask.channel.id)
    })?;
    let on_page = on_page(night);
    let mut finished = Finished {
        channels: Vec::new(),
        streamers: Streamers {
            never: plan.never,
            not_over: plan.not_over,
            waiting: Vec::new(),
        },
    };
    let mut answered = BTreeSet::new();
    for (ask, cards) in answers.found {
        let over: BTreeSet<VideoId> = cards.iter().map(|card| card.video.id.clone()).collect();
        let left = ask
            .signals
            .iter()
            .filter(|signal| !over.contains(&signal.id));
        let streamers = &mut finished.streamers;
        streamers
            .not_over
            .retain(|known| !over.contains(&known.signal.id));
        streamers
            .not_over
            .extend(left.map(|signal| known(&ask.channel, signal)));
        let new = cards
            .into_iter()
            .filter(|card| !on_page.contains(&card.video.id));
        let new = new.map(|card| {
            let waited = plan.waited.contains(&card.video.id);
            let since = if waited { oldest } else { ask.since };
            (exactly(card, &ask.signals), (since, today))
        });
        finished.channels.push((ask.channel.clone(), new.collect()));
        answered.insert(&ask.channel.id);
    }
    for ask in plan
        .asks
        .iter()
        .filter(|ask| !answered.contains(&ask.channel.id))
    {
        let waiting = ask.signals.iter().map(|signal| known(&ask.channel, signal));
        finished.streamers.waiting.extend(waiting);
    }
    Ok(finished)
}

fn known(channel: &Channel, signal: &Signal) -> Known {
    Known {
        channel: channel.id.clone(),
        signal: signal.clone(),
    }
}

/// The videos on the New page of the night before. They had their chance.
fn on_page(night: &Night) -> BTreeSet<&VideoId> {
    night
        .before
        .cards
        .iter()
        .map(|card| &card.video.id)
        .collect()
}

/// Reads the signals. A stream nearest to the end of its 14 days comes first: another night could be too late for it.
fn plan(
    night: &Night,
    turn: &Turn,
    without_feeds: bool,
    (yesterday, oldest): (Timestamp, Timestamp),
    past: &impl Past,
    asking: &mut Asking,
) -> Result<Plan, Trouble> {
    let before = &night.before;
    let quiet = |channel: &Channel| before.streamers.never.contains(&channel.id);
    let (tonight, later): (Vec<Channel>, Vec<Channel>) = turn
        .channels
        .iter()
        .cloned()
        .partition(|channel| !quiet(channel) || its_weekday(&channel.id, night));
    let (found, silent) = if without_feeds {
        (
            Vec::new(),
            tonight
                .into_iter()
                .filter(|channel| !quiet(channel))
                .collect(),
        )
    } else {
        asking.stream_feeds(&tonight)?
    };

    let streamed: BTreeSet<&ChannelId> = before
        .cards
        .iter()
        .filter(|card| card.video.was_live)
        .map(|card| &card.video.channel.id)
        .collect();
    let on_page = on_page(night);
    let mut plan = Plan {
        never: later.into_iter().map(|channel| channel.id).collect(),
        waited: before
            .streamers
            .waiting
            .iter()
            .map(|known| known.signal.id.clone())
            .collect(),
        not_over: before
            .streamers
            .not_over
            .iter()
            .filter(|known| known.signal.published >= oldest)
            .cloned()
            .collect(),
        ..Plan::default()
    };
    let (still_quiet, mut without_signal): (Vec<_>, Vec<_>) = silent.into_iter().partition(quiet);
    plan.never
        .extend(still_quiet.into_iter().map(|channel| channel.id));
    for (channel, signals) in found {
        if signals.is_empty() {
            // A channel that streamed a few days ago did not lose its feed. YouTube may have moved it.
            if streamed.contains(&channel.id) {
                without_signal.push(channel);
            } else {
                plan.never.insert(channel.id);
            }
            continue;
        }
        // What is still as it was when the list said that it is not over.
        let is_same =
            |known: &Known| known.channel != channel.id || signals.contains(&known.signal);
        plan.not_over.retain(is_same);
        let mut unknown = Vec::new();
        for signal in signals {
            let same = |known: &Known| known.signal == signal;
            if signal.published >= oldest
                && !on_page.contains(&signal.id)
                && !plan.not_over.iter().any(same)
                && !past.is_done_with(&signal.id)?
                && !past.is_refused(&signal.id, &channel.id)?
            {
                unknown.push(signal);
            }
        }
        if !unknown.is_empty() {
            // Its first stream was over at any time since it was asked the last time, a week ago.
            let week = SignedDuration::from_hours(24 * i64::from(WEEK - 1));
            let earlier = yesterday.checked_sub(week).unwrap_or(yesterday);
            let since = if quiet(&channel) { earlier } else { yesterday };
            plan.asks.push(Ask {
                channel,
                since,
                signals: unknown,
            });
        }
    }
    plan.asks.sort_by_cached_key(|ask| {
        let oldest = ask.signals.iter().map(|signal| signal.published).min();
        (oldest, hash(ask.channel.id.as_str()))
    });
    if !without_signal.is_empty() {
        let by_turn = Turn::of(&without_signal, LISTS_WITHOUT_SIGNAL, night.day).channels;
        tracing::warn!(
            silent = without_signal.len(),
            asked = by_turn.len(),
            "feeds of streams did not answer, so some of these channels are asked for their lists, in turns"
        );
        plan.asks.extend(by_turn.into_iter().map(|channel| Ask {
            channel,
            since: yesterday,
            signals: Vec::new(),
        }));
    }
    Ok(plan)
}

/// Whether a channel without streams is asked again on this day of the week.
fn its_weekday(channel: &ChannelId, night: &Night) -> bool {
    let start = hash(channel.as_str());
    usize::from(u16::from_be_bytes([start[2], start[3]]) % WEEK)
        == number(night.day) % usize::from(WEEK)
}

/// A list says "Streamed 17 hours ago", and the signal has the second. When both agree, the second counts.
fn exactly(mut card: Card, signals: &[Signal]) -> Card {
    let signal = signals.iter().find(|signal| signal.id == card.video.id);
    if let (Some(at), Some(about)) = (signal.map(|signal| signal.published), card.came_out) {
        let after = about.earliest.checked_sub(NEARLY).unwrap_or(about.earliest);
        let before = about.latest.checked_add(NEARLY).unwrap_or(about.latest);
        if after <= at && at <= before {
            card.came_out = Some(CameOut::exactly(at));
            card.video.published = Some(at);
        }
    }
    card
}
