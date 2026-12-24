//! What the screen says to the player, and what it hears.

use trochlea_core::{Trouble, Video};
use trochlea_youtube::{CaptionTrack, Part, PartKind};

/// How fast a video plays, in hundredths. The pitch of voices stays as it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Speed(u16);

impl Speed {
    pub const NORMAL: Self = Self(100);

    /// From 50 to 200. What is outside of that becomes the nearest of them.
    #[must_use]
    pub const fn percent(percent: u16) -> Self {
        Self(match percent {
            0..50 => 50,
            201.. => 200,
            inside => inside,
        })
    }

    #[must_use]
    pub const fn as_percent(self) -> u16 {
        self.0
    }

    pub(crate) fn rate(self) -> f64 {
        f64::from(self.0) / 100.0
    }
}

impl Default for Speed {
    fn default() -> Self {
        Self::NORMAL
    }
}

/// How sharp the picture may be: at most so many lines. A smaller one costs less data.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Quality {
    pub lines: u32,
}

impl Default for Quality {
    /// A wide picture on a phone or in a window does not show more, and 1440 lines cost 2.4 times the data.
    fn default() -> Self {
        Self { lines: 1080 }
    }
}

/// What to play.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Open {
    pub video: Video,
    /// Where a link says to begin (`t=75`). Without it the video goes on where he stopped (D47).
    pub from_ms: Option<u32>,
    /// Whether parts are skipped (D21, D40).
    pub skip: bool,
    /// He pressed "try once more" after YouTube refused. It works once for each pause.
    pub once_more: bool,
}

impl Open {
    #[must_use]
    pub const fn new(video: Video) -> Self {
        Self {
            video,
            from_ms: None,
            skip: true,
            once_more: false,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Command {
    /// Goes on. After the end it plays the video again (R7).
    Play,
    Pause,
    /// To this place, exactly. What he looks for himself is never skipped (R1).
    Jump {
        to_ms: u32,
    },
    Speed(Speed),
    Quality(Quality),
    /// `None` switches them off (R7).
    Captions(Option<CaptionTrack>),
    /// Back to the part that was skipped last. It is not skipped again, in this video and for ever (R3).
    GoBack,
    /// The screen is dark. The sound goes on, and nothing is decoded or loaded for the picture.
    SoundOnly(bool),
    /// He leaves the video. The place is saved.
    Stop,
}

/// Something without which the video still plays (R4).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Extra {
    /// Nothing is skipped in this video.
    Skipping,
    Captions,
    /// What he does here is not saved: the place, or a part that he keeps.
    Saving,
    /// The sharper or smaller picture that he asked for. The one before it stays.
    Quality,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event {
    /// The first picture is there, or another one after [`Command::Quality`] and [`Command::SoundOnly`].
    Opened {
        length_ms: u32,
        /// What [`Command::Quality`] can choose, the sharpest first.
        lines: Vec<u32>,
        /// What plays now. `None` for sound only.
        now: Option<u32>,
    },
    /// Once a second, and at once after every change.
    Playing { at_ms: u32 },
    /// He paused, or jumped while it was paused.
    Paused { at_ms: u32 },
    /// The stream is late. It goes on by itself.
    Waiting { at_ms: u32 },
    /// The parts that are skipped when the video plays into them, in order: once they are known, and again after
    /// [`Command::GoBack`]. Nothing comes when nobody marked any.
    WillSkip(Vec<Part>),
    /// [`Command::GoBack`] undoes this.
    Skipped {
        from_ms: u32,
        to_ms: u32,
        kind: PartKind,
    },
    /// What stands on the picture from now on.
    Caption(Option<String>),
    /// The video is over, and nothing else starts (D17).
    Ended,
    /// One small line. The video goes on.
    Without { what: Extra, why: Trouble },
    /// The video does not go on. [`Command::Play`] tries again from the same place.
    Trouble(Trouble),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_speed_stays_between_a_half_and_two() {
        let speeds =
            [0, 49, 50, 125, 200, 201, 400].map(|speed| Speed::percent(speed).as_percent());
        assert_eq!(speeds, [50, 50, 50, 125, 200, 200, 200]);
    }
}
