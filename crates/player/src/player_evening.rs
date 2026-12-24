//! The furniture of the tests: a server, a screen that reads its frames, a speaker that listens, and a small library in
//! memory.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::{
    collections::BTreeMap,
    path::PathBuf,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicU32, Ordering::SeqCst},
        mpsc,
    },
    thread,
    time::{Duration, Instant},
};

use gst::prelude::*;
use jiff::Timestamp;
use trochlea_core::{Channel, ChannelId, Trouble, Video, VideoId};
use trochlea_frame::{Frame, Frames, Next};
use trochlea_stream::{Address, Codec, Picture, Sound, Stream};
use trochlea_youtube::{CaptionLine, CaptionTrack, Part, PartKind};

use super::*;
use crate::{outside::InLibrary, server::Server};

/// Long, because the computers that run the tests may be busy. Nothing waits longer than it has to.
const DEADLINE: Duration = Duration::from_secs(60);
const RATE: i32 = 48_000;

fn videos() -> PathBuf {
    std::env::var_os("TROCHLEA_VIDEOS")
        .expect("TROCHLEA_VIDEOS is not set: run the tests with `nix develop` or `nix build`")
        .into()
}

pub fn film() -> Open {
    Open::new(Video {
        id: VideoId::new("inv0001cloc").unwrap(),
        title: "How a harbor clock keeps time in salt air".to_owned(),
        channel: Channel {
            id: ChannelId::new("UCinventedchannel0000001").unwrap(),
            name: "Harbor Clockworks".to_owned(),
        },
        seconds: Some(60),
        published: None,
        was_live: false,
    })
}

/// The files have 180 lines. What they are called is up to the test.
pub fn picture(id: &str, codec: Codec, lines: u32) -> Picture {
    Picture {
        id: id.to_owned(),
        address: Address::File("/nowhere".into()),
        codec,
        width: lines * 16 / 9,
        height: lines,
        frames: 30,
    }
}

pub fn part(from_ms: u32, to_ms: u32, kind: PartKind) -> Part {
    Part {
        from_ms,
        to_ms,
        kind,
        length_ms: Some(60_000),
    }
}

pub fn track() -> CaptionTrack {
    CaptionTrack {
        language: "en".to_owned(),
        name: "English".to_owned(),
        by_machine: false,
        address: "https://captions.invalid".to_owned(),
    }
}

/// What the world outside says.
pub struct Says {
    pub pictures: Vec<Picture>,
    /// The name of the file, or nothing for a silent video.
    pub sound: &'static str,
    pub parts: Result<Vec<Part>, Trouble>,
    pub lines: Result<Vec<CaptionLine>, Trouble>,
    /// Instead of the first stream, and instead of fresh addresses.
    pub first: Option<Trouble>,
    pub again: Option<Trouble>,
    /// How long a lookup takes.
    pub takes: Duration,
    /// Whether the sound goes to the speaker of this computer, which has none.
    pub speaker: bool,
}

impl Default for Says {
    fn default() -> Self {
        Self {
            pictures: vec![picture("h264.mp4", Codec::H264, 1080)],
            sound: "opus.webm",
            parts: Ok(Vec::new()),
            lines: Ok(Vec::new()),
            first: None,
            again: None,
            takes: Duration::ZERO,
            speaker: false,
        }
    }
}

/// The sources of the player. Each lookup gives addresses with a new signature: 0, 1, 2.
pub struct Outside {
    says: Says,
    base: String,
    refuses: AtomicBool,
    pub lookups: AtomicU32,
    pub by_hand: AtomicU32,
    given: Mutex<Option<Stream>>,
}

impl Outside {
    pub fn refuses_no_more(&self) {
        self.refuses.store(false, SeqCst);
    }

    fn look_up(&self, instead: Option<&Trouble>) -> Result<Stream, Trouble> {
        let number = self.lookups.fetch_add(1, SeqCst);
        thread::sleep(self.says.takes);
        if let Some(trouble) = instead.filter(|_| self.refuses.load(SeqCst)) {
            return Err(trouble.clone());
        }
        let address = |name: &str| Address::Web {
            url: format!("{}{name}?sig={number}", self.base),
            agent: None,
        };
        let pictures = self.says.pictures.iter().map(|picture| Picture {
            address: address(&picture.id),
            ..picture.clone()
        });
        let found: Timestamp = "2026-12-24T03:00:00Z".parse().unwrap();
        let stream = Stream {
            pictures: pictures.collect(),
            sound: (!self.says.sound.is_empty()).then(|| Sound {
                id: self.says.sound.to_owned(),
                address: address(self.says.sound),
                language: Some("en".to_owned()),
            }),
            found: found + Duration::from_secs(number.into()),
            expires: found + Duration::from_secs(6 * 3600),
        };
        *self.given.lock().unwrap() = Some(stream.clone());
        Ok(stream)
    }
}

