//! Chooses the twelve videos of a day (D11, D14), and what endless mode goes on with (D13).
//!
//! Everything is counted, nothing is learned and nothing is stored about what was shown. The same day, the same
//! library and the same answers always give the same set. The way:
//!
//! 1. [`plan`] says which channels and videos one night asks about, so that a month of nights uses them all.
//! 2. [`night`] asks, step by step, and keeps every answer until the page is ready.
//! 3. [`pool`] sorts out what may not be offered today.
//! 4. [`rank`] counts how many of his channels lead to a video, and takes the strongest, one for each channel.

mod choose;
mod forget;
mod library;
mod more;
mod new_page;
mod night;
mod past;
mod plan;
mod pool;
mod progress;
mod rank;
mod reads;
mod streams;
mod votes;

pub use choose::{Night, choose};
pub use forget::forget;
pub use more::more_like_this;
pub use new_page::{Asked, NewPage, Tonight, look_for_new, new_page};
pub use past::{Past, Watched};
pub use reads::Reads;
