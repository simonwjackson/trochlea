//! Decides what happens next. It has a thread of its own, takes one order after another, and never waits for the
//! network.
//!
//! ```text
//! nothing -> finding -> showing: settling -> steady <-> dry -> ended
//!                                    ^---- a jump ---'
//! ```

use std::{
    sync::{
        Arc,
        mpsc::{Receiver, RecvTimeoutError, Sender},
    },
    thread,
    time::{Duration, Instant},
};

use trochlea_core::{Trouble, Video, VideoId};
use trochlea_frame::Frames;
use trochlea_stream::Stream;
use trochlea_youtube::{Part, usable_parts};

use crate::{
    captions::Captions,
    choice::lines,
    find::{Answer, Finder, Found, PictureLine},
    messages::{Command, Event, Extra, Open, Quality, Speed},
    outside::Kept,
    pipeline::{Broken, Held, Lines, Show, SoundTo, Word},
    place::PlaceKeeper,
    skip::Skipper,
};

/// How often it looks where the video is, while it plays or gets ready.
const LOOK: Duration = Duration::from_millis(200);
/// How often it looks while nothing moves. Only the screen can have something to say then.
const LOOK_AT_REST: Duration = Duration::from_secs(1);
/// GStreamer waits for bytes this long, and the pipeline pauses. The queues still hold sound then, so sound and picture
/// stop together, and go on together.
const DRY: Duration = Duration::from_millis(1200);
/// A second between two events that say where the video is.
const TELL: Duration = Duration::from_secs(1);
/// What is left of a video after a part is no more than the last frame.
const REST_MS: u32 = 500;
/// A pipeline that broke is put together again once in this time.
const AGAIN: Duration = Duration::from_secs(30);

/// Everything the director hears.
#[derive(Debug)]
pub(crate) enum Order {
    Open(Box<Open>),
    Do(Command),
    /// From a thread that waited for the network, with the number of its job.
    Came(u64, Box<Answer>),
    /// From a pipeline, with its number.
    Said(u64, Word),
    /// He deletes a video. The answer comes when nothing of it will be saved any more.
    Forget(VideoId, Sender<()>),
    /// Somebody waits until everything before this is done.
    Finish(Sender<()>),
    Close,
}