impl Sources for Outside {
    fn stream(&self, _: &VideoId, once_more: bool) -> Result<Stream, Trouble> {
        self.by_hand.fetch_add(u32::from(once_more), SeqCst);
        self.look_up(self.says.first.as_ref())
    }

    fn stream_again(&self, _: &VideoId, old: &Stream) -> Result<Stream, Trouble> {
        // As `Streams` does it: whoever comes second gets what the first one found.
        let newer = self.given.lock().unwrap().clone();
        if let Some(newer) = newer.filter(|newer| newer.found > old.found) {
            return Ok(newer);
        }
        self.look_up(self.says.again.as_ref())
    }

    fn parts(&self, _: &VideoId) -> Result<Vec<Part>, Trouble> {
        self.says.parts.clone()
    }

    fn captions(&self, _: &CaptionTrack) -> Result<Vec<CaptionLine>, Trouble> {
        self.says.lines.clone()
    }
}

/// A library in memory.
#[derive(Default)]
pub struct Shelf {
    places: Mutex<BTreeMap<VideoId, u32>>,
    parts: Mutex<Vec<(u32, u32)>>,
    pub saves: AtomicU32,
}

impl Shelf {
    pub fn saved(&self) -> Option<u32> {
        self.places.lock().unwrap().values().next().copied()
    }

    pub fn parts(&self) -> Vec<(u32, u32)> {
        self.parts.lock().unwrap().clone()
    }

    pub fn forget_place(&self) {
        self.places.lock().unwrap().clear();
    }
}

impl Kept for Shelf {
    fn place(&self, video: &VideoId) -> Result<Option<u32>, Trouble> {
        Ok(self.places.lock().unwrap().get(video).copied())
    }

    fn kept_parts(&self, _: &VideoId) -> Result<Vec<(u32, u32)>, Trouble> {
        Ok(self.parts())
    }

    fn played_to(&self, video: &Video, seconds: u32) -> Result<(), Trouble> {
        assert!(
            video.seconds.is_some(),
            "without its length nobody knows what 80 % are"
        );
        self.saves.fetch_add(1, SeqCst);
        self.places
            .lock()
            .unwrap()
            .insert(video.id.clone(), seconds);
        Ok(())
    }

    fn do_not_skip(&self, _: &VideoId, from_ms: u32, to_ms: u32) -> Result<(), Trouble> {
        self.parts.lock().unwrap().push((from_ms, to_ms));
        Ok(())
    }
}

/// One frame, as the screen read it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Seen {
    pub at_ms: u64,
    /// What its bars say.
    pub number: u32,
    /// How many frames were replaced before the screen took this one: counted just before it, and just after.
    pub missed: (u64, u64),
}

/// Whether the picture shows what its time says. After a jump into the middle of a frame its time is that of the jump,
/// up to its last millisecond. WebM rounds, so a frame may begin one earlier.
pub fn is_near(frame: Seen) -> bool {
    let begins = |number: u32| u64::from(number) * 1000 / 30;
    (begins(frame.number).saturating_sub(1)..=begins(frame.number + 1)).contains(&frame.at_ms)
}

fn read_bars(frame: &Frame) -> u32 {
    let brightness = frame.plane(0).expect("a frame from the processor");
    let stride = match &frame.pixels {
        trochlea_frame::Pixels::Memory { planes, .. } => planes[0].stride,
        trochlea_frame::Pixels::Shared { .. } => unreachable!(),
    };
    assert_eq!((frame.width, frame.height), (320, 180));
    (0..16).fold(0, |number, bit| {
        let light = brightness[stride * 60 + bit * 20 + 10];
        number | (u32::from(light > 128) << bit)
    })
}

type Samples = Arc<Mutex<Vec<(u64, Vec<f32>)>>>;

