//! The words and rules that every part shares. No network, no disk, no toolkit.
//!
//! `docs/contract.md` says who owns what. A change here starts with an example that fails.

pub mod day;
pub mod pick;
pub mod trouble;
pub mod video;

pub use day::Day;
pub use pick::{DailySet, Named, Pick, Reason};
pub use trouble::{Helper, Trouble};
pub use video::{Channel, ChannelId, Playable, Video, VideoId};
