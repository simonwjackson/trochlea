//! Shows a video in a plain window. It has no design at all, and it is the pattern for the real screen: how a frame gets
//! under the items of Slint without a copy.
//!
//! ```text
//! show PICTURE [SOUND]        files on this computer: MP4 or WebM, one with the picture and one with the sound
//! show --found FILE           addresses that the example `find` of `stream` saved
//!   --at SECONDS              begins there
//!   --speed PERCENT           from 50 to 200
//!   --lines LINES             the sharpest picture that is wanted
//!   --volume PERCENT          0 is silent
//!   --for SECONDS             ends after so long
//!   --no-window               only says what happens, for a computer without a screen
//!   --processor               leaves the video chip out
//! ```
//!
//! Space stands still and goes on. The arrows jump ten seconds. S leaves the picture out and brings it back, T turns it,
//! Q ends.
#![allow(clippy::print_stdout, clippy::unwrap_used)]

use std::{
    cell::RefCell,
    env,
    error::Error,
    path::{Path, PathBuf},
    rc::Rc,
    sync::{
        Arc, Mutex,
        atomic::{AtomicU32, Ordering::SeqCst},
    },
    thread,
    time::{Duration, Instant},
};

use slint::ComponentHandle;
use trochlea_core::{Channel, ChannelId, Trouble, Video, VideoId};
use trochlea_frame::{Area, Frames, Next, Painter, Turn};
use trochlea_player::{
    Command, Decode, Event, Kept, Open, Player, Quality, Setup, SoundTo, Sources, Speed,
};
use trochlea_stream::{Address, Codec, Picture, Sound, Stream};
use trochlea_youtube::{CaptionLine, CaptionTrack, Part};

slint::slint! {
    #[edition = "1.19"]
    export component Plain inherits Window {
        title: "A plain window";
        preferred-width: 960px;
        preferred-height: 540px;
        // Slint clears the window with this, then the frame is drawn, then the items.
        background: black;
        callback key(string);
        forward-focus: keys;
        keys := FocusScope {
            key-pressed(event) => { root.key(event.text); accept }
        }
        in property <string> line;
        Text { text: root.line; color: white; x: 12px; y: parent.height - self.height - 12px; }
    }
}

/// One video from files or from saved addresses. Nothing here asks YouTube.
struct Given(Stream);

impl Sources for Given {
    fn stream(&self, _: &VideoId, _: bool) -> Result<Stream, Trouble> {
        Ok(self.0.clone())
    }

    fn stream_again(&self, _: &VideoId, _: &Stream) -> Result<Stream, Trouble> {
        Err(Trouble::NotFound)
    }

