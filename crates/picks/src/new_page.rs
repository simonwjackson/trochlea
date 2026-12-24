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
    plan::{FEEDS, LISTS, STREAMS, Turn, Window},
    progress::Progress,
};

/// A video is new for so long (D43).
const NEW_FOR: SignedDuration = SignedDuration::from_hours(14 * 24);

/// How many requests the lists may take together, when they have to stand in for the feeds.
const FOR_LISTS: u32 = 60;
/// How many the streams may take on top of that.
const FOR_STREAMS: u32 = 16;

/// What the followed channels of this night brought.
#[derive(Debug)]
pub(crate) struct New {
    pub followed: Vec<Channel>,
    pub turn: Turn,
    pub videos: Newest,
    pub streams: Newest,
    /// The time in which a video came out that gets its one chance today (D30): since yesterday morning. Only a few
    /// channels can be asked for streams each night, so a stream has a longer time.
    windows: (Window, Window),
}

impl New {
    /// Every new card with the time in which it had to come out.
    pub fn cards(&self) -> Vec<(&Card, Window)> {
        let videos = self
            .videos
            .iter()
            .flat_map(|(_, cards)| cards)
            .map(|card| (card, self.windows.0));
        let streams = self
            .streams
            .iter()
            .flat_map(|(_, cards)| cards)
            .map(|card| (card, self.windows.1));
        videos.chain(streams).collect()
    }
}

/// Asks the feed of every followed channel, and some of them for finished streams.
pub(crate) fn tonight(
    night: &Night,
    followed: &[Channel],
    asking: &mut Asking,
) -> Result<New, Trouble> {
    let zone = night.now.time_zone();
    let turn = Turn::of(followed, FEEDS, night.day);
    let turn_of_streams = Turn::of(followed, STREAMS, night.day);
    let window = |turn: &Turn| turn.window(night.day, zone).ok_or(Trouble::NotFound);
    let (since, mut since_for_streams) = (window(&turn)?, window(&turn_of_streams)?);
    // After 14 days nothing is new any more (D43).
    let oldest = since_for_streams.1.checked_sub(NEW_FOR);
    since_for_streams.0 = since_for_streams.0.max(oldest.unwrap_or(Timestamp::MIN));

    let (mut videos, silent) = asking.feeds(&turn.channels)?;
    if !silent.is_empty() {
        let by_list = Turn::of(&silent, LISTS, night.day).channels;
        videos.extend(asking.lists(&by_list, FOR_LISTS)?);
        tracing::warn!(
            silent = silent.len(),
            asked = by_list.len(),
            "feeds did not answer, so some of these channels were asked for their lists instead, in turns"
        );
    }
    let streams = asking.streams(&turn_of_streams.channels, FOR_LISTS + FOR_STREAMS)?;
    Ok(New {
        followed: followed.to_vec(),
        turn,
        videos,
        streams,
        windows: (since, since_for_streams),
    })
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
) -> Result<Vec<Asked>, Trouble> {
    let mut asking = Asking::new(youtube, Progress::open(progress, night.day));
    let new = tonight(night, &past.followed()?, &mut asking)?;
    let mut asked: Vec<Asked> = new
        .videos
        .into_iter()
        .map(|(channel, videos)| Asked {
            channel: channel.id,
            videos,
        })
        .collect();
    for (channel, streams) in new.streams {
        match asked.iter_mut().find(|asked| asked.channel == channel.id) {
            Some(asked) => asked.videos.extend(streams),
            None => asked.push(Asked {
                channel: channel.id,
                videos: streams,
            }),
        }
    }
    Ok(asked)
}

/// The New page: everything of the last 14 days that he has not watched or swiped away, the newest first (D43, D52).
///
/// `before` is the page of yesterday. It fills in for channels that did not answer tonight.
///
/// # Errors
/// What the library says when it cannot be read.
pub fn new_page(
    before: &[Card],
    tonight: &[Asked],
    past: &impl Past,
    now: Timestamp,
) -> Result<Vec<Card>, Trouble> {
    let followed: BTreeSet<_> = past
        .followed()?
        .into_iter()
        .map(|channel| channel.id)
        .collect();
    let oldest = now.checked_sub(NEW_FOR).unwrap_or(Timestamp::MIN);
    let (mut page, mut known) = (Vec::new(), BTreeSet::new());
    for card in tonight.iter().flat_map(|asked| &asked.videos).chain(before) {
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
            page.push(card.clone());
        }
    }
    page.sort_by_key(|card| std::cmp::Reverse(card.came_out.map(|came_out| came_out.latest)));
    Ok(page)
}