/// A speaker that remembers what it played, with the place in the video.
fn listening(samples: &Samples) -> gst::Element {
    let samples = samples.clone();
    let caps = gst::Caps::builder("audio/x-raw")
        .field("format", "F32LE")
        .field("rate", RATE)
        .field("channels", 1)
        .build();
    let sink = gst_app::AppSink::builder().caps(&caps).build();
    sink.set_callbacks(
        gst_app::AppSinkCallbacks::builder()
            .new_sample(move |sink| {
                let sample = sink.pull_sample().map_err(|_| gst::FlowError::Flushing)?;
                let (buffer, segment) = (sample.buffer().unwrap(), sample.segment().unwrap());
                let segment = segment.downcast_ref::<gst::ClockTime>().unwrap();
                if let Some(at) = segment.to_stream_time(buffer.pts()) {
                    let bytes = buffer.map_readable().unwrap();
                    let numbers = bytes.as_chunks::<4>().0;
                    let sound = numbers
                        .iter()
                        .map(|four| f32::from_le_bytes(*four))
                        .collect();
                    samples.lock().unwrap().push((at.mseconds(), sound));
                }
                Ok(gst::FlowSuccess::Ok)
            })
            .build(),
    );
    sink.upcast()
}

pub struct Evening {
    pub server: Server,
    pub player: Player,
    pub says: Arc<Outside>,
    pub kept: Arc<Shelf>,
    pub frames: Frames,
    events: Arc<Mutex<Vec<Event>>>,
    /// Every place that the player named while it played, and when.
    places: Arc<Mutex<Vec<(Instant, u32)>>>,
    seen: Arc<Mutex<Vec<Seen>>>,
    went: Arc<AtomicU32>,
    /// The screen is busy with something else, and takes no frame.
    busy: Arc<AtomicBool>,
    samples: Samples,
}

impl Evening {
    pub fn new() -> Self {
        Self::with(Says::default())
    }

    pub fn with(says: Says) -> Self {
        gst::init().unwrap();
        Self::on(says, Decoders::of_this_computer(Decode::OnlyProcessor))
    }

    pub fn on(says: Says, decoders: Decoders) -> Self {
        let kept: Arc<Shelf> = Arc::default();
        Self::at_home(says, decoders, kept.clone(), kept)
    }

    /// Another evening with the library of the first one.
    pub fn again(says: Says, before: &Self) -> Self {
        Self::at_home(
            says,
            Decoders::of_this_computer(Decode::OnlyProcessor),
            before.kept.clone(),
            before.kept.clone(),
        )
    }

    /// An evening with the real library. The one in memory stays empty.
    pub fn in_library(says: Says, library: InLibrary) -> Self {
        let decoders = Decoders::of_this_computer(Decode::OnlyProcessor);
        Self::at_home(says, decoders, Arc::default(), Arc::new(library))
    }

    fn at_home(says: Says, decoders: Decoders, kept: Arc<Shelf>, asked: Arc<dyn Kept>) -> Self {
        gst::init().unwrap();
        let names = ["h264.mp4", "vp9.webm", "av1.mp4", "opus.webm", "both.mp4"];
        let server =
            Server::new(names.map(|name| (name, std::fs::read(videos().join(name)).unwrap())));
        let (events, seen, went, samples) = (
            Arc::default(),
            Arc::default(),
            Arc::default(),
            Samples::default(),
        );
        let busy: Arc<AtomicBool> = Arc::default();
        let frames = screen(&seen, &went, &busy);
        let sound_to = if says.speaker {
            SoundTo::Speaker
        } else {
            let samples = samples.clone();
            SoundTo::Into(Arc::new(move || listening(&samples)))
        };
        let setup = Setup {
            sound_to,
            volume: 1.0,
            decode: Decode::OnlyProcessor,
        };
        let inside = Inside {
            // Small, so that a minute of video has many pieces.
            reading: Reading {
                piece: 64 << 10,
                lead: 3,
                ahead: 12,
                behind: 2,
                patience: Duration::from_secs(4),
            },
            patience: DEADLINE,
        };
        let says = Arc::new(Outside {
            says,
            base: server.address(""),
            refuses: AtomicBool::new(true),
            lookups: AtomicU32::new(0),
            by_hand: AtomicU32::new(0),
            given: Mutex::new(None),
        });
        let told: Arc<Mutex<Vec<Event>>> = events;
        let tell = told.clone();
        let places: Arc<Mutex<Vec<(Instant, u32)>>> = Arc::default();
        let named = places.clone();
        let player = Player::begin(
            setup,
            inside,
            decoders,
            says.clone(),
            asked,
            frames.clone(),
            move |event| {
                if let Event::Playing { at_ms } = event {
                    named.lock().unwrap().push((Instant::now(), at_ms));
                }
                tell.lock().unwrap().push(event);
            },
        );
        Self {
            server,
            player,
            says,
            kept,
            frames,
            events: told,
            places,
            seen,
            went,
            busy,
            samples,
        }
    }

