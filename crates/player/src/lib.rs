//! Plays a video: finds its streams, reads them in pieces, skips the sponsor, and keeps the place.

mod reader;

/// A stream server that does on purpose what YouTube's servers do now and then.
#[cfg(test)]
#[path = "../../stream/tests/common/server.rs"]
mod server;
