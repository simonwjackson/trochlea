//! What the picks want to know about him. The library answers.

use trochlea_core::{Channel, ChannelId, Trouble, VideoId};

/// A video he watched.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Watched {
    pub id: VideoId,
    pub title: String,
    /// An export does not always know it.
    pub channel: Option<Channel>,
    /// He watched it in this app. Otherwise an export says so (D53).
    pub here: bool,
}

pub trait Past {
    /// The channels he follows, in any order.
    ///
    /// # Errors
    /// When the library cannot be read.
    fn followed(&self) -> Result<Vec<Channel>, Trouble>;

    /// What he watched, the latest first, without what he refused. An export adds at most one video for each channel.
    ///
    /// # Errors
    /// When the library cannot be read.
    fn watched(&self, at_most: u32) -> Result<Vec<Watched>, Trouble>;

    /// He watched it or swiped it away, so it is never offered (D16, D31).
    ///
    /// # Errors
    /// When the library cannot be read.
    fn is_done_with(&self, video: &VideoId) -> Result<bool, Trouble>;

    /// "Not for me", said to the video or to its channel.
    ///
    /// # Errors
    /// When the library cannot be read.
    fn is_refused(&self, video: &VideoId, channel: &ChannelId) -> Result<bool, Trouble>;

    /// Whether the first page goes on after the twelve (D13).
    ///
    /// # Errors
    /// When the library cannot be read.
    fn is_endless(&self) -> Result<bool, Trouble>;
}
