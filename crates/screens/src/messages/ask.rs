//! What he asks for. One press gives one, or two when he leaves a video for another page.

use trochlea_core::{Channel, ChannelId, Video, VideoId};

use super::watching::Control;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Ask {
    /// He went to a page. The screen shows it at once, with what it knows, and waits for the [`super::Tell`] of that page.
    Show(Page),
    /// "More" at the end of a list (D33).
    More(Page),
    /// The light is on a video whose picture is not there yet.
    Picture(VideoId),
    /// The new page is ready, and he wants to see it (D48).
    ShowToday,
    /// He pressed Play. The screen for watching opens at once, with what the page knew.
    Watch(Video),
    /// While a video is open.
    Control(Control),
    Do(Deed),
    /// Takes the same deed back, a few seconds after it (R2).
    Undo(Deed),
    /// Out of the history, without a trace (D31). It cannot be undone, so the screen asks twice.
    Forget(VideoId),
    Change(Setting),
    /// He wants to choose the file of an export. The app opens the chooser of the system.
    ChooseExport,
    /// After `Trouble::LibraryDamaged`, and only then: he begins with an empty library.
    BeginAgain,
    /// Something that another program shows.
    Open(Outside),
}

/// A page that fills itself with an answer. The start and the first page need no question: the app tells them by itself.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Page {
    New,
    History,
    Search(Search),
    Channel(ChannelId),
    /// Twelve videos that belong to this one, and then it ends (D54).
    MoreLikeThis(VideoId),
    /// The playlist that a link opened (D46).
    Playlist,
    Settings,
    Followed,
    Refused,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Search {
    pub words: String,
    pub when: Option<When>,
    pub length: Option<Length>,
}

/// How old a result may be.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum When {
    Today,
    ThisWeek,
    ThisMonth,
    ThisYear,
}

/// How long a result may be. These are the edges that YouTube has.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Length {
    Under3Minutes,
    From3To20Minutes,
    Over20Minutes,
}

/// What he does to a video or a channel, and can undo.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Deed {
    Follow(Channel),
    Unfollow(Channel),
    /// "Not for me".
    Refuse(Refusal),
    /// He refuses it no longer.
    TakeBack(Refusal),
    /// Off the New page (D43).
    PutAway(VideoId),
}

/// What is not for him.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refusal {
    Video(Video),
    Channel(Channel),
}

/// The settings of the first version (D21).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Setting {
    Endless(bool),
    /// Lists show words instead of pictures (D69).
    Quiet(bool),
    SponsorBlock(bool),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outside {
    /// The video in the browser (D25, D49).
    Video(VideoId),
    /// Where Google makes a copy of his data.
    Takeout,
    Source,
    /// The folder with the damaged library, wherever it is now.
    LibraryFolder,
}
