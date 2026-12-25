//! The whole app on a pretend phone: the real parts, an invented YouTube, no network and no screen.
//!
//! One program and not six, because each of them would hold every part of the app, and linking one takes a gigabyte.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod alone;
mod common;
mod days;
mod desktop;
mod forgets;
mod kills;
mod media;
mod timer;
mod troubles;
