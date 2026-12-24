//! Plays a video: finds its streams, reads them in pieces, skips the sponsor, and keeps the place.
//!
//! GStreamer decodes. Nothing here draws: the frames go into [`trochlea_frame::Frames`], and a screen takes them from
//! there. [`Player`] takes a [`Command`] and answers with [`Event`]s, and it never makes anybody wait.
//!
//! `docs/player.md` says how it works and what was measured. `docs/contract.md` lists the commands and the events.

mod captions;
mod choice;
mod decoder;
mod director;
mod find;
mod messages;
mod outside;
mod picture;
mod pipeline;
mod place;
mod player;
mod reader;
mod skip;

/// A stream server that does on purpose what YouTube's servers do now and then.
#[cfg(test)]
#[path = "../../stream/tests/common/server.rs"]
mod server;

pub use decoder::Decode;
pub use messages::{Command, Event, Extra, Open, Quality, Speed};
pub use outside::{InLibrary, Kept, Sources, Web};
pub use pipeline::{MakeSink, SoundTo};
pub use player::{Player, Setup};