    pub fn open(&self, open: Open) {
        self.player.open(open);
    }

    pub fn wait_until(&self, what: &str, mut is_so: impl FnMut() -> bool) {
        let started = Instant::now();
        while !is_so() {
            assert!(
                started.elapsed() < DEADLINE,
                "never: {what}. Heard {:?}, saw {:?}",
                self.events.lock().unwrap(),
                self.seen().last()
            );
            thread::sleep(Duration::from_millis(5));
        }
    }

    pub fn heard(&self, wanted: impl Fn(&Event) -> bool) -> bool {
        self.events.lock().unwrap().iter().any(wanted)
    }

    /// Waits for the first event of a kind since the last `forget`.
    pub fn wait(&self, what: &str, wanted: impl Fn(&Event) -> bool) -> Event {
        let mut found = None;
        self.wait_until(what, || {
            found = self
                .events
                .lock()
                .unwrap()
                .iter()
                .find(|event| wanted(event))
                .cloned();
            found.is_some()
        });
        found.unwrap()
    }

    /// The seconds of video in each second of time from this place on, by the player's own clock. The picture is no
    /// clock: a busy processor leaves frames out, and it falls behind.
    pub fn speed_from(&self, at_ms: u32) -> f64 {
        let new = |(_, place): &&(Instant, u32)| (at_ms..at_ms + 12_000).contains(place);
        let mut speed = 0.0;
        self.wait_until("four seconds at one speed", || {
            let places = self.places.lock().unwrap();
            let (Some(first), Some(last)) = (places.iter().find(new), places.iter().rfind(new))
            else {
                return false;
            };
            let passed = last.0.duration_since(first.0).as_secs_f64();
            speed = f64::from(last.1 - first.1) / 1000.0 / passed.max(0.001);
            passed >= 4.0
        });
        speed
    }

    /// The last place that the player named.
    pub fn named_place(&self) -> u32 {
        self.places
            .lock()
            .unwrap()
            .last()
            .map_or(0, |(_, place)| *place)
    }

    /// Where the picture is, or the last place that the player named when nothing was seen.
    pub fn place(&self) -> u32 {
        let events = self.events.lock().unwrap();
        let place = events.iter().rev().find_map(|event| match event {
            Event::Playing { at_ms } | Event::Paused { at_ms } | Event::Waiting { at_ms } => {
                Some(*at_ms)
            }
            _ => None,
        });
        // Between two events a frame says it more closely.
        let frame = self
            .seen
            .lock()
            .unwrap()
            .last()
            .map(|frame| u32::try_from(frame.at_ms).unwrap());
        frame.or(place).unwrap_or(0)
    }

    /// Waits until it plays at this place or a little behind it.
    pub fn wait_for_place(&self, what: &str, at_ms: u32) {
        self.wait_until(what, || {
            let now = {
                let events = self.events.lock().unwrap();
                events.iter().rev().find_map(|event| match event {
                    Event::Playing { at_ms } => Some(*at_ms),
                    _ => None,
                })
            };
            now.is_some_and(|now| (at_ms..at_ms + 15_000).contains(&now))
        });
    }

    pub fn wait_for_frame(&self) -> Seen {
        self.wait_until("a frame", || !self.seen().is_empty());
        self.seen()[0]
    }

    pub fn seen(&self) -> Vec<Seen> {
        self.seen.lock().unwrap().clone()
    }

    /// Comes back when the player has done everything that it was told before. This call waits, and the orders go one
    /// after another.
    pub fn orders_done(&self) {
        self.player.forget(&VideoId::new("nobodysfilm").unwrap());
    }

