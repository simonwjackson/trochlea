//! What the app tells. Each one replaces the last one of its kind.

use std::path::PathBuf;

use jiff::Timestamp;
use trochlea_core::{Channel, ChannelId, Day, Pick, Playable, Trouble, Video, VideoId};

use super::{
    ask::{Refusal, Search},
    watching::{About, Playback},
};
use crate::layout;

#[derive(Clone, Debug, PartialEq)]
pub enum Tell {
    /// How the window stands, before anything else and whenever it changes.
    Around(Around),
    Today(Today),
    New(Listing),
    History(Listing),
    /// The answer to this search. An answer to an older one is dropped.
    Found(Search, Listing),
    Channel {
        channel: Channel,
        follows: bool,
        videos: Listing,
    },
    MoreLikeThis {
        video: VideoId,
        offers: Result<Vec<Offer>, Trouble>,
    },
    /// He opened a link of YouTube, and the app came to the front with it (D46).
    Link(Link),
    /// More of the playlist that he opened, or the same again. It never leads him there: only a [`Tell::Link`] does.
    Playlist(Listing),
    /// Also at the start, because a setting changes how pages look.
    Settings(SettingsNow),
    Followed(Result<Vec<FollowedChannel>, Trouble>),
    Refused {
        things: Result<Vec<RefusedThing>, Trouble>,
        more: bool,
    },
    Import(Import),
    /// The library does not open: `LibraryDamaged`, `LibraryInUse`, `LibraryNewer` or `Disk`. Nothing else works then.
    Library(Trouble),
    /// The answer to [`super::Ask::BeginAgain`]. `folder` holds the damaged files, and with them what he did, also what
    /// he deletes later. It is missing when the library could be opened after all.
    BeganAgain {
        folder: Option<PathBuf>,
    },
    /// He follows this channel from now on, or not any more. Every page shows it.
    Follows(ChannelId, bool),
    /// A picture that came after its video.
    Picture(VideoId, Picture),
    /// What is known about the video that is open. It may come later than the first frame.
    About(About),
    Playback(Playback),
    /// A deed, a change or a deletion could not be saved. The page shows again what the last event said.
    NotDone(Trouble),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Around {
    /// The text size that the system asks for, 1 to 1.6.
    pub large: f64,
    /// What the system covers above and below, in px of the screen's scale.
    pub top: f64,
    pub bottom: f64,
    /// He wants less movement.
    pub still: bool,
}

impl Default for Around {
    fn default() -> Self {
        Self {
            large: 1.0,
            top: 0.0,
            bottom: 0.0,
            still: false,
        }
    }
}

/// The first page.
#[derive(Clone, Debug, PartialEq)]
pub enum Today {
    /// He follows nobody and watched nothing (D44).
    NothingToStartFrom,
    /// The first night runs now. Until it is done, New has something (D52).
    BeingChosen,
    /// The first night waits until the device is charging (D48).
    WaitsForCharger,
    Page {
        day: Day,
        /// At most twelve (D11).
        twelve: Vec<Offer>,
        /// Endless mode (D13). Empty when the setting is off.
        more: Vec<Offer>,
        notice: Option<Notice>,
    },
    /// The first night brought nothing.
    Trouble(Trouble),
}

/// A pick with what happened to it since the night.
#[derive(Clone, Debug, PartialEq)]
pub struct Offer {
    pub pick: Pick,
    pub picture: Option<Picture>,
    pub state: Offered,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Offered {
    #[default]
    Waiting,
    Watched,
    /// It, or its channel, is not for him.
    Refused,
    /// He swiped it off the New page (D43). It stays here, dark, and still plays.
    PutAway,
}

/// One line above the first page.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Notice {
    /// Videos play when the network is back.
    Offline,
    /// This is yesterday's page (D48).
    NextIsBeingChosen,
    NextWaitsForCharger,
    /// [`super::Ask::ShowToday`] shows it.
    NextIsReady,
    /// The library was damaged, and a copy is in use.
    Restored {
        copy: Timestamp,
    },
    /// Something that the app carries on without (R4), or a night that failed.
    Trouble(Trouble),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Link {
    /// Also a Short, which plays once, as a normal video.
    Video(Video),
    Channel(ChannelId),
    Playlist {
        title: String,
        videos: Listing,
    },
}

/// What stands in a list. It is the whole list as far as he went, also after "More".
#[derive(Clone, Debug, PartialEq)]
pub enum Listing {
    /// Asked, and nothing is here yet.
    Looking,
    /// No rows means that there is nothing.
    Rows {
        rows: Vec<Row>,
        more: More,
    },
    Trouble(Trouble),
}

/// What stands at the end of a list (D33).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum More {
    End,
    There,
    Looking,
    /// The next twenty did not come. "More" tries again.
    Trouble(Trouble),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub video: Video,
    /// In the history, when he played it last. Else when it came out: the latest moment that fits "2 weeks ago".
    pub at: Option<Timestamp>,
    pub playable: Playable,
    pub follows: bool,
    pub seen: Seen,
    /// Missing until somebody prepared it. The light asks for it.
    pub picture: Option<Picture>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Seen {
    #[default]
    No,
    /// He stopped at this second.
    Halfway {
        place: u32,
    },
    Watched,
}

/// What `pictures` made of a thumbnail: a folder with `night.jpg`, `lit.jpg`, `gone.jpg` and `glow.jpg`, and what it found.
#[derive(Clone, Debug, PartialEq)]
pub struct Picture {
    pub folder: PathBuf,
    pub known: layout::Picture,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SettingsNow {
    pub endless: bool,
    pub quiet: bool,
    pub sponsorblock: bool,
    pub followed: u32,
    pub refused_channels: u32,
    pub refused_videos: u32,
    /// `0.1`
    pub version: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FollowedChannel {
    pub channel: Channel,
    pub since: Timestamp,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RefusedThing {
    pub refusal: Refusal,
    pub at: Option<Timestamp>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Import {
    /// How he gets the file, and the way to choose it.
    NotYet,
    Reading,
    Done {
        /// Channels and videos of the export that count now.
        channels: u32,
        watched: u32,
        left_out: LeftOut,
    },
    /// `NoExport` when it is another file.
    Trouble(Trouble),
    /// The desktop opens no window to choose a file.
    NoChooser,
}

/// What the export held and the library did not take.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LeftOut {
    pub removed: u32,
    pub music: u32,
    pub ads: u32,
    pub other: u32,
    /// Channels that are not for him.
    pub refused: u32,
    /// Files that broke off.
    pub broken_files: u32,
}
