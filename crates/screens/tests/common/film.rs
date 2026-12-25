//! A video in a test: one frame of the invented film, or a real video in the real player.

use std::{path::Path, sync::Arc, sync::mpsc};

use trochlea_core::{Trouble, Video, VideoId};
use trochlea_frame::{Colour, Frame, Frames, Matrix, Pixels, Plane};
use trochlea_player::{
    Command, Decode, Event, Extra as Without, Kept, Open, Player, Quality, Setup, SoundTo, Sources,
    Speed,
};
use trochlea_screens::messages::{Control, Cut, Extra, Part as Kind, Playback};
use trochlea_stream::{Address, Codec, Picture, Sound, Stream};
use trochlea_youtube::{CaptionLine, CaptionTrack, Part, PartKind};

/// The frame of the invented film, as the processor would decode it.
pub fn still() -> Frame {
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../material/frames/s02.jpg");
    let picture = image::open(file).unwrap().into_rgb8();
    let (width, height) = picture.dimensions();
    let (w, h) = (width as usize, height as usize);
    let (half_w, half_h) = (w.div_ceil(2), h.div_ceil(2));
    let of = |x: usize, y: usize| {
        let [r, g, b] = picture.get_pixel(x as u32, y as u32).0.map(f64::from);
        let light = 0.2126 * r + 0.7152 * g + 0.0722 * b;
        (light, (b - light) / 1.8556, (r - light) / 1.5748)
    };
    let mut bytes = Vec::with_capacity(w * h * 3 / 2);
    for y in 0..h {
        bytes.extend((0..w).map(|x| (16.0 + of(x, y).0 * 219.0 / 255.0).round() as u8));
    }
    for part in 0..2 {
        for y in 0..half_h {
            bytes.extend((0..half_w).map(|x| {
                let (_, blue, red) = of((2 * x).min(w - 1), (2 * y).min(h - 1));
                let value = if part == 0 { blue } else { red };
                (128.0 + value * 224.0 / 255.0).round() as u8
            }));
        }
    }
    let plane = |offset, stride| Plane { offset, stride };
    Frame {
        width,
        height,
        colour: Colour {
            matrix: Matrix::Bt709,
            full_range: false,
        },
        pixels: Pixels::Memory {
            bytes: Box::new(bytes),
            planes: [
                plane(0, w),
                plane(w * h, half_w),
                plane(w * h + half_w * half_h, half_w),
            ],
        },
        at_ms: 0,
    }
}

/// The minute that Nix makes, with a sponsor from the tenth to the twentieth second. Nothing asks YouTube.
struct Given;

impl Sources for Given {
    fn stream(&self, _: &VideoId, _: bool) -> Result<Stream, Trouble> {
        let folder = std::env::var("TROCHLEA_VIDEOS").expect("run the tests with `nix develop`");
        let file = |name: &str| Address::File(Path::new(&folder).join(name));
        let found = jiff::Timestamp::now();
        Ok(Stream {
            pictures: vec![Picture {
                id: "picture".to_owned(),
                address: file("h264.mp4"),
                codec: Codec::H264,
                width: 320,
                height: 180,
                frames: 30,
            }],
            sound: Some(Sound {
                id: "sound".to_owned(),
                address: file("opus.webm"),
                language: None,
            }),
            found,
            expires: found + std::time::Duration::from_secs(3600),
        })
    }

    fn stream_again(&self, _: &VideoId, _: &Stream) -> Result<Stream, Trouble> {
        Err(Trouble::NotFound)
    }

    fn parts(&self, _: &VideoId) -> Result<Vec<Part>, Trouble> {
        Ok(vec![Part {
            from_ms: 10_000,
            to_ms: 20_000,
            length_ms: Some(60_000),
            kind: PartKind::Sponsor,
        }])
    }

    fn captions(&self, _: &CaptionTrack) -> Result<Vec<CaptionLine>, Trouble> {
        Err(Trouble::NotFound)
    }
}

/// Keeps nothing.
struct Nobody;

impl Kept for Nobody {
    fn place(&self, _: &VideoId) -> Result<Option<u32>, Trouble> {
        Ok(None)
    }

    fn kept_parts(&self, _: &VideoId) -> Result<Vec<(u32, u32)>, Trouble> {
        Ok(Vec::new())
    }

    fn played_to(&self, _: &Video, _: u32) -> Result<(), Trouble> {
        Ok(())
    }

    fn do_not_skip(&self, _: &VideoId, _: u32, _: u32) -> Result<(), Trouble> {
        Ok(())
    }
}

/// The real player, and what it says.
pub struct Cinema {
    player: Player,
    events: mpsc::Receiver<Event>,
}

impl Cinema {
    pub fn new(frames: Frames) -> Self {
        let (tell, events) = mpsc::channel();
        let setup = Setup {
            sound_to: SoundTo::Nowhere,
            volume: 0.0,
            decode: Decode::OnlyProcessor,
        };
        let tell = move |event| {
            let _ = tell.send(event);
        };
        let player = Player::new(setup, Arc::new(Given), Arc::new(Nobody), frames, tell).unwrap();
        Self { player, events }
    }

    pub fn open(&self, video: Video) {
        self.player.open(Open::new(video));
    }

    /// What the app does with a wish.
    pub fn does(&self, control: Control) {
        self.player.send(match control {
            Control::Play | Control::TryOnce => Command::Play,
            Control::Pause => Command::Pause,
            Control::Jump { to_ms } => Command::Jump { to_ms },
            Control::Speed(speed) => Command::Speed(Speed::percent(speed)),
            Control::Quality(lines) => {
                Command::Quality(lines.map_or_else(Quality::default, |lines| Quality { lines }))
            }
            Control::Captions(_) => Command::Captions(None),
            Control::GoBack => Command::GoBack,
            Control::SoundOnly(on) => Command::SoundOnly(on),
            Control::Stop => Command::Stop,
        });
    }

    /// What it said since the last time, in the words of the screens.
    pub fn said(&self) -> Vec<Playback> {
        self.events.try_iter().filter_map(heard).collect()
    }
}

fn heard(event: Event) -> Option<Playback> {
    Some(match event {
        Event::Opened {
            length_ms,
            lines,
            now,
        } => Playback::Opened {
            length_ms,
            lines,
            now,
        },
        Event::Playing { at_ms } => Playback::Playing { at_ms },
        Event::Paused { at_ms } => Playback::Paused { at_ms },
        Event::Waiting { at_ms } => Playback::Waiting { at_ms },
        Event::Skipped { from_ms, to_ms, .. } => Playback::Skipped(Cut {
            from_ms,
            to_ms,
            part: Kind::Sponsor,
        }),
        Event::Caption(text) => Playback::Caption(text),
        Event::Ended => Playback::Ended,
        Event::Without { what, why } => Playback::Without {
            what: match what {
                Without::Skipping => Extra::Skipping,
                Without::Captions => Extra::Captions,
                Without::Saving => Extra::Saving,
                Without::Quality => Extra::Quality,
            },
            why,
        },
        Event::Trouble(why) => Playback::Trouble(why),
        // The app tells that with everything else it knows about the video.
        Event::WillSkip(_) => return None,
    })
}
