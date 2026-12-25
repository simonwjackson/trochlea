//! Starts the parts, passes their messages, and does the night's work. It holds no rule of its own: a rule belongs into
//! the part that owns it.
//!
//! - [`night`] finds the videos of a day, prepares their pictures, and puts the new page in the place of the old one.
//! - [`door`] lets a second start find the first one, and lets the night's work give way to a window.
//!
//! `docs/app.md` says which files there are and what happens when the app is killed.

mod album;
mod disk;
pub mod door;
mod folders;
pub mod night;
mod power;
mod shelf;
mod streams;
mod world;

pub use folders::Folders;
pub use power::{InFiles, Power};
pub use world::{Desktop, Kit, NoDesktop, Patience, World};
