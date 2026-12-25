//! Everything that is seen and touched, in Slint.
//!
//! A page goes three ways: [`pages`] decides what stands on it and in which words, [`say`] and [`list`] find the place of
//! every word, and the files in `ui` draw that. Only the last way knows Slint.

mod apart;
mod compositor;
mod day;
mod door;
mod ground;
pub mod layout;
pub mod list;
pub mod messages;
pub mod pages;
pub mod pieces;
pub mod say;
mod screens;
mod show;
mod stage;
pub mod watch;
mod watching;
// What Slint generates unwraps in a thousand places, and its types have no `Debug`.
#[allow(clippy::unwrap_used, missing_debug_implementations)]
mod ui {
    slint::include_modules!();
}
mod words;

pub use screens::{Screens, Setup, Teller};
