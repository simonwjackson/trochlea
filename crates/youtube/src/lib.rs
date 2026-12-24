//! Asks YouTube and SponsorBlock, signed out and slowly, and reads the answers.
//!
//! `docs/youtube.md` describes every request. Everything goes through one queue ([`queue`]), so that the
//! feeds, the picks and the player never ask at the same time. The network and the clock come from
//! outside ([`Net`], [`Clock`]).

mod captions;
mod cards;
mod channel;
mod clock;
mod http;
mod json;
mod links;
mod memory;
mod moments;
mod net;
mod new;
mod parts;
mod pictures;
mod playlist;
mod queue;
mod recorded;
mod related;
mod search;
mod streams;
mod video;
mod youtube;

pub use captions::{CaptionLine, captions_for};
pub use cards::{CameOut, Card, Listed, Next};
pub use channel::ChannelPage;
pub use clock::{Clock, HandClock, SystemClock};
pub use http::Http;
pub use links::Meaning;
pub use moments::{Moment, Moments};
pub use net::{Answer, Method, Net, NetTrouble, Request};
pub use new::Signal;
pub use parts::{Part, PartKind, usable_parts};
pub use playlist::ListId;
pub use queue::{Kind, REFUSED_FOR};
pub use recorded::{Recorded, Recording};
pub use search::{Length, When};
pub use video::{CaptionTrack, Chapter, Known};
pub use youtube::YouTube;