    fn parts(&self, _: &VideoId) -> Result<Vec<Part>, Trouble> {
        Ok(Vec::new())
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

/// Which codec a file has, by the names in its front.
fn codec_in(path: &Path) -> Result<Codec, Box<dyn Error>> {
    use std::io::Read;
    let mut front = Vec::new();
    std::fs::File::open(path)?
        .take(64 << 10)
        .read_to_end(&mut front)?;
    let holds = |name: &[u8]| front.windows(name.len()).any(|part| part == name);
    if holds(b"av01") || holds(b"V_AV1") {
        Ok(Codec::Av1)
    } else if holds(b"V_VP9") || holds(b"vp09") {
        Ok(Codec::Vp9)
    } else if holds(b"avc1") || holds(b"V_MPEG4/ISO/AVC") {
        Ok(Codec::H264)
    } else {
        Err("neither AV1, VP9 nor H.264".into())
    }
}

fn from_files(files: &[PathBuf]) -> Result<Stream, Box<dyn Error>> {
    let [picture, sound @ ..] = files else {
        return Err("no file. The first lines of this example say how to use it".into());
    };
    let now = jiff::Timestamp::now();
    Ok(Stream {
        pictures: vec![Picture {
            id: "file".to_owned(),
            address: Address::File(picture.clone()),
            codec: codec_in(picture)?,
            width: 1920,
            height: 1080,
            frames: 30,
        }],
        sound: sound.first().map(|sound| Sound {
            id: "sound".to_owned(),
            address: Address::File(sound.clone()),
            language: None,
        }),
        found: now,
        expires: now + Duration::from_secs(3600),
    })
}

fn from_saved(file: &Path) -> Result<Stream, Box<dyn Error>> {
    let saved: serde_json::Value = serde_json::from_slice(&std::fs::read(file)?)?;
    let word = |value: &serde_json::Value| value.as_str().unwrap_or_default().to_owned();
    let address = |value: &serde_json::Value| Address::Web {
        url: word(&value["address"]["url"]),
        agent: value["address"]["agent"].as_str().map(str::to_owned),
    };
    let number =
        |value: &serde_json::Value| u32::try_from(value.as_u64().unwrap_or(0)).unwrap_or(0);
    let pictures = saved["pictures"].as_array().into_iter().flatten();
    let now = jiff::Timestamp::now();
    Ok(Stream {
        pictures: pictures
            .map(|picture| Picture {
                id: word(&picture["id"]),
                address: address(picture),
                codec: match picture["codec"].as_str() {
                    Some("Av1") => Codec::Av1,
                    Some("Vp9") => Codec::Vp9,
                    _ => Codec::H264,
                },
                width: number(&picture["width"]),
                height: number(&picture["height"]),
                frames: number(&picture["frames"]),
            })
            .collect(),
        sound: (!saved["sound"].is_null()).then(|| Sound {
            id: word(&saved["sound"]["id"]),
            address: address(&saved["sound"]),
            language: None,
        }),
        found: now,
        expires: now + Duration::from_secs(3600),
    })
}

struct Wishes {
    stream: Stream,
    at_ms: Option<u32>,
    speed: Speed,
    quality: Quality,
    volume: f64,
    lasts: Option<Duration>,
    no_window: bool,
    decode: Decode,
}

fn wishes() -> Result<Wishes, Box<dyn Error>> {
    let mut words = env::args().skip(1);
    let (mut files, mut found) = (Vec::new(), None);
    let mut wishes = Wishes {
        stream: Stream {
            pictures: Vec::new(),
            sound: None,
            found: jiff::Timestamp::now(),
            expires: jiff::Timestamp::now(),
        },
        at_ms: None,
        speed: Speed::NORMAL,
        quality: Quality::default(),
        volume: 1.0,
        lasts: None,
        no_window: false,
        decode: Decode::Best,
    };
    while let Some(word) = words.next() {
        let mut number = || -> Result<u32, Box<dyn Error>> {
            Ok(words.next().ok_or("a number is missing")?.parse()?)
        };
        match word.as_str() {
            "--at" => wishes.at_ms = Some(number()? * 1000),
            "--speed" => wishes.speed = Speed::percent(u16::try_from(number()?)?),
            "--lines" => wishes.quality = Quality { lines: number()? },
            "--volume" => wishes.volume = f64::from(number()?) / 100.0,
            "--for" => wishes.lasts = Some(Duration::from_secs(number()?.into())),
            "--no-window" => wishes.no_window = true,
            "--processor" => wishes.decode = Decode::OnlyProcessor,
            "--found" => found = words.next().map(PathBuf::from),
            file => files.push(PathBuf::from(file)),
        }
    }
    wishes.stream = match found {
        Some(file) => from_saved(&file)?,
        None => from_files(&files)?,
    };
    Ok(wishes)
}

fn player(
    wishes: &Wishes,
    frames: Frames,
    tell: impl FnMut(Event) + Send + 'static,
) -> Result<Player, Box<dyn Error>> {
    let setup = Setup {
        sound_to: if wishes.volume > 0.0 {
            SoundTo::Speaker
        } else {
            SoundTo::Nowhere
        },
        volume: wishes.volume,
        decode: wishes.decode,
    };
    let sources = Arc::new(Given(wishes.stream.clone()));
    let player = Player::new(setup, sources, Arc::new(Nobody), frames, tell)?;
    player.send(Command::Speed(wishes.speed));
    player.send(Command::Quality(wishes.quality));
    let mut open = Open::new(Video {
        id: VideoId::new("a-file-here")?,
        title: "A file".to_owned(),
        channel: Channel {
            id: ChannelId::new("UCthis-computer-itself00")?,
            name: "This computer".to_owned(),
        },
        seconds: None,
        published: None,
        was_live: false,
    });
    open.from_ms = wishes.at_ms;
    player.open(open);
    Ok(player)
}

fn main() -> Result<(), Box<dyn Error>> {
    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::INFO)
        .init();
    let wishes = wishes()?;
    if wishes.no_window {
        without_a_window(&wishes)
    } else {
        in_a_window(&wishes)
    }
}

/// For a computer without a screen: counts the frames, and says what happens.
fn without_a_window(wishes: &Wishes) -> Result<(), Box<dyn Error>> {
    let (wake, woken) = std::sync::mpsc::channel();
    let frames = Frames::new(move || {
        let _ = wake.send(());
    });
    let (started, taken) = (Instant::now(), frames.clone());
    thread::spawn(move || {
        let mut first = true;
        while woken.recv().is_ok() {
            if let Some(Next::Show(frame)) = taken.take()
                && std::mem::take(&mut first)
            {
                println!("{:?} the first frame: {frame:?}", started.elapsed());
            }
        }
    });
    let player = player(wishes, frames.clone(), move |event| {
        println!("{:?} {event:?}", started.elapsed());
    })?;
    thread::sleep(wishes.lasts.unwrap_or(Duration::from_secs(30)));
    drop(player);
    println!("{frames:?}");
    Ok(())
}

fn in_a_window(wishes: &Wishes) -> Result<(), Box<dyn Error>> {
    // The painter needs OpenGL ES 3, and FemtoVG draws with whatever it gets.
    slint::BackendSelector::new()
        .backend_name("winit".into())
        .renderer_name("femtovg".into())
        .require_opengl_es_with_version(3, 0)
        .select()?;
    let window = Plain::new()?;
    let weak = window.as_weak();
    let frames = Frames::new(move || {
        let _ = weak.upgrade_in_event_loop(|window| window.window().request_redraw());
    });
    let place = Arc::new(AtomicU32::new(0));
    let (weak, at) = (window.as_weak(), place.clone());
    let player = player(wishes, frames.clone(), move |event| {
        if let Event::Playing { at_ms } | Event::Paused { at_ms } = event {
            at.store(at_ms, SeqCst);
        }
        let line = format!("{event:?}");
        let _ = weak.upgrade_in_event_loop(move |window| window.set_line(line.into()));
    })?;
    let turn = Rc::new(RefCell::new(Turn::Upright));
    draw_under(&window, &frames, &turn)?;
    keys(&window, player, place, turn);
    if let Some(time) = wishes.lasts {
        slint::Timer::single_shot(time, || {
            let _ = slint::quit_event_loop();
        });
    }
    window.run()?;
    println!("{frames:?}");
    Ok(())
}

/// The whole pattern: a painter that is made and closed with the window's context, and draws before the items.
fn draw_under(
    window: &Plain,
    frames: &Frames,
    turn: &Rc<RefCell<Turn>>,
) -> Result<(), Box<dyn Error>> {
    let (frames, turn, weak) = (frames.clone(), turn.clone(), window.as_weak());
    let mut painter: Option<Painter> = None;
    window.window().set_rendering_notifier(move |state, api| {
        let Some(window) = weak.upgrade() else { return };
        match state {
            slint::RenderingState::RenderingSetup => {
                if let slint::GraphicsAPI::NativeOpenGL { get_proc_address } = api {
                    match Painter::new(get_proc_address) {
                        Ok(new) => painter = Some(new),
                        Err(why) => println!("no painter: {why}"),
                    }
                }
            }
            slint::RenderingState::BeforeRendering => {
                let Some(painter) = &mut painter else { return };
                if let Err(why) = painter.follow(&frames) {
                    println!("a frame was not drawn: {why}");
                }
                let size = window.window().size();
                #[allow(clippy::cast_precision_loss)]
                let whole = Area {
                    x: 0.0,
                    y: 0.0,
                    width: size.width as f32,
                    height: size.height as f32,
                };
                painter.draw((size.width, size.height), whole, *turn.borrow());
            }
            slint::RenderingState::RenderingTeardown => {
                if let Some(painter) = painter.take() {
                    painter.close();
                }
            }
            _ => {}
        }
    })?;
    Ok(())
}

fn keys(window: &Plain, player: Player, place: Arc<AtomicU32>, turn: Rc<RefCell<Turn>>) {
    let (player, weak) = (Mutex::new(Some(player)), window.as_weak());
    let (mut stands, mut dark) = (false, false);
    let act = RefCell::new(move |key: &str| {
        let mut held = player.lock().unwrap();
        let Some(player) = held.as_ref() else { return };
        let at = place.load(SeqCst);
        let jump = |to_ms| player.send(Command::Jump { to_ms });
        match key {
            " " => {
                stands = !stands;
                player.send(if stands {
                    Command::Pause
                } else {
                    Command::Play
                });
            }
            "s" => {
                dark = !dark;
                player.send(Command::SoundOnly(dark));
            }
            "t" => {
                let next = match *turn.borrow() {
                    Turn::Upright => Turn::Right,
                    Turn::Right => Turn::Left,
                    Turn::Left => Turn::Upright,
                };
                *turn.borrow_mut() = next;
            }
            "q" => {
                *held = None;
                let _ = slint::quit_event_loop();
            }
            key if slint::SharedString::from(slint::platform::Key::LeftArrow) == key => {
                jump(at.saturating_sub(10_000));
            }
            key if slint::SharedString::from(slint::platform::Key::RightArrow) == key => {
                jump(at + 10_000);
            }
            _ => {}
        }
        if let Some(window) = weak.upgrade() {
            window.window().request_redraw();
        }
    });
    window.on_key(move |key| (act.borrow_mut())(key.as_str()));
}
