//! Everything the app makes of a picture before it is shown: once for each picture, in the night.
//!
//! A port of `docs/design/tools/prepare.py`, which the design guide owns. [`grade`] holds the numbers of the look, and
//! [`room`] those of the space around words. The two small models run in this process, on ARM and x86-64, without Python
//! and without OpenCV: see [`finder`].

mod area;
mod faces;
mod filter;
mod finder;
mod grade;
mod matters;
mod photo;
mod prepare;
mod room;
mod words;

pub use area::{Area, Face};
pub use finder::Finder;
pub use prepare::{Known, MomentKnown};
