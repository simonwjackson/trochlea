//! The handle that the app holds.

use std::{
    sync::{Arc, mpsc},
    thread::{self, JoinHandle},
    time::Duration,
};

use trochlea_core::{Trouble, VideoId};
use trochlea_frame::Frames;

use crate::{
    decoder::{Decode, Decoders},
    director::{Director, Order, Stagehands},
    find::Finder,
    messages::{Command, Event, Open},
    outside::{Kept, Sources},
    pipeline::SoundTo,
    reader::Reading,
};

/// A decoder that has all it needs and gives nothing for so long hangs. Some do, without an error.
const PATIENCE: Duration = Duration::from_secs(10);

/// How the player is set up. It stays like this while the app runs.
#[derive(Clone, Debug)]
pub struct Setup {
    pub sound_to: SoundTo,
    /// From 0 to 1, on top of the setting of the system, which never changes.
    pub volume: f64,
    pub decode: Decode,
}

impl Default for Setup {
    fn default() -> Self {
        Self {
            sound_to: SoundTo::Speaker,
            volume: 1.0,
            decode: Decode::Best,
        }
    }
}

/// What nobody outside has to know. The tests read in small pieces, and wait longer.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Inside {
    pub reading: Reading,
    pub patience: Duration,
}

impl Default for Inside {
    fn default() -> Self {
        Self {
            reading: Reading::default(),
            patience: PATIENCE,
        }
    }
}

/// Plays one video at a time. No call waits for anything, except [`Player::forget`] and [`Player::finish`].
///
/// Dropping it saves the place and ends the video.
#[derive(Debug)]
pub struct Player {
    orders: mpsc::Sender<Order>,
    thread: Option<JoinHandle<()>>,
}

impl Player {
    /// The frames go to `frames`, and everything else that happens to `tell`, from the player's own thread.
    ///
    /// The first start on a computer takes a second or two, because GStreamer looks at its plugins. It writes what it
    /// found into the file that `GST_REGISTRY` names.
    ///
    /// # Errors
    /// [`Trouble::DoesNotPlay`] when GStreamer does not start.
    pub fn new(
        setup: Setup,
        sources: Arc<dyn Sources>,
        kept: Arc<dyn Kept>,
        frames: Frames,
        tell: impl FnMut(Event) + Send + 'static,
    ) -> Result<Self, Trouble> {
        gst::init().map_err(|why| Trouble::DoesNotPlay {
            why: format!("GStreamer does not start: {why}"),
        })?;
        let decoders = Decoders::of_this_computer(setup.decode);
        let inside = Inside::default();
        Ok(Self::begin(
            setup, inside, decoders, sources, kept, frames, tell,
        ))
    }

    pub(crate) fn begin(
        setup: Setup,
        inside: Inside,
        decoders: Decoders,
        sources: Arc<dyn Sources>,
        kept: Arc<dyn Kept>,
        frames: Frames,
        tell: impl FnMut(Event) + Send + 'static,
    ) -> Self {
        let (orders, received) = mpsc::channel();
        let director = Director::new(Stagehands {
            finder: Finder {
                sources,
                decoders: Arc::new(decoders),
                reading: inside.reading,
            },
            kept,
            frames,
            tell: Box::new(tell),
            orders: orders.clone(),
            sound_to: setup.sound_to,
            volume: setup.volume,
            patience: inside.patience,
        });
        let thread = thread::spawn(move || director.run(&received));
        Self {
            orders,
            thread: Some(thread),
        }
    }

    /// Plays this video, and leaves the one before it.
    pub fn open(&self, open: Open) {
        self.order(Order::Open(Box::new(open)));
    }

    pub fn send(&self, command: Command) {
        self.order(Order::Do(command));
    }

    /// He deletes a video from his history (D31). Call this before `forget` of the library. When the video is open, it
    /// ends, and nothing of it is saved after this call has come back. This call waits, for a moment.
    pub fn forget(&self, video: &VideoId) {
        self.and_wait(|done| Order::Forget(video.clone(), done));
    }

    /// Comes back when everything that it was told before is done. After [`Command::Stop`] the place is saved then, and
    /// the app may end. This call waits, for a moment.
    pub fn finish(&self) {
        self.and_wait(Order::Finish);
    }

    fn and_wait(&self, order: impl FnOnce(mpsc::Sender<()>) -> Order) {
        let (done, wait) = mpsc::channel();
        self.order(order(done));
        // An error means that the player's thread is gone, and then nothing is saved either.
        let _ = wait.recv();
    }

    fn order(&self, order: Order) {
        if self.orders.send(order).is_err() {
            tracing::error!("the player's thread is gone");
        }
    }
}

impl Drop for Player {
    fn drop(&mut self) {
        self.order(Order::Close);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

#[cfg(test)]
#[path = "player_tests.rs"]
mod tests;
