//! What a page of words and a list need of `crates/layout`, and what that crate does not show yet.
//!
//! Three files here are copies of things that it has for itself: how a title is shortened and broken into lines, the room
//! around letters, and, much simpler than there, the crop of one panel. They go as soon as it makes those public.

mod crop;
mod room;
mod titles;

pub use trochlea_layout::{Area, CUT, Face, Font, Picture, Pictured, Scale, Window, measure};

pub(crate) use crop::{Leans, crop};
pub(crate) use room::{CAP, DOWN, SLOPE, plate, reach, room};
pub(crate) use titles::{lines, shorten};
