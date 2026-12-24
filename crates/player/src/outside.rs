//! What the player asks of the rest of the app: where streams come from, and what is kept.

use std::sync::Arc;

use trochlea_core::{Trouble, Video, VideoId};
use trochlea_library::Library;
use trochlea_stream::{Stream, Streams};
use trochlea_youtube::{CaptionLine, CaptionTrack, Clock, Part, YouTube};

/// Where everything about a video comes from. Every call may take long, and the player never waits for one.
pub trait Sources: Send + Sync + 'static {
    /// `once_more`: he asked for it by hand after a refusal.
    ///
    /// # Errors
    /// See [`Streams::find`].
    fn stream(&self, video: &VideoId, once_more: bool) -> Result<Stream, Trouble>;

    /// Fresh addresses, because those of `old` are refused.
    ///
    /// # Errors
    /// See [`Streams::find_again`].
    fn stream_again(&self, video: &VideoId, old: &Stream) -> Result<Stream, Trouble>;

    /// # Errors
    /// See [`YouTube::parts_to_skip`].
    fn parts(&self, video: &VideoId) -> Result<Vec<Part>, Trouble>;

    /// # Errors
    /// See [`YouTube::captions`].
    fn captions(&self, track: &CaptionTrack) -> Result<Vec<CaptionLine>, Trouble>;
}

/// The real ones.
#[derive(Clone, Debug)]
pub struct Web {
    pub streams: Arc<Streams>,
    pub youtube: YouTube,
}

impl Sources for Web {
    fn stream(&self, video: &VideoId, once_more: bool) -> Result<Stream, Trouble> {
        if once_more {
            self.streams.find_by_hand(video)
        } else {
            self.streams.find(video)
        }
    }

    fn stream_again(&self, video: &VideoId, old: &Stream) -> Result<Stream, Trouble> {
        self.streams.find_again(video, old)
    }

    fn parts(&self, video: &VideoId) -> Result<Vec<Part>, Trouble> {
        self.youtube.parts_to_skip(video)
    }

    fn captions(&self, track: &CaptionTrack) -> Result<Vec<CaptionLine>, Trouble> {
        self.youtube.captions(track)
    }
}

/// What the player asks of the library: four of its calls. The time is added by whoever implements this.
pub trait Kept: Send + Sync + 'static {
    /// The second where he stopped (D47).
    ///
    /// # Errors
    /// When the library cannot be read. The video then begins at its start.
    fn place(&self, video: &VideoId) -> Result<Option<u32>, Trouble>;

    /// The parts that he wants to see (R3), in milliseconds.
    ///
    /// # Errors
    /// As above. Then nothing counts as kept.
    fn kept_parts(&self, video: &VideoId) -> Result<Vec<(u32, u32)>, Trouble>;

    /// # Errors
    /// When it was not saved.
    fn played_to(&self, video: &Video, seconds: u32) -> Result<(), Trouble>;

    /// # Errors
    /// When it was not saved.
    fn do_not_skip(&self, video: &VideoId, from_ms: u32, to_ms: u32) -> Result<(), Trouble>;
}

/// The real library, with the time of each save.
#[derive(Clone, Debug)]
pub struct InLibrary {
    pub library: Arc<Library>,
    pub clock: Arc<dyn Clock>,
}

impl Kept for InLibrary {
    fn place(&self, video: &VideoId) -> Result<Option<u32>, Trouble> {
        self.library.place(video)
    }

    fn kept_parts(&self, video: &VideoId) -> Result<Vec<(u32, u32)>, Trouble> {
        self.library.kept_parts(video)
    }

    fn played_to(&self, video: &Video, seconds: u32) -> Result<(), Trouble> {
        self.library.played_to(video, seconds, self.clock.now())
    }

    fn do_not_skip(&self, video: &VideoId, from_ms: u32, to_ms: u32) -> Result<(), Trouble> {
        self.library.do_not_skip(video, from_ms, to_ms)
    }
}
