//! Prepares pictures while he looks at a page. What is in the light goes first, then the page he opened last.

use std::{
    collections::{BTreeMap, BTreeSet, VecDeque},
    panic::{AssertUnwindSafe, catch_unwind},
    sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError, mpsc::Sender},
    thread,
    time::{Duration, Instant},
};

use trochlea_core::{Trouble, VideoId};
use trochlea_screens::messages::Tell;
use trochlea_youtube::YouTube;

use super::Word;
use crate::{album::Album, disk::refused};

/// Each one takes a core for about half a second for each picture.
const AT_ONCE: usize = 2;
/// He left these pages long ago.
const PAGES: usize = 3;
/// When nobody wants a picture for so long, the models go out of the memory.
const REST: Duration = Duration::from_secs(60);
const NOT_AGAIN_FOR: Duration = Duration::from_secs(30);
const NEVER_AGAIN: Duration = Duration::from_secs(24 * 60 * 60);

#[derive(Debug, Default)]
struct Wanted {
    now: Vec<VideoId>,
    /// The page he opened last stands first.
    pages: VecDeque<VecDeque<VideoId>>,
    making: BTreeSet<VideoId>,
    /// Those without a picture, and when to try again.
    without: BTreeMap<VideoId, Instant>,
    working: bool,
    closed: bool,
}

impl Wanted {
    fn next(&mut self) -> Option<VideoId> {
        loop {
            let next = self.now.pop().or_else(|| {
                self.pages.retain(|page| !page.is_empty());
                self.pages.front_mut()?.pop_front()
            })?;
            let too_soon = |again: &Instant| *again > Instant::now();
            if !self.making.contains(&next) && !self.without.get(&next).is_some_and(too_soon) {
                self.making.insert(next.clone());
                return Some(next);
            }
        }
    }
}

struct Shared {
    album: Arc<Album>,
    youtube: YouTube,
    words: Sender<Word>,
    wanted: Mutex<Wanted>,
    more: Condvar,
}

/// Dropping it ends the work.
pub(crate) struct Painters(Arc<Shared>);

impl Painters {
    pub fn new(album: Arc<Album>, youtube: YouTube, words: Sender<Word>) -> Self {
        Self(Arc::new(Shared {
            album,
            youtube,
            words,
            wanted: Mutex::default(),
            more: Condvar::new(),
        }))
    }

    /// The pictures of a page, from top to bottom.
    pub fn want(&self, videos: VecDeque<VideoId>) {
        if videos.is_empty() {
            return;
        }
        let mut wanted = self.0.wanted();
        wanted.pages.push_front(videos);
        wanted.pages.truncate(PAGES);
        self.start(wanted);
    }

    /// The light is on this one.
    pub fn now(&self, video: VideoId) {
        let mut wanted = self.0.wanted();
        wanted.now.retain(|other| *other != video);
        wanted.now.push(video);
        self.start(wanted);
    }

    pub fn close(&self) {
        self.0.wanted().closed = true;
        self.0.more.notify_all();
    }

    fn start(&self, mut wanted: MutexGuard<'_, Wanted>) {
        if !std::mem::replace(&mut wanted.working, true) {
            for _ in 0..AT_ONCE {
                let shared = self.0.clone();
                thread::spawn(move || shared.work());
            }
        }
        drop(wanted);
        self.0.more.notify_all();
    }
}

impl Drop for Painters {
    fn drop(&mut self) {
        self.close();
    }
}

impl Shared {
    fn wanted(&self) -> MutexGuard<'_, Wanted> {
        self.wanted.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn work(&self) {
        while let Some(video) = self.next() {
            let made = catch_unwind(AssertUnwindSafe(|| self.album.make(&video, &self.youtube)))
                .unwrap_or_else(|_| Err(refused(&"a part of the app broke off")));
            let mut wanted = self.wanted();
            wanted.making.remove(&video);
            match made {
                Ok(picture) => {
                    wanted.without.remove(&video);
                    let tell = move |middle: &mut super::Middle| {
                        middle.tell(Tell::Picture(video, picture));
                    };
                    let _ = self.words.send(Word::Do(Box::new(tell)));
                }
                Err(why) => {
                    tracing::info!(%why, "a video has no picture");
                    let pause = if why == Trouble::NotFound {
                        NEVER_AGAIN
                    } else {
                        NOT_AGAIN_FOR
                    };
                    if why == Trouble::Offline {
                        // The others would fail too. They come with the next look at their page.
                        wanted.pages.clear();
                    }
                    wanted.without.insert(video, Instant::now() + pause);
                }
            }
        }
    }

    /// Waits for the next one. `None` when the app ends.
    fn next(&self) -> Option<VideoId> {
        let mut wanted = self.wanted();
        loop {
            if wanted.closed {
                return None;
            }
            if let Some(next) = wanted.next() {
                return Some(next);
            }
            let (back, timeout) = self
                .more
                .wait_timeout(wanted, REST)
                .unwrap_or_else(PoisonError::into_inner);
            wanted = back;
            if timeout.timed_out() && wanted.making.is_empty() {
                self.album.rest();
            }
        }
    }
}
