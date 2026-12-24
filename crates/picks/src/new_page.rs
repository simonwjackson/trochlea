//! The new videos of the channels he follows: for the picks, and for the New page (D43, D52).

use std::{collections::BTreeSet, path::Path};

use jiff::{SignedDuration, Timestamp};
use serde::{Deserialize, Serialize};
use trochlea_core::{Channel, ChannelId, Playable, Trouble};
use trochlea_youtube::{Card, YouTube};

use crate::{
    choose::Night,
    night::{Asking, Newest},
    past::Past,
    plan::{FEEDS, LISTS, Turn, Window},
    progress::Progress,
    streams::{Finished, Streamers, finished},
};

/// A video is new for so long (D43).
pub(crate) const NEW_FOR: SignedDuration = SignedDuration::from_hours(14 * 24);

/// How many requests the lists may take together, when they have to stand in for the feeds.
const FOR_LISTS: u32 = 40;

/// The New page (D52). The app keeps it from one night to the next.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct NewPage {
    /// The newest first.
    pub cards: Vec<Card>,
    /// What the next night has to know, so that it asks little about channels that never stream.
    #[serde(default)]
    pub(crate) streamers: Streamers,
}

/// What the followed channels of this night brought.
#[derive(Debug)]
pub(crate) struct New {
    pub followed: Vec<Channel>,
    pub turn: Turn,
    pub videos: Newest,
    pub streams: Finished,
    /// Streams that the night before put on the New page. One that was over after four in the morning, when that night
    /// asked, has its chance only now.
    streams_before: Vec<Card>,
    /// The time in which a video came out that gets its one chance today (D30): since yesterday morning.
    since: Window,
}

impl New {
    /// Every new card with the time in which it had to come out.
    pub fn cards(&self) -> Vec<(&Card, Window)> {
        let videos = self.videos.iter().flat_map(|(_, cards)| cards);
        let since_yesterday = videos
            .chain(&self.streams_before)
            .map(|card| (card, self.since));
        let streams = self.streams.channels.iter().flat_map(|(_, cards)| cards);
        let streams = streams.map(|(card, window)| (card, *window));
        since_yesterday.chain(streams).collect()
    }
}

/// Asks the feeds of every followed channel.
pub(crate) fn tonight(
    night: &Night,
    past: &impl Past,
    asking: &mut Asking,
) -> Result<New, Trouble> {
    let followed = past.followed()?;
    let turn = Turn::of(&followed, FEEDS, night.day);
    let since = turn
        .window(night.day, night.now.time_zone())
        .ok_or(Trouble::NotFound)?;
    let feeds = asking.feeds(&turn.channels)?;
    let mut videos = feeds.found;
    if !feeds.silent.is_empty() {
        let by_list = Turn::of(&feeds.silent, LISTS, night.day).channels;
        videos.extend(asking.lists(&by_list, FOR_LISTS)?);
        tracing::warn!(
            silent = feeds.silent.len(),
            asked = by_list.len(),
            "feeds did not answer, so some of these channels were asked for their lists instead, in turns"
        );
    }
    let streams = finished(night, &turn, feeds.down, past, asking)?;
    Ok(New {
        followed,
        turn,
        videos,
        streams,
        streams_before: night
            .before
            .cards
            .iter()
            .filter(|card| card.video.was_live)
            .cloned()
            .collect(),
        since,
    })
}

/// What a night found for the New page.
#[derive(Clone, Debug, Default)]
pub struct Tonight {
    pub asked: Vec<Asked>,
    streamers: Option<Streamers>,
}

/// What one followed channel brought tonight.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Asked {
    pub channel: ChannelId,
    pub videos: Vec<Card>,
}

/// The newest videos of the followed channels, for the New page.
///
/// It is the first step of [`crate::choose`], with the same progress: whichever comes second asks nothing again.
///
/// # Errors
/// [`Trouble::Offline`], or what the library says. A channel that does not answer is left out.
pub fn look_for_new(
    night: &Night,
    past: &impl Past,
    youtube: &YouTube,
    progress: &Path,
) -> Result<Tonight, Trouble> {
    let mut asking = Asking::new(youtube, Progress::open(progress, night.day));
    let new = tonight(night, past, &mut asking)?;
    let streams = new.streams.channels.into_iter();
    let streams = streams
        .map(|(channel, cards)| (channel, cards.into_iter().map(|(card, _)| card).collect()));
    let mut asked: Vec<Asked> = Vec::new();
    for (channel, videos) in new.videos.into_iter().chain(streams) {
        match asked.iter_mut().find(|asked| asked.channel == channel.id) {
            Some(asked) => asked.videos.extend(videos),
            None => asked.push(Asked {
                channel: channel.id,
                videos,
            }),
        }
    }
    Ok(Tonight {
        asked,
        streamers: Some(new.streams.streamers),
    })
}

/// The New page: everything of the last 14 days that he has not watched or swiped away, the newest first (D43, D52).
///
/// `before` is the page of the night before. It fills in for what was not asked again. With an empty `Tonight` it gives
/// the page as it is now, after a video was watched or a channel unfollowed (D53).
///
/// # Errors
/// What the library says when it cannot be read.
pub fn new_page(
    before: &NewPage,
    tonight: &Tonight,
    past: &impl Past,
    now: Timestamp,
) -> Result<NewPage, Trouble> {
    let followed: BTreeSet<_> = past
        .followed()?
        .into_iter()
        .map(|channel| channel.id)
        .collect();
    let oldest = now.checked_sub(NEW_FOR).unwrap_or(Timestamp::MIN);
    let (mut cards, mut known) = (Vec::new(), BTreeSet::new());
    let tonights = tonight.asked.iter().flat_map(|asked| &asked.videos);
    for card in tonights.chain(&before.cards) {
        // A rounded age counts as new until it surely is not.
        let is_new = card
            .came_out
            .is_some_and(|came_out| came_out.latest >= oldest);
        let video = &card.video;
        if is_new
            && card.playable != Playable::No
            && followed.contains(&video.channel.id)
            && !known.contains(&video.id)
            && !past.is_done_with(&video.id)?
            && !past.is_refused(&video.id, &video.channel.id)?
        {
            known.insert(video.id.clone());
            cards.push(card.clone());
        }
    }
    cards.sort_by_key(|card| std::cmp::Reverse(card.came_out.map(|came_out| came_out.latest)));
    let mut streamers = tonight
        .streamers
        .clone()
        .unwrap_or_else(|| before.streamers.clone());
    // Nothing is kept about a channel that he left.
    streamers.never.retain(|channel| followed.contains(channel));
    for known in [&mut streamers.waiting, &mut streamers.not_over] {
        known.retain(|known| followed.contains(&known.channel));
    }
    Ok(NewPage { cards, streamers })
}
