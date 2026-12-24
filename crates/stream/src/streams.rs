//! The one door to yt-dlp.

use std::{
    collections::HashMap,
    fmt,
    path::Path,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    thread,
    time::Duration,
};

use jiff::{SignedDuration, Timestamp};
use trochlea_core::{Trouble, VideoId};

use crate::{
    answer::{Read, read},
    ask::Tools,
    errors::Fault,
    part::{Part, Shipped, Version},
    refusals::{Asker, Refusals},
    stream::Stream,
};

/// Tells the time.
pub type Now = Arc<dyn Fn() -> Timestamp + Send + Sync>;

/// Runs something that asks YouTube when it is its turn among all requests of the app.
pub type Turn = Arc<dyn Fn(&mut dyn FnMut()) -> Result<(), Trouble> + Send + Sync>;

/// What comes from the rest of the app.
#[derive(Clone)]
pub struct Outside {
    pub now: Now,
    pub turn: Turn,
    /// The visitor id that the app keeps. `None`: there is none yet, and yt-dlp makes one for each lookup.
    pub visitor: Arc<dyn Fn() -> Option<String> + Send + Sync>,
}

impl fmt::Debug for Outside {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Outside")
    }
}

/// An address that ends sooner than this is not given out again: the video may be longer.
const LEFT_AT_LEAST: SignedDuration = SignedDuration::from_mins(30);
/// YouTube holds some addresses back for a few seconds. Nobody waits longer than this for one.
const HELD_BACK_AT_MOST: SignedDuration = SignedDuration::from_secs(20);

/// Finds streams. Every call may take ten seconds and more, so never call it from the screen's thread.
#[derive(Debug)]
pub struct Streams {
    pub(crate) part: Part,
    pub(crate) refusals: Refusals,
    pub(crate) outside: Outside,
    /// One lookup at a time.
    pub(crate) asking: Mutex<()>,
    /// Only in memory. On the disk they would say what he looked at and did not play (D31), and where he is.
    found: Mutex<HashMap<VideoId, Stream>>,
}

impl Streams {
    /// `folder` belongs to this part alone. The first start unpacks the shipped version, which takes some seconds.
    ///
    /// # Errors
    /// [`Trouble::Disk`], and [`Trouble::Changed`] when no version starts here.
    pub fn open(
        folder: &Path,
        tools: Tools,
        shipped: Shipped,
        outside: Outside,
    ) -> Result<Self, Trouble> {
        // Without it yt-dlp goes on in silence, and finds addresses that end after a megabyte.
        if !tools.quickjs.is_file() {
            return Err(Trouble::Disk {
                why: "QuickJS is missing".to_owned(),
            });
        }
        Ok(Self {
            part: Part::open(folder, tools, shipped)?,
            refusals: Refusals::open(folder),
            outside,
            asking: Mutex::new(()),
            found: Mutex::default(),
        })
    }

    /// The version of yt-dlp in use, for the page that says what the app is made of.
    #[must_use]
    pub fn version(&self) -> Option<Version> {
        self.part.state().current
    }

    /// Finds what there is to play of a video. An answer that still holds is given again without a lookup.
    ///
    /// # Errors
    /// [`Trouble::Refused`] when YouTube refuses, or has refused a short time ago. Nobody asks again before that time.
    /// [`Trouble::Changed`] when yt-dlp finds nothing: call [`Self::update`] with
    /// [`Occasion::LookupsFail`](crate::Occasion::LookupsFail) then. See [`Trouble`] for the others.
    pub fn find(&self, video: &VideoId) -> Result<Stream, Trouble> {
        self.get(video, Asker::App, None)
    }

    /// The same, after he pressed "try once more" during a pause. It works once for each pause.
    ///
    /// # Errors
    /// As [`Self::find`].
    pub fn find_by_hand(&self, video: &VideoId) -> Result<Stream, Trouble> {
        self.get(video, Asker::Hand, None)
    }

    /// Finds fresh addresses, because the stream server refused those of `old`. Picture and sound fail together, and
    /// the second one to ask gets the answer of the first.
    ///
    /// # Errors
    /// As [`Self::find`].
    pub fn find_again(&self, video: &VideoId, old: &Stream) -> Result<Stream, Trouble> {
        self.get(video, Asker::App, Some(old))
    }

