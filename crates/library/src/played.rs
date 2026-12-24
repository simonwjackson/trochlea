//! What playing a video changes. Pure: the file is somewhere else.

use jiff::Timestamp;
use trochlea_core::{Channel, Video, VideoId};

/// What stops in the first seconds was opened by mistake, and changes nothing.
const BY_MISTAKE: u32 = 10;
/// What stops in the last seconds is at its end, and starts from the beginning next time.
const AT_THE_END: u32 = 10;

/// Why a video counts as watched.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Watched {
    No,
    /// An export of YouTube says so (D53).
    InExport,
    /// He played at least 80 % of it here (D47).
    Here,
}

impl Watched {
    pub(crate) const fn number(self) -> i64 {
        match self {
            Self::No => 0,
            Self::InExport => 1,
            Self::Here => 2,
        }
    }

    pub(crate) const fn from_number(number: i64) -> Self {
        match number {
            0 => Self::No,
            1 => Self::InExport,
            _ => Self::Here,
        }
    }
}

/// Everything the library knows about a video that he played or imported.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Record {
    pub id: VideoId,
    pub title: String,
    pub channel: Option<Channel>,
    pub seconds: Option<u32>,
    /// Where he stopped. Missing when it was at the end, or in an export.
    pub place: Option<u32>,
    pub watched: Watched,
    /// The last time. An export in HTML has none that can be read.
    pub at: Option<Timestamp>,
    /// The order among those without a time: the first in the export is the latest.
    pub turn: u32,
}

impl Record {
    /// He stopped before the 80 %, also when he had watched it before.
    pub(crate) fn is_halfway(&self) -> bool {
        self.place
            .is_some_and(|place| !is_most(place, self.seconds))
    }
}

/// At least 80 % (D47). A video without a known length never gets there.
fn is_most(place: u32, seconds: Option<u32>) -> bool {
    seconds.is_some_and(|seconds| u64::from(place) * 5 >= u64::from(seconds) * 4)
}

/// The record after he played a video up to a second, or `None` when nothing changes.
pub(crate) fn played(
    before: Option<Record>,
    video: &Video,
    place: u32,
    now: Timestamp,
) -> Option<Record> {
    let known = |seconds: &u32| *seconds > 0;
    let seconds =
        (video.seconds.filter(known)).or_else(|| before.as_ref().and_then(|before| before.seconds));
    let most = is_most(place, seconds);
    if place < BY_MISTAKE && !most {
        return None;
    }
    let at_the_end =
        most && seconds.is_some_and(|seconds| place.saturating_add(AT_THE_END) >= seconds);
    let before_watched = before.map_or(Watched::No, |before| before.watched);
    Some(Record {
        id: video.id.clone(),
        title: video.title.clone(),
        channel: Some(video.channel.clone()),
        seconds,
        place: (!at_the_end).then_some(place),
        watched: if most { Watched::Here } else { before_watched },
        at: Some(now),
        turn: 0,
    })
}