    /// The screen takes no frame until it is `free` again. Comes back when one waits for it.
    pub fn screen_is_busy(&self) {
        self.busy.store(true, SeqCst);
        // Only a frame that nobody took can be replaced by the next one.
        let missed = self.frames.missed();
        self.wait_until("a frame waits", || self.frames.missed() > missed);
    }

    pub fn screen_is_free(&self) {
        self.busy.store(false, SeqCst);
    }

    /// How often the picture went away.
    pub fn went(&self) -> u32 {
        self.went.load(SeqCst)
    }

    /// The video went to this frame. Waits for the first one of the new place, and looks at everything that was seen:
    /// after it nothing older came, and it was the right one. A busy screen may take a later one first. Then the right
    /// one was there, and a newer one took its place. Between them some can be missing: a busy processor leaves late
    /// frames out.
    ///
    /// The old place has to lie ten seconds away or more. Frames of it may stand before: the video played on until the
    /// order arrived. That none comes after that, only a test can show that holds one back: `leaves_an_old_frame`.
    pub fn begins_at(&self, number: u32) {
        let is_new = |frame: &Seen| (number..number + 300).contains(&frame.number);
        self.wait_until("a frame of the new place", || {
            self.seen().iter().any(is_new)
        });
        let seen = self.seen();
        let at = seen.iter().position(is_new).unwrap();
        let first = seen[at];
        let before = at.checked_sub(1).map_or(0, |before| seen[before].missed.0);
        let missed = first.missed.1 - before;
        assert!(
            first.number == number || missed > 0,
            "it should begin at frame {number}: {first:?}, and {missed} were missed"
        );
        let older = seen[at..].iter().find(|frame| frame.number < number);
        assert_eq!(older, None, "after frame {}", first.number);
    }

    pub fn forget(&self) {
        self.events.lock().unwrap().clear();
        self.seen.lock().unwrap().clear();
        self.samples.lock().unwrap().clear();
    }

    /// The pitch of the sound around a place, in steps of ten hertz.
    pub fn pitch_near(&self, at_ms: u32) -> i64 {
        let samples = self.samples.lock().unwrap();
        let near: Vec<f32> = samples
            .iter()
            .filter(|(at, _)| at.abs_diff(at_ms.into()) <= 150)
            .flat_map(|(_, sound)| sound.iter().copied())
            .collect();
        assert!(
            near.len() > 4800,
            "no sound near {at_ms}: {} samples",
            near.len()
        );
        let rising = near
            .windows(2)
            .filter(|two| two[0] < 0.0 && two[1] >= 0.0)
            .count();
        let pitch = rising as f64 * f64::from(RATE) / near.len() as f64;
        (pitch / 10.0).round() as i64 * 10
    }

    /// The longest time in the video that no sample covers, in milliseconds.
    pub fn longest_silence(&self) -> u64 {
        let samples = self.samples.lock().unwrap();
        let ends = |(at, sound): &(u64, Vec<f32>)| at + sound.len() as u64 * 1000 / RATE as u64;
        let gaps = samples
            .windows(2)
            .map(|two| two[1].0.saturating_sub(ends(&two[0])));
        gaps.max().unwrap_or(u64::MAX)
    }
}

/// A screen that takes each frame when it is told, and reads it.
fn screen(seen: &Arc<Mutex<Vec<Seen>>>, went: &Arc<AtomicU32>, busy: &Arc<AtomicBool>) -> Frames {
    let (wake, woken) = mpsc::channel();
    let frames = Frames::new(move || {
        let _ = wake.send(());
    });
    let (taken, seen, went) = (frames.clone(), seen.clone(), went.clone());
    let busy = busy.clone();
    thread::spawn(move || {
        while woken.recv().is_ok() {
            while busy.load(SeqCst) {
                thread::sleep(Duration::from_millis(1));
            }
            // From the frame to the note without a gap, so that `forget` never misses one that is on its way.
            let mut seen = seen.lock().unwrap();
            let before = taken.missed();
            match taken.take() {
                Some(Next::Show(frame)) => seen.push(Seen {
                    at_ms: frame.at_ms,
                    number: read_bars(&frame),
                    missed: (before, taken.missed()),
                }),
                Some(Next::Nothing) => {
                    went.fetch_add(1, SeqCst);
                }
                None => {}
            }
        }
    });
    frames
}
