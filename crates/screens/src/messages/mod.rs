//! What a screen asks for, and what it is told. `docs/contract.md` explains how the two belong together.
//!
//! Screens never call another part. They give an [`Ask`] to the app, and show what the last [`Tell`] said. No text for a
//! user is in any of these: the screens write every sentence themselves.

mod ask;
mod tell;
mod watching;

pub use ask::{Ask, Deed, Length, Outside, Page, Refusal, Search, Setting, When};
pub use tell::{
    Around, FollowedChannel, Import, LeftOut, Link, Listing, More, Notice, Offer, Offered, Picture,
    RefusedThing, Row, Seen, SettingsNow, Tell, Today,
};
pub use watching::{About, Control, Cut, Extra, Moment, Part, Playback};
