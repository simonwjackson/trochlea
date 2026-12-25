//! Where the player gets a video from. On the way the app learns what the screen wants to know about it.

use std::{
    fmt,
    sync::{Arc, Mutex, PoisonError},
};

use trochlea_core::{Trouble, Video, VideoId};
use trochlea_player::Sources;
use trochlea_stream::{Outside, Stream, Streams};
use trochlea_youtube::{CaptionLine, CaptionTrack, Known, Part, YouTube};

use crate::world::World;

/// yt-dlp, unpacked when somebody needs it. That takes some seconds after an update of the app, and the first page must
/// not wait for it.
pub struct LateStreams {
    world: World,
    youtube: YouTube,
    open: Mutex<Option<Arc<Streams>>>,
}

impl fmt::Debug for LateStreams {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("LateStreams")
    }
}

impl LateStreams {
    pub fn new(world: World, youtube: YouTube) -> Self {
        Self {
            world,
            youtube,
            open: Mutex::default(),
        }
    }

    /// # Errors
    /// See [`Streams::open`]. The next call tries again.
    pub fn get(&self) -> Result<Arc<Streams>, Trouble> {
        let mut open = self.open.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(streams) = &*open {
            return Ok(streams.clone());
        }
        let (clock, turn, visitor) = (
            self.world.clock.clone(),
            self.youtube.clone(),
            self.youtube.clone(),
        );
        let outside = Outside {
            now: Arc::new(move || clock.now()),
            turn: Arc::new(move |ask| turn.turn_for_streams(ask)),
            visitor: Arc::new(move || visitor.visitor()),
        };
        let kit = self.world.kit.clone();
        let streams = Arc::new(Streams::open(
            &self.world.folders.streams(),
            kit.tools,
            kit.shipped,
            outside,
        )?);
        *open = Some(streams.clone());
        Ok(streams)
    }
}

/// What the app learned while the player looked for a stream.
#[derive(Debug)]
pub enum Learned {
    /// Its page was read before the lookup.
    Page(VideoId, Box<Known>),
    /// The stream is there. The language is that of its sound.
    Stream(VideoId, Option<String>),
}

/// The real sources of the player.
pub struct Learning {
    pub streams: Arc<LateStreams>,
    pub youtube: YouTube,
    pub learned: Box<dyn Fn(Learned) + Send + Sync>,
}

impl Sources for Learning {
    fn stream(&self, video: &VideoId, once_more: bool) -> Result<Stream, Trouble> {
        let streams = self.streams.get()?;
        if self.youtube.visitor().is_none() {
            // A lookup without the id of a visitor is refused more often, and the page of a video brings one.
            match self.youtube.video(video) {
                Ok(known) => (self.learned)(Learned::Page(video.clone(), Box::new(known))),
                Err(Trouble::Offline) => return Err(Trouble::Offline),
                Err(why) => {
                    tracing::info!(%why, "no page, so the lookup goes without a visitor id")
                }
            }
        }
        let stream = if once_more {
            streams.find_by_hand(video)?
        } else {
            streams.find(video)?
        };
        let language = stream
            .sound
            .as_ref()
            .and_then(|sound| sound.language.clone());
        (self.learned)(Learned::Stream(video.clone(), language));
        Ok(stream)
    }

    fn stream_again(&self, video: &VideoId, old: &Stream) -> Result<Stream, Trouble> {
        self.streams.get()?.find_again(video, old)
    }

    fn parts(&self, video: &VideoId) -> Result<Vec<Part>, Trouble> {
        self.youtube.parts_to_skip(video)
    }

    fn captions(&self, track: &CaptionTrack) -> Result<Vec<CaptionLine>, Trouble> {
        self.youtube.captions(track)
    }
}

/// The same video with what its page says. A card has no exact time, and at times no length.
pub fn completed(video: &Video, known: &Known) -> Video {
    Video {
        seconds: video.seconds.or(known.video.seconds),
        published: video.published.or(known.video.published),
        channel: if video.channel.name.is_empty() {
            known.video.channel.clone()
        } else {
            video.channel.clone()
        },
        ..video.clone()
    }
}