    fn get(
        &self,
        video: &VideoId,
        asker: Asker,
        refused: Option<&Stream>,
    ) -> Result<Stream, Trouble> {
        if let Some(stream) = self.known(video, refused) {
            return Ok(stream);
        }
        let _one = self.asking();
        if let Some(stream) = self.known(video, refused) {
            return Ok(stream);
        }
        self.refusals
            .check(asker, (self.outside.now)())
            .map_err(|until| Trouble::Refused { until })?;
        let current = self.version().ok_or(Trouble::NotFound)?;
        let mut answer = self.look_up(&current, video)?;
        if matches!(answer, Err(Fault::Unclear(_))) && !self.part.starts(&current) {
            self.part.repair()?;
            let current = self.version().ok_or(Trouble::NotFound)?;
            answer = self.look_up(&current, video)?;
        }
        let stream = self.settle(asker, answer)?;
        self.found().insert(video.clone(), stream.clone());
        Ok(stream)
    }

    pub(crate) fn asking(&self) -> MutexGuard<'_, ()> {
        self.asking.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn found(&self) -> MutexGuard<'_, HashMap<VideoId, Stream>> {
        self.found.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn known(&self, video: &VideoId, refused: Option<&Stream>) -> Option<Stream> {
        let now = (self.outside.now)();
        let mut found = self.found();
        found.retain(|_, stream| stream.expires.duration_since(now) > LEFT_AT_LEAST);
        found
            .get(video)
            .filter(|stream| refused.is_none_or(|old| stream.found > old.found))
            .cloned()
    }

    /// One lookup with one version, when it is its turn. The outer error is about the turn.
    pub(crate) fn look_up(
        &self,
        version: &Version,
        video: &VideoId,
    ) -> Result<Result<Read, Fault>, Trouble> {
        let visitor = (self.outside.visitor)();
        let now = || (self.outside.now)();
        let mut answer = None;
        (self.outside.turn)(&mut || {
            answer = Some(self.part.with(version, |program| {
                program.look_up(video, visitor.as_deref(), |printed| read(printed, now()))
            }));
        })?;
        self.part.sweep_players();
        Ok(answer.unwrap_or(Err(Fault::Clear(Trouble::NotAnswering))))
    }

    /// Remembers a refusal, or that there is none any more, and waits until YouTube lets the addresses go.
    pub(crate) fn settle(
        &self,
        asker: Asker,
        answer: Result<Read, Fault>,
    ) -> Result<Stream, Trouble> {
        let now = (self.outside.now)();
        let read = answer.map_err(|fault| match fault.trouble() {
            Some(trouble) => trouble,
            None => Trouble::Refused {
                until: self.refusals.refused(asker, now),
            },
        })?;
        self.refusals.over();
        let held_back = read.ready.duration_since(now).min(HELD_BACK_AT_MOST);
        if let Ok(held_back) = Duration::try_from(held_back) {
            thread::sleep(held_back);
        }
        Ok(read.stream)
    }

    /// Reads YouTube's current player once, so that the next lookup takes two seconds and not ten. It asks for no
    /// video, so it may run in the night (D48).
    ///
    /// # Errors
    /// See [`Trouble`]. Nothing depends on this: a lookup then does the same work itself.
    pub fn prepare(&self) -> Result<(), Trouble> {
        let _one = self.asking();
        let current = self.version().ok_or(Trouble::NotFound)?;
        let mut answer = Ok(());
        (self.outside.turn)(&mut || {
            answer = self.part.with(&current, |program| program.prepare());
        })?;
        self.part.sweep_players();
        answer.map_err(|fault| fault.trouble().unwrap_or(Trouble::NotAnswering))
    }

    /// Goes back to the version before this one, at once.
    ///
    /// # Errors
    /// [`Trouble::NotFound`] when there is none, and [`Trouble::Disk`].
    pub fn go_back(&self) -> Result<Version, Trouble> {
        self.part.go_back()
    }
}