/// What stays the same while the app runs.
pub(crate) struct Stagehands {
    pub finder: Finder,
    pub kept: Arc<dyn Kept>,
    pub frames: Frames,
    pub tell: Box<dyn FnMut(Event) + Send>,
    pub orders: Sender<Order>,
    pub sound_to: SoundTo,
    pub volume: f64,
    /// So long without a first frame, and the decoder hangs.
    pub patience: Duration,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Wants {
    Play,
    Pause,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Is {
    /// The stream is looked for, or another picture. There is no pipeline.
    Finding,
    /// GStreamer gets ready after a start or a jump. `then`: it has to go there next.
    Settling {
        then: Option<u32>,
    },
    Steady,
    /// The streams ran dry, and the pipeline waits for them.
    Dry,
    Ended,
    /// It does not go on. `Play` tries again.
    Broken,
}

/// The numbers of the last jobs. An older answer is dropped.
#[derive(Clone, Copy, Debug, Default)]
struct Jobs {
    stream: u64,
    picture: u64,
    parts: u64,
    captions: u64,
}

/// One video, from the moment he opens it until he leaves.
struct Showing {
    open: Open,
    is: Is,
    wants: Wants,
    /// The last place that is known. After a jump it is the one it went to.
    at_ms: u32,
    length_ms: Option<u32>,
    stream: Option<Stream>,
    /// Before the readers, because fields go in this order: the pipeline comes to rest, and then its readers close.
    show: Option<Show>,
    /// The pipeline has not shown anything yet.
    is_new: bool,
    picture: Option<PictureLine>,
    sound: Option<Held>,
    skipper: Skipper,
    /// What the server said, until the length of the video is known.
    parts: Option<Vec<Part>>,
    captions: Captions,
    place: PlaceKeeper,
    /// When it last said where it is, and whether it said that it waits.
    told: Instant,
    told_waiting: bool,
    /// Since when GStreamer has all it needs and still is not ready.
    ready_since: Instant,
    broke: Option<Instant>,
}

pub(crate) struct Director {
    hands: Stagehands,
    showing: Option<Box<Showing>>,
    speed: Speed,
    quality: Quality,
    /// The screen is dark.
    sound_only: bool,
    /// The quality that the stream was looked for with. He may have changed it since then.
    found_for: Quality,
    next: u64,
    jobs: Jobs,
    /// The number of the pipeline that runs.
    pipeline: u64,
}

impl Showing {
    fn new(open: Open, at_ms: u32, skipper: Skipper) -> Self {
        let now = Instant::now();
        Self {
            open,
            is: Is::Finding,
            wants: Wants::Play,
            at_ms,
            length_ms: None,
            stream: None,
            picture: None,
            sound: None,
            show: None,
            is_new: false,
            skipper,
            parts: None,
            captions: Captions::default(),
            place: PlaceKeeper::new(now),
            told: now,
            told_waiting: false,
            ready_since: now,
            broke: None,
        }
    }

    fn readers(&self) -> impl Iterator<Item = &Held> {
        let picture = self.picture.iter().map(|line| &line.reader);
        picture.chain(self.sound.iter())
    }

    /// How long the hungrier of the two streams has been waiting.
    fn starved(&self) -> Duration {
        self.readers()
            .map(|reader| reader.starved())
            .max()
            .unwrap_or_default()
    }

    fn is_ready(&self) -> bool {
        self.starved().is_zero() && self.readers().all(|reader| reader.is_ready())
    }

    fn trouble(&self) -> Option<Trouble> {
        self.readers().find_map(|reader| reader.trouble())
    }

    /// Asks the pipeline where it is. Right after a jump it may still name the old place, so nothing counts that lies
    /// before the one it went to.
    fn look(&mut self) -> u32 {
        if matches!(self.is, Is::Steady | Is::Dry)
            && let Some(at) = self.show.as_ref().and_then(Show::place)
        {
            self.at_ms = self.at_ms.max(at);
        }
        self.at_ms
    }
}

impl Director {
    pub fn new(hands: Stagehands) -> Self {
        Self {
            hands,
            showing: None,
            speed: Speed::NORMAL,
            quality: Quality::default(),
            sound_only: false,
            found_for: Quality::default(),
            next: 0,
            jobs: Jobs::default(),
            pipeline: 0,
        }
    }

    /// Runs until the player goes.
    pub fn run(mut self, orders: &Receiver<Order>) {
        loop {
            match orders.recv_timeout(self.nap()) {
                Ok(Order::Close) | Err(RecvTimeoutError::Disconnected) => break,
                Ok(order) => self.take(order),
                Err(RecvTimeoutError::Timeout) => {}
            }
            self.look();
        }
        self.leave();
    }

    fn tell(&mut self, event: Event) {
        tracing::trace!(?event, "tell");
        (self.hands.tell)(event);
    }

    fn job(&mut self) -> u64 {
        self.next += 1;
        self.next
    }

    /// Until when nothing can happen by itself. The next part or caption may begin sooner than the next look is due.
    fn nap(&self) -> Duration {
        let Some(showing) = &self.showing else {
            return Duration::from_secs(3600);
        };
        match showing.is {
            Is::Steady if showing.wants == Wants::Play => {}
            Is::Settling { .. } | Is::Dry => return LOOK,
            Is::Steady | Is::Finding | Is::Ended | Is::Broken => return LOOK_AT_REST,
        }
        let at = showing.at_ms;
        let edges = [showing.skipper.next(at), showing.captions.next(at)];
        let soonest = edges.into_iter().flatten().min();
        let away = soonest.map_or(LOOK, |edge| {
            Duration::from_millis((edge - at).into()).div_f64(self.speed.rate())
        });
        let next_word = TELL.saturating_sub(showing.told.elapsed());
        away.min(next_word).clamp(Duration::from_millis(5), LOOK)
    }

    fn take(&mut self, order: Order) {
        match order {
            Order::Open(open) => self.open(*open),
            Order::Do(command) => self.command(command),
            Order::Came(job, answer) => self.came(job, *answer),
            Order::Said(pipeline, word) if pipeline == self.pipeline => self.said(word),
            Order::Forget(video, done) => {
                self.forget(&video);
                let _ = done.send(());
            }
            Order::Finish(done) => {
                let _ = done.send(());
            }
            Order::Said(..) | Order::Close => {}
        }
    }

    // What he does.

    fn open(&mut self, open: Open) {
        self.leave();
        let id = open.video.id.clone();
        let kept = self.hands.kept.kept_parts(&id).unwrap_or_else(|why| {
            tracing::warn!(%why, "the kept parts are not known");
            Vec::new()
        });
        let mut skipper = Skipper::new(kept);
        let at_ms = if let Some(at) = open.from_ms {
            skipper.jumped(at);
            at
        } else {
            let place = self.hands.kept.place(&id).unwrap_or_else(|why| {
                tracing::warn!(%why, "the place is not known");
                None
            });
            let at = place.unwrap_or(0).saturating_mul(1000);
            skipper.resumed(at);
            at
        };
        if open.skip {
            self.jobs.parts = self.job();
            let job = self.jobs.parts;
            let pack = move |answer| Order::Came(job, Box::new(answer));
            self.hands.finder.parts(id, self.hands.orders.clone(), pack);
        }
        self.showing = Some(Box::new(Showing::new(open, at_ms, skipper)));
        self.find();
    }

    /// Looks for the stream of the video that is open.
    fn find(&mut self) {
        self.found_for = self.quality;
        self.jobs.stream = self.job();
        let job = self.jobs.stream;
        let Some(showing) = &mut self.showing else {
            return;
        };
        showing.is = Is::Finding;
        let open = showing.open.clone();
        // One try by hand is one try.
        showing.open.once_more = false;
        let pack = move |answer| Order::Came(job, Box::new(answer));
        self.hands.finder.find(
            open,
            self.quality,
            !self.sound_only,
            self.hands.orders.clone(),
            pack,
        );
        self.waits();
    }

    fn command(&mut self, command: Command) {
        match command {
            Command::Stop => self.leave(),
            Command::Speed(speed) => {
                if self.speed != speed {
                    self.speed = speed;
                    self.jump_to_here();
                }
            }
            Command::Quality(quality) => {
                self.quality = quality;
                self.change_picture();
            }
            Command::SoundOnly(only) => self.sound_only(only),
            Command::Play => self.play(),
            Command::Pause => self.pause(),
            Command::Jump { to_ms } => {
                if let Some(showing) = &mut self.showing {
                    showing.skipper.jumped(to_ms);
                }
                self.jump(to_ms);
            }
            Command::GoBack => self.go_back(),
            Command::Captions(track) => self.captions(track),
        }
    }

    fn play(&mut self) {
        let Some(showing) = &mut self.showing else {
            return;
        };
        showing.wants = Wants::Play;
        match showing.is {
            Is::Ended => {
                showing.skipper.resumed(0);
                self.jump(0);
            }
            Is::Broken => self.find(),
            Is::Steady => {
                if let Some(show) = &showing.show {
                    show.play();
                }
                self.tell_place();
            }
            Is::Finding | Is::Settling { .. } | Is::Dry => {}
        }
    }

    fn pause(&mut self) {
        let Some(showing) = &mut self.showing else {
            return;
        };
        showing.wants = Wants::Pause;
        if showing.is == Is::Dry {
            showing.is = Is::Steady;
        }
        if showing.is == Is::Steady {
            if let Some(show) = &showing.show {
                show.pause();
            }
            let at = showing.look();
            self.keep(at);
            self.tell_place();
        }
    }

    /// He goes away from this video.
    fn leave(&mut self) {
        let Some(mut showing) = self.showing.take() else {
            return;
        };
        let at = showing.look();
        // A video that never showed anything has no new place.
        if showing.length_ms.is_some() && showing.is != Is::Ended {
            self.keep_of(&mut showing, at);
        }
        self.put_away(showing);
    }

    /// He deletes this video from his history. When it is the one that is open, it ends without a save: the save would
    /// bring it back (D31).
    fn forget(&mut self, video: &VideoId) {
        let is_open = |showing: &mut Box<Showing>| showing.open.video.id == *video;
        if let Some(showing) = self.showing.take_if(is_open) {
            self.put_away(showing);
        }
    }

    fn put_away(&mut self, showing: Box<Showing>) {
        // Answers and words that are still on their way belong to nobody now.
        self.jobs = Jobs::default();
        self.pipeline = 0;
        drop(showing);
        self.hands.frames.nothing();
    }

    fn keep(&mut self, at_ms: u32) {
        if let Some(mut showing) = self.showing.take() {
            self.keep_of(&mut showing, at_ms);
            self.showing = Some(showing);
        }
    }

    fn keep_of(&mut self, showing: &mut Showing, at_ms: u32) {
        if showing.place.stops(at_ms, Instant::now()) {
            self.save(&showing.open.video, at_ms);
        }
    }

    fn save(&mut self, video: &Video, at_ms: u32) {
        if let Err(why) = self.hands.kept.played_to(video, at_ms / 1000) {
            self.tell(Event::Without {
                what: Extra::Saving,
                why,
            });
        }
    }

    // Jumps.

    /// Goes to a place. While another jump is under way, only the last one counts.
    fn jump(&mut self, to_ms: u32) {
        let speed = self.speed;
        let Some(showing) = &mut self.showing else {
            return;
        };
        // One millisecond before the end is the end: the last frame, and then it is over.
        let last = showing
            .length_ms
            .map_or(u32::MAX, |length| length.saturating_sub(1));
        let to_ms = to_ms.min(last);
        showing.at_ms = to_ms;
        match (&mut showing.is, &showing.show) {
            (Is::Settling { then }, show) => {
                *then = Some(to_ms);
                if let Some(show) = show {
                    show.go_dark();
                }
            }
            (Is::Steady | Is::Dry | Is::Ended, Some(show)) => {
                showing.is = Is::Settling { then: None };
                showing.ready_since = Instant::now();
                if !show.jump(to_ms, speed) {
                    self.said(Word::Broken(Broken::Something));
                }
            }
            // It begins there when the stream is found.
            _ => {}
        }
    }

    /// The same place again, for another speed.
    fn jump_to_here(&mut self) {
        let Some(showing) = &mut self.showing else {
            return;
        };
        if showing.is != Is::Ended {
            let here = showing.look();
            self.jump(here);
        }
    }

    fn go_back(&mut self) {
        let Some(showing) = &mut self.showing else {
            return;
        };
        let Some(part) = showing.skipper.go_back() else {
            return;
        };
        showing.wants = Wants::Play;
        let left = showing.skipper.will_skip();
        let id = showing.open.video.id.clone();
        self.tell(Event::WillSkip(left));
        if let Err(why) = self.hands.kept.do_not_skip(&id, part.from_ms, part.to_ms) {
            self.tell(Event::Without {
                what: Extra::Saving,
                why,
            });
        }
        self.jump(part.from_ms);
    }

    fn skip(&mut self, part: Part) {
        self.hands_off_captions();
        self.tell(Event::Skipped {
            from_ms: part.from_ms,
            to_ms: part.to_ms,
            kind: part.kind,
        });
        let length = self.showing.as_ref().and_then(|showing| showing.length_ms);
        if length.is_some_and(|length| part.to_ms.saturating_add(REST_MS) >= length) {
            self.end();
        } else {
            self.jump(part.to_ms);
        }
    }

    // The picture.

    /// Another sharpness, another decoder, or the picture again after the screen was dark. What plays goes on until the
    /// new one is ready.
    fn change_picture(&mut self) {
        if self.sound_only {
            return;
        }
        let Some(showing) = &self.showing else { return };
        let Some(stream) = showing.stream.clone() else {
            return; // The stream is still looked for, or comes again. The wish counts then.
        };
        let video = showing.open.video.clone();
        self.jobs.picture = self.job();
        let job = self.jobs.picture;
        let pack = move |answer| Order::Came(job, Box::new(answer));
        self.hands
            .finder
            .picture(video, stream, self.quality, self.hands.orders.clone(), pack);
    }

    fn sound_only(&mut self, only: bool) {
        if self.sound_only == only {
            return;
        }
        self.sound_only = only;
        if !only {
            self.change_picture();
            return;
        }
        self.jobs.picture = 0;
        let Some(showing) = &mut self.showing else {
            return;
        };
        if showing.sound.is_none() && showing.stream.is_some() {
            // Nothing would be left of a silent video.
            self.sound_only = false;
            self.pause();
            return;
        }
        if let Some(show) = &showing.show {
            show.drop_picture();
        }
        showing.picture = None;
        self.hands.frames.nothing();
    }

    // Captions.

    fn captions(&mut self, track: Option<trochlea_youtube::CaptionTrack>) {
        self.hands_off_captions();
        let Some(showing) = &mut self.showing else {
            return;
        };
        showing.captions = Captions::default();
        self.jobs.captions = 0;
        if let Some(track) = track {
            self.jobs.captions = self.job();
            let job = self.jobs.captions;
            let pack = move |answer| Order::Came(job, Box::new(answer));
            self.hands
                .finder
                .captions(track, self.hands.orders.clone(), pack);
        }
    }

    /// Takes the caption off the picture.
    fn hands_off_captions(&mut self) {
        self.tell_caption(u32::MAX);
    }

    // What comes from the network.

    fn came(&mut self, job: u64, answer: Answer) {
        let jobs = self.jobs;
        match answer {
            Answer::Found(found) if job == jobs.stream => self.found(found),
            Answer::Picture(line) if job == jobs.picture => self.line(line),
            Answer::Parts(parts) if job == jobs.parts => self.parts(parts),
            Answer::Captions(lines) if job == jobs.captions => match lines {
                Ok(lines) => {
                    if let Some(showing) = &mut self.showing {
                        showing.captions = Captions::new(lines);
                    }
                }
                Err(why) => self.tell(Event::Without {
                    what: Extra::Captions,
                    why,
                }),
            },
            // Too late. Dropping it closes its readers.
            _ => {}
        }
    }

    fn found(&mut self, found: Result<Found, Trouble>) {
        let found = match found {
            Ok(found) => found,
            Err(why) => return self.breaks(why),
        };
        let Some(showing) = &mut self.showing else {
            return;
        };
        showing.stream = Some(found.stream);
        showing.sound = found.sound;
        showing.picture = found.picture.filter(|_| !self.sound_only);
        let lacks_picture = showing.picture.is_none() && !self.sound_only;
        if lacks_picture {
            // The screen came back while the stream was looked for.
            self.change_picture();
        } else {
            self.build();
            if self.found_for != self.quality {
                self.change_picture();
            }
        }
    }

    fn line(&mut self, line: Result<PictureLine, Trouble>) {
        let Some(showing) = &mut self.showing else {
            return;
        };
        match line {
            Ok(line) => {
                let same = showing.picture.as_ref().is_some_and(|now| {
                    now.picture.id == line.picture.id && now.decoder == line.decoder
                });
                if same && showing.show.is_some() {
                    return;
                }
                showing.look();
                showing.show = None;
                showing.picture = Some(line);
                self.build();
            }
            Err(why) if showing.show.is_some() => self.tell(Event::Without {
                what: Extra::Quality,
                why,
            }),
            Err(why) => self.breaks(why),
        }
    }

    fn parts(&mut self, parts: Result<Vec<Part>, Trouble>) {
        match parts {
            Ok(parts) => {
                if let Some(showing) = &mut self.showing {
                    showing.parts = Some(parts);
                }
                self.know_parts();
            }
            Err(why) => self.tell(Event::Without {
                what: Extra::Skipping,
                why,
            }),
        }
    }

    /// Parts that were marked in another cut of the video are of no use, and only its length tells them apart.
    fn know_parts(&mut self) {
        let Some(showing) = &mut self.showing else {
            return;
        };
        let seconds = (showing.open.video.seconds).or(showing.length_ms.map(|ms| ms / 1000));
        if let Some(seconds) = seconds
            && let Some(parts) = showing.parts.take()
        {
            showing.skipper.know(usable_parts(&parts, seconds));
            let parts = showing.skipper.will_skip();
            if !parts.is_empty() {
                self.tell(Event::WillSkip(parts));
            }
        }
    }

    // The pipeline.

    /// Puts a pipeline together from what was found, and lets it get ready at the place where the video is.
    fn build(&mut self) {
        self.pipeline = self.job();
        let (number, speed) = (self.pipeline, self.speed);
        let orders = self.hands.orders.clone();
        let Some(showing) = &mut self.showing else {
            return;
        };
        showing.show = None;
        // It gets ready at the start of the video, and only then it can jump.
        let begins = showing.at_ms == 0 && speed == Speed::NORMAL;
        let lines = Lines {
            picture: showing
                .picture
                .as_ref()
                .map(|line| (&*line.reader, line.decoder)),
            sound: showing.sound.as_deref(),
            sound_to: &self.hands.sound_to,
            volume: self.hands.volume,
            frames: &self.hands.frames,
            from_the_start: begins,
        };
        let show = Show::build(&lines, move |word| {
            let _ = orders.send(Order::Said(number, word));
        });
        match show {
            Ok(show) => {
                show.pause();
                showing.is = Is::Settling {
                    then: (!begins).then_some(showing.at_ms),
                };
                showing.ready_since = Instant::now();
                showing.is_new = true;
                showing.show = Some(show);
            }
            Err(_) if showing.picture.as_ref().is_some_and(PictureLine::by_chip) => {
                self.replace_decoder();
            }
            Err(why) => self.breaks(why),
        }
    }

    fn said(&mut self, word: Word) {
        let Some(showing) = &mut self.showing else {
            return;
        };
        match (word, showing.is) {
            (Word::Settled, Is::Settling { then: Some(to) }) => {
                // The length is known now, and with it where the video ends.
                showing.length_ms = showing.show.as_ref().and_then(Show::length);
                showing.is = Is::Steady;
                self.jump(to);
            }
            (Word::Settled, Is::Settling { then: None }) => self.settled(),
            (Word::Over, Is::Steady | Is::Dry) => self.end(),
            (Word::Broken(what), _) => self.repair(what),
            // Another word from before the last jump.
            _ => {}
        }
    }

    /// The first frame of the new place is there.
    fn settled(&mut self) {
        let Some(showing) = &mut self.showing else {
            return;
        };
        showing.is = Is::Steady;
        showing.told_waiting = false;
        if std::mem::take(&mut showing.is_new)
            && let Some(opened) = self.first_frame()
        {
            self.tell(opened);
            self.know_parts();
        }
        if let Some(showing) = &mut self.showing
            && showing.wants == Wants::Play
            && let Some(show) = &showing.show
        {
            show.play();
        }
        self.tell_place();
        let at = self.showing.as_ref().map_or(0, |showing| showing.at_ms);
        self.tell_caption(at);
    }

    /// Says what plays, when that is new.
    fn first_frame(&mut self) -> Option<Event> {
        let decoders = self.hands.finder.decoders.clone();
        let showing = self.showing.as_mut()?;
        let video = &mut showing.open.video;
        let known = video.seconds.map(|seconds| seconds.saturating_mul(1000));
        let length_ms = showing.show.as_ref().and_then(Show::length).or(known);
        showing.length_ms = length_ms.or(showing.length_ms);
        // Without its length nobody can say when 80 % are played (D47).
        video.seconds = video.seconds.or(length_ms.map(|ms| ms / 1000));
        Some(Event::Opened {
            length_ms: length_ms.unwrap_or(0),
            lines: (showing.stream.as_ref())
                .map(|stream| lines(&stream.pictures, &decoders))
                .unwrap_or_default(),
            now: showing.picture.as_ref().map(|line| line.picture.lines()),
        })
    }

    /// The video is over. Nothing else starts (D17), and `Play` shows it again (R7).
    fn end(&mut self) {
        self.hands_off_captions();
        let Some(showing) = &mut self.showing else {
            return;
        };
        if let Some(show) = &showing.show {
            // Gives the speaker back. The last frame stays.
            show.pause();
        }
        showing.is = Is::Ended;
        let at = showing.length_ms.unwrap_or(showing.at_ms);
        self.keep(at);
        self.tell(Event::Ended);
    }

    /// The video does not go on. The place is saved, and `Play` tries again from there.
    fn breaks(&mut self, why: Trouble) {
        let Some(showing) = &mut self.showing else {
            return;
        };
        let at = showing.look();
        let had_begun = showing.length_ms.is_some();
        showing.is = Is::Broken;
        showing.show = None;
        showing.picture = None;
        showing.sound = None;
        showing.stream = None;
        self.pipeline = 0;
        if had_begun {
            self.keep(at);
        }
        self.tell(Event::Trouble(why));
    }

    /// Something in the pipeline does not work. What can be replaced is replaced, once.
    fn repair(&mut self, broken: Broken) {
        let Some(showing) = &mut self.showing else {
            return;
        };
        let again = showing.broke.is_none_or(|broke| broke.elapsed() > AGAIN);
        let by_chip = showing.picture.as_ref().is_some_and(PictureLine::by_chip);
        showing.look();
        match broken {
            Broken::Decoder if by_chip => self.replace_decoder(),
            Broken::SoundOut => {
                self.hands.sound_to = SoundTo::Nowhere;
                self.build();
            }
            _ if again => {
                showing.broke = Some(Instant::now());
                self.build();
            }
            _ => self.breaks(Trouble::DoesNotPlay {
                why: "GStreamer cannot read it".to_owned(),
            }),
        }
    }

    /// The decoder hangs or breaks off. The next one takes over.
    fn replace_decoder(&mut self) {
        let Some(showing) = &mut self.showing else {
            return;
        };
        if let Some(line) = showing.picture.take() {
            self.hands.finder.decoders.give_up(line.decoder);
        }
        self.pipeline = 0;
        showing.is = Is::Finding;
        if let Some(show) = showing.show.take() {
            // One that hangs may never come to rest. It must not take the player with it, and nobody wants its frames.
            show.go_dark();
            thread::spawn(move || drop(show));
        }
        self.waits();
        self.change_picture();
    }

    // What happens by itself.

    /// Looks where the video is, and does what is due there.
    fn look(&mut self) {
        if self.hands.frames.take_cannot_paint() {
            self.hands.finder.decoders.leave_the_chip();
            self.change_picture();
        }
        let Some(showing) = &mut self.showing else {
            return;
        };
        let starved = showing.starved();
        match showing.is {
            Is::Settling { .. } => {
                if !starved.is_zero() {
                    showing.ready_since = Instant::now();
                }
                if starved > DRY {
                    self.hungry();
                } else if showing.ready_since.elapsed() > self.hands.patience {
                    self.hangs();
                }
            }
            Is::Dry if showing.is_ready() => {
                showing.is = Is::Steady;
                showing.told_waiting = false;
                if let Some(show) = &showing.show {
                    show.play();
                }
                self.tell_place();
            }
            Is::Dry => self.hungry(),
            Is::Steady if showing.wants == Wants::Play => {
                if starved > DRY {
                    showing.look();
                    if let Some(show) = &showing.show {
                        show.pause();
                    }
                    showing.is = Is::Dry;
                    self.hungry();
                } else {
                    self.plays();
                }
            }
            Is::Steady | Is::Finding | Is::Ended | Is::Broken => {}
        }
    }

    /// GStreamer has all the bytes it wants, and gives no frame.
    fn hangs(&mut self) {
        tracing::warn!("no frame for too long");
        self.repair(Broken::Decoder);
        if let Some(showing) = &mut self.showing {
            showing.ready_since = Instant::now();
        }
    }

    /// The stream is late. When it never comes again, the video ends here.
    fn hungry(&mut self) {
        let Some(showing) = &self.showing else { return };
        match showing.trouble() {
            Some(why) => self.breaks(why),
            None => self.waits(),
        }
    }

    fn waits(&mut self) {
        let Some(showing) = &mut self.showing else {
            return;
        };
        if !showing.told_waiting {
            showing.told_waiting = true;
            let at_ms = showing.at_ms;
            self.tell(Event::Waiting { at_ms });
        }
    }

    fn plays(&mut self) {
        let Some(showing) = &mut self.showing else {
            return;
        };
        let at = showing.look();
        if let Some(part) = showing.skipper.skip(at) {
            return self.skip(part);
        }
        if showing.place.plays(at, Instant::now()) {
            let video = showing.open.video.clone();
            self.save(&video, at);
        }
        self.tell_caption(at);
        let told = self.showing.as_ref().map(|showing| showing.told.elapsed());
        if told.is_some_and(|told| told >= TELL) {
            self.tell_place();
        }
    }

    fn tell_caption(&mut self, at_ms: u32) {
        let showing = self.showing.as_mut();
        if let Some(caption) = showing.and_then(|showing| showing.captions.change(at_ms)) {
            self.tell(Event::Caption(caption));
        }
    }

    fn tell_place(&mut self) {
        let Some(showing) = &mut self.showing else {
            return;
        };
        showing.told = Instant::now();
        let at_ms = showing.look();
        let event = match showing.wants {
            Wants::Play => Event::Playing { at_ms },
            Wants::Pause => Event::Paused { at_ms },
        };
        self.tell(event);
    }
}
