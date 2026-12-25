//! What a press does.

use trochlea_core::{ChannelId, Video, VideoId};

use crate::messages::{Control, Deed, Length, Outside, Setting, When};

/// Where he can be.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Place {
    Today,
    New,
    History,
    Search,
    Channel(ChannelId),
    /// Twelve videos that belong to this one (D54).
    MoreLikeThis(Box<Video>),
    Watching(Box<Video>),
    /// The playlist that a link opened (D46).
    Playlist,
    Settings,
    Followed,
    Refused,
    Import,
}

/// Everything that can be pressed says one of these.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Act {
    Go(Place),
    Back,
    Watch(Video),
    /// Plays in the browser only (D49).
    Browser(VideoId),
    Do(Deed),
    Undo(Deed),
    /// The first press on "Remove". The second one does it.
    AreYouSure(VideoId),
    Forget(VideoId),
    More,
    /// The new page is ready, and he wants to see it (D48).
    ShowToday,
    /// The page did not come, and he tries again.
    Again,
    Open(Filter),
    When(Option<When>),
    Length(Option<Length>),
    Change(Setting),
    ChooseExport,
    BeginAgain,
    Outside(Outside),
    /// While a video is open.
    PlayOrPause,
    /// Ten seconds on, or back.
    TenSeconds(bool),
    GoBack,
    TryOnce,
    TryAgain,
    /// Opens and shuts the words for speed, sharpness and captions.
    Menu,
    /// One of those words.
    Control(Control),
    /// The picture gets the whole screen, and gives it back.
    Full,
}

/// What a search can be narrowed by.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Filter {
    When,
    Length,
}
