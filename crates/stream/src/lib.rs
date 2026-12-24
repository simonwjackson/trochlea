//! Finds the streams of a video with yt-dlp, keeps yt-dlp up to date, and goes back when a version fails.
//!
//! yt-dlp is a part of its own, in Python, in a folder of its own. Nothing of it reaches the rest of the app: not its
//! answers, not its messages, not its settings. [`Streams`] is the only way in, and [`Stream`] is what comes out.
//!
//! YouTube refuses lookups at times. That is a normal state and no fault. [`Streams`] then waits, also after a new
//! start of the app, and never asks in another way. `docs/youtube.md` has the measurements behind all of this.

mod answer;
mod ask;
mod errors;
mod genuine;
mod part;
mod refusals;
mod releases;
mod stream;
mod streams;
mod trial;
mod update;

#[cfg(test)]
mod real_tests;

pub use ask::Tools;
pub use part::{Shipped, Version};
pub use releases::{Folder, GitHub, Releases};
pub use stream::{Address, Codec, Picture, Sound, Stream};
pub use streams::{Now, Outside, Streams, Turn};
pub use update::{Occasion, Updated};
