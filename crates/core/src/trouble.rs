//! What can go wrong, by name. A screen has one plain sentence for each (D25, R4).

use jiff::Timestamp;
use serde::{Deserialize, Serialize};

/// Something outside the app that it can live without.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Helper {
    SponsorBlock,
    Ai,
    DeArrow,
}

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error, Serialize, Deserialize)]
pub enum Trouble {
    #[error("there is no network")]
    Offline,
    /// The network works, but the server is down or too slow. YouTube did not change, and waiting helps.
    #[error("the server does not answer")]
    NotAnswering,
    /// "Confirm you're not a bot", or too many requests. The app waits and never works around it.
    #[error("YouTube refuses until {until}")]
    Refused { until: Timestamp },
    /// An answer had another shape than the reader knows.
    #[error("YouTube changed: {what}")]
    Changed { what: String },
    /// The channel, video or playlist does not exist.
    #[error("not found")]
    NotFound,
    #[error("this video only plays in the browser")]
    OnlyInBrowser,
    #[error("this video does not play: {why}")]
    DoesNotPlay { why: String },
    #[error("{0:?} does not answer")]
    HelperMissing(Helper),
    /// The file of what he did could not be read. The last good copy was used.
    #[error("the library was damaged, and a copy from {copy} was used")]
    LibraryRestored { copy: Timestamp },
    /// The file of what he did is damaged, and so is every copy. Nothing was touched. He can begin
    /// again with an empty library, and the damaged files are kept.
    #[error("the library and all its copies are damaged")]
    LibraryDamaged,
    /// The app runs already, and only one of them may write.
    #[error("the library is in use")]
    LibraryInUse,
    /// A newer version of the app wrote the file. It was not touched.
    #[error("the library belongs to a newer version of the app")]
    LibraryNewer,
    /// Neither channels nor a history of YouTube were found in what he chose.
    #[error("not an export of YouTube")]
    NoExport,
    #[error("the disk refused: {why}")]
    Disk { why: String },
}

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[error("not an id of YouTube: {0:?}")]
pub struct BadId(pub String);
