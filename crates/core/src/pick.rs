//! The twelve of a day.

use serde::{Deserialize, Serialize};

use crate::{
    day::Day,
    video::{Playable, Video, VideoId},
};

/// How many videos the first page has (D11).
pub const TWELVE: usize = 12;
/// How many of them come from channels he does not follow, at least (D11).
pub const UNKNOWN_AT_LEAST: usize = 4;

/// Why a video was chosen (D15). A screen turns it into a few plain words.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Reason {
    /// A followed channel published it.
    NewFromFollowed,
    /// YouTube places it beside videos of these followed channels, the strongest first.
    BesideFollowed { channels: Vec<String> },
    /// YouTube places it beside videos he watched, the latest first.
    ///
    /// Each has its id, so that a video he deletes can be taken out again (D31): two videos can have one title. Empty
    /// when he deleted all of them. A screen then says that he watched something, and not what.
    BesideWatched { videos: Vec<Named> },
}

/// A video by its name, for a sentence.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Named {
    pub id: VideoId,
    pub title: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pick {
    pub video: Video,
    pub reason: Reason,
    pub playable: Playable,
}

/// What one day offers. The order is the order of strength: it decides the size on the page.
///
/// It is written once for each day and then only replaced, never added to (D12).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DailySet {
    pub day: Day,
    /// At most twelve. Fewer when the day has no more.
    pub twelve: Vec<Pick>,
    /// What endless mode goes on with (D13), in order. Empty when the setting is off.
    pub more: Vec<Pick>,
}
