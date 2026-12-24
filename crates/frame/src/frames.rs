//! The place between the player and the screen. It holds one frame: the newest.

use std::{
    fmt,
    sync::{
        Arc, Mutex, MutexGuard, PoisonError,
        atomic::{AtomicBool, AtomicU64, Ordering::SeqCst},
    },
};

use crate::frame::Frame;

/// What the screen has to do next.
#[derive(Debug)]
pub enum Next {
    /// Draw this from now on.
    Show(Frame),
    /// The picture is gone, for sound only or after the end. Let go of every frame: the decoder wants its buffers.
    Nothing,
}

struct Shared {
    next: Mutex<Option<Next>>,
    /// A redraw was asked for and has not come yet.
    asked: AtomicBool,
    wake: Box<dyn Fn() + Send + Sync>,
    shown: AtomicU64,
    missed: AtomicU64,
    unpaintable: AtomicBool,
}

/// A clone is the same place.
#[derive(Clone)]
pub struct Frames(Arc<Shared>);

impl fmt::Debug for Frames {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Frames")
            .field("shown", &self.shown())
            .field("missed", &self.missed())
            .finish_non_exhaustive()
    }
}

impl Frames {
    /// `wake` asks the screen for a redraw, from any thread. It is called once until the redraw has come.
    pub fn new(wake: impl Fn() + Send + Sync + 'static) -> Self {
        Self(Arc::new(Shared {
            next: Mutex::new(None),
            asked: AtomicBool::new(false),
            wake: Box::new(wake),
            shown: AtomicU64::new(0),
            missed: AtomicU64::new(0),
            unpaintable: AtomicBool::new(false),
        }))
    }

    fn next(&self) -> MutexGuard<'_, Option<Next>> {
        self.0.next.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn put(&self, next: Next) {
        let before = self.next().replace(next);
        // Dropped here and not under the lock: giving a buffer back may take the decoder a moment.
        if matches!(before, Some(Next::Show(_))) {
            self.0.missed.fetch_add(1, SeqCst);
        }
        drop(before);
        if !self.0.asked.swap(true, SeqCst) {
            (self.0.wake)();
        }
    }

    /// The player has a frame whose time has come.
    pub fn show(&self, frame: Frame) {
        self.put(Next::Show(frame));
    }

    /// The player goes to another place. A frame that still waits is of the old one, and nobody shall see it any more.
    /// What is on the screen stays there until the next one comes.
    pub fn take_back(&self) {
        let mut next = self.next();
        let old = next.take_if(|next| matches!(next, Next::Show(_)));
        drop(next);
        drop(old);
    }

    /// The player has no picture any more.
    pub fn nothing(&self) {
        self.put(Next::Nothing);
    }

    /// The screen draws now. `None`: nothing new since the last time.
    #[must_use]
    pub fn take(&self) -> Option<Next> {
        // Before the look, so that a frame that comes right after it asks again.
        self.0.asked.store(false, SeqCst);
        let next = self.next().take();
        if matches!(next, Some(Next::Show(_))) {
            self.0.shown.fetch_add(1, SeqCst);
        }
        next
    }

    /// The screen cannot draw frames of the chip. The player then decodes with the processor.
    pub fn cannot_paint(&self) {
        self.0.unpaintable.store(true, SeqCst);
    }

    /// Whether the screen said so since the last time somebody asked.
    #[must_use]
    pub fn take_cannot_paint(&self) -> bool {
        self.0.unpaintable.swap(false, SeqCst)
    }

    /// How many frames the screen took.
    #[must_use]
    pub fn shown(&self) -> u64 {
        self.0.shown.load(SeqCst)
    }

    /// How many frames were replaced before the screen took them.
    #[must_use]
    pub fn missed(&self) -> u64 {
        self.0.missed.load(SeqCst)
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::frame::{Colour, Matrix, Pixels, Plane};

    fn frame(at_ms: u64) -> Frame {
        Frame {
            width: 2,
            height: 2,
            colour: Colour {
                matrix: Matrix::Bt709,
                full_range: false,
            },
            pixels: Pixels::Memory {
                bytes: Box::new([0_u8; 6]),
                planes: [(0, 2), (4, 1), (5, 1)].map(|(offset, stride)| Plane { offset, stride }),
            },
            at_ms,
        }
    }

    fn counted() -> (Frames, Arc<AtomicU64>) {
        let asked = Arc::new(AtomicU64::new(0));
        let count = asked.clone();
        let frames = Frames::new(move || {
            count.fetch_add(1, SeqCst);
        });
        (frames, asked)
    }

    #[test]
    fn a_slow_screen_gets_the_newest_frame_and_one_request() {
        let (frames, asked) = counted();
        for at in [0, 16, 33] {
            frames.show(frame(at));
        }
        assert_eq!(asked.load(SeqCst), 1);
        assert!(matches!(frames.take(), Some(Next::Show(frame)) if frame.at_ms == 33));
        assert!(frames.take().is_none());
        assert_eq!((frames.shown(), frames.missed()), (1, 2));
        frames.show(frame(50));
        assert_eq!(asked.load(SeqCst), 2, "after the redraw it asks again");
    }

    #[test]
    fn the_last_word_counts_when_the_picture_goes() {
        let (frames, _) = counted();
        frames.show(frame(0));
        frames.nothing();
        assert!(matches!(frames.take(), Some(Next::Nothing)));
    }

    #[test]
    fn a_frame_of_an_old_place_is_taken_back_and_a_missing_picture_is_not() {
        let (frames, asked) = counted();
        frames.show(frame(0));
        frames.take_back();
        assert!(frames.take().is_none());
        frames.nothing();
        frames.take_back();
        assert!(matches!(frames.take(), Some(Next::Nothing)));
        frames.show(frame(16));
        assert_eq!(asked.load(SeqCst), 3, "and the screen is still asked");
    }

    #[test]
    fn the_player_hears_once_that_the_screen_cannot_paint() {
        let (frames, _) = counted();
        assert!(!frames.take_cannot_paint());
        frames.cannot_paint();
        assert!(frames.take_cannot_paint());
        assert!(!frames.take_cannot_paint());
    }
}
