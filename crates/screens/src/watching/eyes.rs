//! Whether somebody sees the video. A Wayland desktop does not say that a window is hidden, or that the screen is dark. It
//! only stops asking the window to draw. So a video that plays without a single drawing is one that nobody sees: its sound
//! goes on, and its picture costs nothing any more.

use jiff::{SignedDuration, Timestamp};

/// Without a drawing for so long, nobody sees it. A busy moment is shorter.
const UNSEEN: SignedDuration = SignedDuration::from_secs(3);

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Eyes {
    /// How often the window was drawn, the last time that somebody asked.
    drawn: u64,
    /// Since when the video plays without a drawing.
    since: Option<Timestamp>,
    /// Only the sound plays now.
    shut: bool,
}

impl Eyes {
    /// The player said that the video plays. True when only its sound shall go on.
    pub fn plays(&mut self, drawn: u64, now: Timestamp) -> bool {
        if drawn != self.drawn {
            self.drawn = drawn;
            self.since = None;
            return false;
        }
        let since = *self.since.get_or_insert(now);
        let shuts = !self.shut && now.duration_since(since) >= UNSEEN;
        self.shut |= shuts;
        shuts
    }

    /// It pauses, ends, or is another video.
    pub const fn rests(&mut self) {
        self.since = None;
    }

    /// The window is drawn again. True when the picture has to come back.
    pub fn opens(&mut self) -> bool {
        self.since = None;
        std::mem::take(&mut self.shut)
    }

    pub const fn are_shut(&self) -> bool {
        self.shut
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(seconds: i64) -> Timestamp {
        Timestamp::UNIX_EPOCH + SignedDuration::from_secs(seconds)
    }

    #[test]
    fn a_video_that_nobody_sees_goes_on_with_its_sound() {
        let mut eyes = Eyes::default();
        assert!(!eyes.plays(5, at(0)), "it was drawn");
        // The player speaks once a second, and nothing is drawn.
        let shuts: Vec<bool> = (1..8).map(|second| eyes.plays(5, at(second))).collect();
        assert_eq!(shuts, [false, false, false, true, false, false, false]);
        assert!(eyes.opens() && !eyes.opens(), "it comes back once");
    }

    #[test]
    fn a_video_that_is_drawn_or_rests_keeps_its_picture() {
        let mut eyes = Eyes::default();
        assert!(
            (0..20).all(|second| !eyes.plays(second + 1, at(i64::try_from(second).unwrap_or(0))))
        );
        let mut eyes = Eyes::default();
        for second in 0..2 {
            eyes.plays(0, at(second));
        }
        // He paused for an hour. That was no time without eyes.
        eyes.rests();
        assert!(!eyes.plays(0, at(3600)) && !eyes.plays(0, at(3602)));
    }
}
