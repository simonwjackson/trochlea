//! While a video is open.

use std::path::PathBuf;

use trochlea_core::{Trouble, Video};

use crate::layout::Area;

/// What he does to the video. The names are those of `player`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Control {
    /// After the end it plays the video again (R7). After a trouble it tries again.
    Play,
    Pause,
    Jump {
        to_ms: u32,
    },
    /// In hundredths: 100 is as it was recorded.
    Speed(u16),
    /// At most so many lines. `None` leaves the choice to the app.
    Quality(Option<u32>),
    /// A place in [`About::captions`]. `None` switches them off (R7).
    Captions(Option<usize>),
    /// Back to the part that was skipped last (R3).
    GoBack,
    /// "Try once" after YouTube refused. It works once for each pause.
    TryOnce,
    /// The window is out of sight, or in sight again. The sound goes on.
    SoundOnly(bool),
    /// He left the video.
    Stop,
}

#[derive(Clone, Debug, PartialEq)]
pub struct About {
    pub video: Video,
    pub follows: bool,
    /// The names of the captions, as YouTube gives them.
    pub captions: Vec<String>,
    /// From the beginning to the end. Empty when YouTube has none.
    pub moments: Vec<Moment>,
    /// What is skipped by itself. The strip shows it dark.
    pub cuts: Vec<Cut>,
}

/// A small picture out of the video, for the strip.
#[derive(Clone, Debug, PartialEq)]
pub struct Moment {
    pub at_ms: u32,
    pub picture: PathBuf,
    pub night: PathBuf,
    pub face: Option<Area>,
    pub contrast: f32,
    /// 8 x 5 pixels, to see whether two look the same.
    pub look: Vec<[u8; 3]>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cut {
    pub from_ms: u32,
    pub to_ms: u32,
    pub part: Part,
}

/// What a skipped part is (D40).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Sponsor,
    OwnAd,
    Reminder,
    Intro,
    Credits,
    Preview,
}

/// What the player says. The names are those of `player`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Playback {
    /// A frame is on the screen. `lines`: what can be chosen, the sharpest first. `now`: what plays, `None` for sound only.
    Opened {
        length_ms: u32,
        lines: Vec<u32>,
        now: Option<u32>,
    },
    Playing {
        at_ms: u32,
    },
    Paused {
        at_ms: u32,
    },
    /// The stream is late. It goes on by itself.
    Waiting {
        at_ms: u32,
    },
    Skipped(Cut),
    Caption(Option<String>),
    Ended,
    /// The video goes on without it (R4).
    Without {
        what: Extra,
        why: Trouble,
    },
    /// It does not go on.
    Trouble(Trouble),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Extra {
    Skipping,
    Captions,
    Saving,
    Quality,
}
