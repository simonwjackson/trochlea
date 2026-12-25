//! Watching: every state beside its drawing, everything that he can do, and a real video in the real player.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::{
    env, fs,
    path::PathBuf,
    thread,
    time::{Duration, Instant},
};

use common::{Evening, PIXELS, SIZES, film, invented};
use image::RgbaImage;
use jiff::SignedDuration;
use serde_json::{Value, json};
use slint::platform::Key;
use trochlea_core::{Trouble, Video};
use trochlea_screens::{
    messages::{About, Ask, Control, Cut, Page, Part, Playback, Tell},
    pages::{Act, Place},
};

type Size = (&'static str, f32, f32, f64, f64);

const PHONE: Size = SIZES[0];
const DESKTOP: Size = SIZES[2];

/// The first video of the invented day: 31:05, and the frame belongs to its eighth moment.
const LENGTH: u32 = 1_865_000;
const STEP: f64 = 1865.0 / 13.0;
const NOW: u32 = 1_076_000;
const SPONSOR: Cut = Cut {
    from_ms: 603_000,
    to_ms: 643_000,
    part: Part::Sponsor,
};
/// Where his hand takes the time: 21:30, nearest to the ninth moment.
const DRAGGED: u32 = 1_290_000;
/// Skipped a moment ago.
const LATE: Cut = Cut {
    from_ms: NOW - 44_000,
    to_ms: NOW - 4_000,
    part: Part::Sponsor,
};

fn video() -> Video {
    invented::video(0)
}

fn about(cuts: Vec<Cut>) -> Tell {
    Tell::About(About {
        video: video(),
        follows: false,
        captions: ["English", "Deutsch", "Español", "Français"]
            .map(str::to_owned)
            .to_vec(),
        moments: invented::moments(LENGTH),
        cuts,
    })
}

fn says(evening: &mut Evening, playback: Playback) {
    evening.tell(Tell::Playback(playback));
}

/// The film is on the screen, at its eighth moment.
fn plays(evening: &mut Evening, cuts: Vec<Cut>) {
    // He comes from the first page, so its picture is known.
    evening.tell(Tell::Today(invented::Morning::usual().page()));
    evening.act(Act::Watch(video()));
    evening.tell(about(cuts));
    evening.screens.frames().show(film::still());
    evening.look();
    says(
        evening,
        Playback::Opened {
            length_ms: LENGTH,
            lines: vec![2160, 1440, 1080, 720, 480, 360],
            now: Some(1080),
        },
    );
    says(evening, Playback::Playing { at_ms: NOW });
}

/// Where something is that can be pressed.
fn at(evening: &Evening, what: &str) -> (f32, f32) {
    let all = evening.screens.over_the_video();
    let found = all.iter().find(|(text, _)| text == what);
    let (x, y) = found.unwrap_or_else(|| panic!("no {what} in {all:?}")).1;
    (x as f32, y as f32)
}

fn tap(evening: &Evening, what: &str) {
    let (x, y) = at(evening, what);
    evening.hands.tap(x, y);
}

/// A tap on the picture, where nothing else is.
fn tap_picture(evening: &Evening) {
    let window = evening.window();
    evening
        .hands
        .tap((window.width / 2.0) as f32, (window.height * 0.4) as f32);
}

type Scene = (&'static str, &'static [usize], fn(&mut Evening));

const ALL: &[usize] = &[0, 1, 2, 3];
const TWO: &[usize] = &[0, 2];

const SCENES: &[Scene] = &[
    ("video", ALL, |evening| plays(evening, vec![SPONSOR])),
    ("controls", ALL, |evening| {
        plays(evening, vec![SPONSOR]);
        tap_picture(evening);
    }),
    ("noted", ALL, |evening| {
        plays(evening, vec![LATE]);
        says(evening, Playback::Skipped(LATE));
        says(evening, Playback::Playing { at_ms: NOW });
        tap_picture(evening);
    }),
    ("skipped", ALL, |evening| {
        plays(evening, vec![LATE]);
        says(evening, Playback::Skipped(LATE));
        says(evening, Playback::Playing { at_ms: NOW });
    }),
    ("end", ALL, |evening| {
        plays(evening, vec![SPONSOR]);
        says(evening, Playback::Ended);
    }),
    ("drag", TWO, |evening| {
        plays(evening, vec![SPONSOR]);
        tap_picture(evening);
        // His hand takes the time, and stays on the strip.
        let (x, y) = at(evening, "time");
        let by = f64::from(DRAGGED - NOW) / f64::from(LENGTH) * evening.window().width;
        evening.hands.press(x, y);
        evening.hands.move_to(x + by as f32, y);
        evening.settled();
    }),
    ("menu", TWO, |evening| {
        plays(evening, vec![SPONSOR]);
        tap_picture(evening);
        evening.act(Act::Menu);
    }),
    ("refused", TWO, |evening| {
        plays(evening, vec![SPONSOR]);
        let until = common::now().timestamp() + SignedDuration::from_mins(15);
        says(evening, Playback::Trouble(Trouble::Refused { until }));
    }),
    ("changed", TWO, |evening| {
        plays(evening, vec![SPONSOR]);
        let what = String::new();
        says(evening, Playback::Trouble(Trouble::Changed { what }));
    }),
    ("large", TWO, |evening| {
        evening.large(1.5);
        plays(evening, vec![SPONSOR]);
        tap_picture(evening);
    }),
];

/// What the guide cannot draw: it has no picture for these.
const OWN: &[Scene] = &[
    ("opening", ALL, |evening| {
        evening.tell(Tell::Today(invented::Morning::usual().page()));
        evening.act(Act::Watch(video()));
        evening.tell(about(vec![SPONSOR]));
    }),
    ("across", &[0, 1], |evening| {
        plays(evening, vec![SPONSOR]);
        tap_picture(evening);
        evening.act(Act::Full);
    }),
    ("paused", ALL, |evening| {
        plays(evening, vec![SPONSOR]);
        tap_picture(evening);
        evening.act(Act::PlayOrPause);
        says(evening, Playback::Paused { at_ms: NOW });
    }),
    ("captions", ALL, |evening| {
        plays(evening, vec![SPONSOR]);
        let text = "The left eye sees only red, and the right one only blue.";
        says(evening, Playback::Caption(Some(text.to_owned())));
    }),
];

fn out() -> Option<PathBuf> {
    let out = env::var_os("TROCHLEA_DRAWN").map(PathBuf::from)?;
    fs::create_dir_all(&out).unwrap();
    Some(out)
}

/// The same states for the drawing code of the guide.
fn for_the_guide() -> Value {
    let second = |ms: u32| ms / 1000;
    let cut = |cut: Cut| json!([[second(cut.from_ms), second(cut.to_ms), "Sponsor"]]);
    let row = |words: &[&str], on: usize| -> Value {
        let word = |(i, text): (usize, &&str)| json!({ "text": text, "on": i == on });
        words.iter().enumerate().map(word).collect()
    };
    let menu = json!([
        row(&["0.5×", "0.75×", "1×", "1.25×", "1.5×", "2×"], 2),
        row(
            &["Auto", "2160p", "1440p", "1080p", "720p", "480p", "360p"],
            0
        ),
        row(
            &["No captions", "English", "Deutsch", "Español", "Français"],
            0
        ),
    ]);
    let stuck = |what: &str, next: &str, once: bool| {
        let mut acts = vec![json!({ "text": "Open in the browser", "mark": "away" })];
        if once {
            acts.push(json!({ "text": "Try once" }));
        }
        json!({
            "as": "trouble", "sizes": ["486x1075", "1280x800"],
            "trouble": { "picture": "night/s02.jpg", "what": what, "next": next, "acts": acts },
        })
    };
    json!({
        "title": video().title, "channel": video().channel.name,
        "length": second(LENGTH), "clock": "31:05",
        "now": second(NOW), "nowText": "17:56", "nowMoment": 7,
        "step": STEP, "offset": 0.5, "skipped": cut(SPONSOR), "frame": "frames/s02.jpg",
        "states": {
            "video": {}, "controls": {}, "end": {},
            "noted": { "as": "controls", "noted": true, "skipped": cut(LATE) },
            "skipped": { "skipped": cut(LATE) },
            "drag": {
                "sizes": ["486x1075", "1280x800"], "frame": "moments/008.jpg",
                "drag": { "to": second(DRAGGED), "text": "21:30", "moment": 8 },
            },
            "menu": { "sizes": ["486x1075", "1280x800"], "menu": menu },
            "refused": stuck(
                "YouTube refuses at the moment",
                "It is not about this video, and nothing is broken. The app tries again by itself at 07:25.",
                true,
            ),
            "changed": stuck(
                "YouTube changed something, and videos do not play",
                "There is no repair yet. The app looks for one by itself, and videos play again as soon as it is there.",
                false,
            ),
            "large": { "as": "controls", "view": { "large": 1.5 }, "sizes": ["486x1075", "1280x800"] },
        },
    })
}

#[test]
fn every_state_of_watching_can_be_drawn_at_every_size() {
    let out = out();
    let only = env::var("TROCHLEA_ONLY").unwrap_or_default();
    let mut evening = Evening::new();
    let scenes = SCENES.iter().chain(OWN);
    for (name, sizes, scene) in scenes.filter(|(name, ..)| name.contains(&only)) {
        for size in sizes.iter().map(|i| SIZES[*i]) {
            evening.begin();
            evening.size(size);
            scene(&mut evening);
            let seen = evening.look();
            if *name == "drag" {
                evening.hands.release(1.0, 1.0);
            }
            let bright = seen.pixels().filter(|pixel| pixel[0] > 150).count();
            assert!(bright > 1500, "{name} at {}: only {bright} pixels", size.0);
            if let Some(out) = &out {
                seen.save(out.join(format!("watch-{name}-{}.png", size.0)))
                    .unwrap();
            }
        }
    }
    let Some(out) = &out else { return };
    let strip: Vec<Value> = invented::moments(LENGTH)
        .iter()
        .map(|moment| {
            json!({
                "face": moment.face.map(|face| {
                    [face.left, face.top, face.right - face.left, face.bottom - face.top]
                }),
                "contrast": moment.contrast,
                "look": moment.look.iter().flatten().collect::<Vec<_>>(),
            })
        })
        .collect();
    let file = json!({ "watch": for_the_guide(), "strip": strip });
    fs::write(
        out.join("chosen-watch.json"),
        serde_json::to_vec_pretty(&file).unwrap(),
    )
    .unwrap();
}

fn begins(size: Size) -> Evening {
    let mut evening = Evening::new();
    evening.size(size);
    plays(&mut evening, vec![SPONSOR]);
    evening.asks();
    evening
}

fn controls(evening: &Evening) -> bool {
    !evening.screens.over_the_video().is_empty()
}

#[test]
fn a_tap_brings_the_controls_and_they_go_by_themselves() {
    let evening = begins(PHONE);
    assert!(!controls(&evening), "nothing lies on the picture");
    tap_picture(&evening);
    assert!(controls(&evening));
    evening.hands.wait(Duration::from_secs(5));
    assert!(!controls(&evening), "they are still there");
    tap_picture(&evening);
    tap_picture(&evening);
    assert!(!controls(&evening), "a second tap takes them away");
    assert!(evening.asks().is_empty());
}

#[test]
fn every_key_says_what_it_does() {
    for_every_key(PHONE);
}

#[test]
fn every_key_works_across_the_window_too() {
    let mut evening = begins(PHONE);
    tap_picture(&evening);
    tap(&evening, "Full screen");
    keys_of(&mut evening);
}

fn for_every_key(size: Size) {
    let mut evening = begins(size);
    tap_picture(&evening);
    keys_of(&mut evening);
}

fn keys_of(evening: &mut Evening) {
    evening.asks();
    let press = |evening: &Evening, what: &str| -> Vec<Ask> {
        tap(evening, what);
        evening.asks()
    };
    let jump = |to_ms| vec![Ask::Control(Control::Jump { to_ms })];
    assert_eq!(press(evening, "Ten seconds on"), jump(NOW + 10_000));
    assert_eq!(press(evening, "Ten seconds back"), jump(NOW));
    assert_eq!(press(evening, "Pause"), [Ask::Control(Control::Pause)]);
    says(evening, Playback::Paused { at_ms: NOW });
    assert_eq!(press(evening, "Play"), [Ask::Control(Control::Play)]);
    says(evening, Playback::Playing { at_ms: NOW });
    let menu = "Speed, sharpness and captions";
    assert!(press(evening, menu).is_empty());
    assert_eq!(press(evening, "1.25×"), [Ask::Control(Control::Speed(125))]);
    assert_eq!(
        press(evening, "1080p"),
        [Ask::Control(Control::Quality(Some(1080)))]
    );
    assert_eq!(
        press(evening, "English"),
        [Ask::Control(Control::Captions(Some(0)))]
    );
}

#[test]
fn a_tap_on_the_strip_jumps_there_and_a_hand_takes_the_time_along() {
    let evening = begins(DESKTOP);
    tap_picture(&evening);
    let (_, y) = at(&evening, "strip");
    evening.hands.tap(320.0, y);
    let to = |asks: Vec<Ask>| match asks.as_slice() {
        [Ask::Control(Control::Jump { to_ms })] => *to_ms,
        other => panic!("{other:?}"),
    };
    let quarter = to(evening.asks());
    assert!(quarter.abs_diff(LENGTH / 4) < 2_000, "{quarter}");
    // He takes the time by its piece of bone, and moves it by half the window.
    let (x, y) = at(&evening, "time");
    evening
        .hands
        .drag((x, y), (640.0, 0.0), Duration::from_millis(400));
    let moved = to(evening.asks());
    assert!(moved.abs_diff(quarter + LENGTH / 2) < 6_000, "{moved}");
}

#[test]
fn he_goes_to_a_page_and_finds_the_video_waiting() {
    let mut evening = begins(DESKTOP);
    tap_picture(&evening);
    tap(&evening, "More like this");
    let page = Page::MoreLikeThis(video().id);
    assert_eq!(
        evening.asks(),
        [Ask::Control(Control::Pause), Ask::Show(page)]
    );
    evening.act(Act::Back);
    assert!(evening.asks().is_empty(), "it is still open");
    says(&mut evening, Playback::Paused { at_ms: NOW });
    assert!(controls(&evening));
    // Another video took its place meanwhile, so it opens again.
    evening.act(Act::Go(Place::MoreLikeThis(Box::new(video()))));
    evening.act(Act::Watch(invented::video(5)));
    evening.asks();
    evening.act(Act::Back);
    assert_eq!(evening.asks(), [Ask::Control(Control::Stop)]);
    evening.act(Act::Back);
    assert_eq!(evening.asks(), [Ask::Watch(video())]);
    evening.act(Act::Back);
    assert_eq!(evening.asks(), [Ask::Control(Control::Stop)]);
}

#[test]
fn the_keyboard_plays_jumps_and_leaves() {
    let mut evening = begins(DESKTOP);
    evening.hands.write(" ");
    assert_eq!(evening.asks(), [Ask::Control(Control::Pause)]);
    says(&mut evening, Playback::Paused { at_ms: NOW });
    evening.hands.key(Key::RightArrow);
    let to_ms = NOW + 10_000;
    assert_eq!(evening.asks(), [Ask::Control(Control::Jump { to_ms })]);
    evening.hands.key(Key::Escape);
    assert_eq!(evening.asks(), [Ask::Control(Control::Stop)]);
}

#[test]
fn a_window_without_a_size_survives_every_page() {
    let mut evening = Evening::new();
    // That is how a window begins, before the desktop has given it a place. Some desktops make it very small later.
    for (width, height) in [
        (0.0, 0.0),
        (1.0, 1.0),
        (120.0, 40.0),
        (40.0, 900.0),
        (2000.0, 30.0),
    ] {
        for large in [1.0, 1.6] {
            evening.begin();
            evening.size(("none", width, height, 0.0, 0.0));
            evening.large(large);
            evening.tell(Tell::Today(invented::Morning::usual().page()));
            evening.act(Act::Go(Place::New));
            evening.tell(Tell::New(invented::new()));
            evening.act(Act::Go(Place::Settings));
            evening.tell(Tell::Settings(invented::settings()));
            evening.act(Act::Watch(video()));
            evening.tell(about(vec![SPONSOR]));
            says(&mut evening, Playback::Skipped(LATE));
            evening.act(Act::Menu);
            evening.act(Act::Full);
            let until = common::now().timestamp();
            says(&mut evening, Playback::Trouble(Trouble::Refused { until }));
        }
    }
}

#[test]
fn a_video_that_nobody_sees_goes_on_with_its_sound() {
    let mut evening = begins(PHONE);
    evening.look();
    let second = |evening: &mut Evening| {
        says(evening, Playback::Playing { at_ms: NOW });
        evening.hands.wait(Duration::from_millis(400));
    };
    // The player speaks once a second. The desktop does not ask the window to draw.
    for _ in 0..8 {
        second(&mut evening);
    }
    assert_eq!(evening.asks(), [Ask::Control(Control::SoundOnly(true))]);
    evening.look();
    evening.settled();
    assert_eq!(evening.asks(), [Ask::Control(Control::SoundOnly(false))]);
    // As long as it is drawn, nothing changes.
    for _ in 0..8 {
        second(&mut evening);
        evening.look();
    }
    assert!(evening.asks().is_empty());
}

/// The number that a frame of the real video shows: 16 bars, the lowest bit at the left. `None`: there is no such frame.
fn number(seen: &RgbaImage, picture: [f64; 4]) -> Option<u32> {
    let [x, y, width, height] = picture;
    let light = |across: f64, down: f64| {
        let place = |v: f64| (v * f64::from(PIXELS)) as u32;
        let at = seen.get_pixel(place(x + across * width), place(y + down * height));
        at[0]
    };
    // Below the bars there is noise, neither black nor white. Here no key and no strip covers it.
    let noise = light(0.8, 0.7);
    let bars: Vec<u8> = (0..16)
        .map(|bar| light((f64::from(bar) * 20.0 + 10.0) / 320.0, 0.3))
        .collect();
    let clear = bars.iter().all(|bar| *bar < 60 || *bar > 180);
    (clear && noise > 40).then(|| {
        let bit = |(i, bar): (usize, &u8)| u32::from(*bar > 128) << i;
        bars.iter().enumerate().map(bit).sum()
    })
}

/// The minute of film. Its length has to be true: marks for skipping belong to a cut of just that length.
fn minute() -> Video {
    Video {
        seconds: Some(60),
        ..video()
    }
}

/// The real player and the real screens together. Time is real here.
struct Together {
    evening: Evening,
    cinema: film::Cinema,
    picture: [f64; 4],
}

impl Together {
    fn new(size: Size) -> Self {
        let mut evening = Evening::new();
        evening.size(size);
        let cinema = film::Cinema::new(evening.screens.frames());
        evening.act(Act::Watch(minute()));
        evening.asks();
        cinema.open(minute());
        let (width, height) = (f64::from(size.1), f64::from(size.2));
        let wide = width.min(height * 16.0 / 9.0);
        let high = wide * 9.0 / 16.0;
        let picture = [(width - wide) / 2.0, (height - high) / 2.0, wide, high];
        Self {
            evening,
            cinema,
            picture,
        }
    }

    /// Tells each side what the other one says, and looks at the screen.
    fn look(&mut self) -> Option<u32> {
        for ask in self.evening.asks() {
            if let Ask::Control(control) = ask {
                self.cinema.does(control);
            }
        }
        for playback in self.cinema.said() {
            self.evening.tell(Tell::Playback(playback));
        }
        number(&self.evening.hands.look(), self.picture)
    }

    /// Until the frame on the screen is one of these.
    fn until(&mut self, what: &str, is: impl Fn(u32) -> bool) -> u32 {
        let began = Instant::now();
        let mut last = None;
        while began.elapsed() < Duration::from_secs(40) {
            last = self.look();
            if let Some(number) = last.filter(|number| is(*number)) {
                return number;
            }
            thread::sleep(Duration::from_millis(10));
        }
        panic!("{what}: the last frame was {last:?}");
    }

    fn save(&self, name: &str) {
        if let Some(out) = out() {
            self.evening.hands.look().save(out.join(name)).unwrap();
        }
    }
}

#[test]
fn a_real_video_plays_and_does_what_he_wants() {
    let mut both = Together::new(DESKTOP);
    let first = both.until("it begins", |number| number > 5);
    let later = both.until("it goes on", |number| number > first + 15);
    assert!(later < 300, "it was at {later}");
    assert!(!controls(&both.evening), "something lies on the picture");
    both.save("real-plays.png");

    tap_picture(&both.evening);
    tap(&both.evening, "Pause");
    both.look();
    thread::sleep(Duration::from_millis(400));
    let stands = both.look().unwrap();
    thread::sleep(Duration::from_millis(400));
    assert_eq!(both.look(), Some(stands), "it does not stand still");
    both.save("real-paused.png");

    // Half a minute on, by the strip: a minute is as wide as the window.
    let (_, y) = at(&both.evening, "strip");
    both.evening.hands.tap(640.0, y);
    let there = both.until("the jump", |number| number.abs_diff(900) < 40);
    tap(&both.evening, "Play");
    both.until("it plays from there", |number| number > there + 10);
    both.save("real-jumped.png");

    tap(&both.evening, "Ten seconds back");
    both.until("ten seconds back", |number| (560..800).contains(&number));

    // To the last second, and over the end.
    if !controls(&both.evening) {
        tap_picture(&both.evening);
    }
    both.evening.hands.tap(1262.0, y);
    let began = Instant::now();
    while !both
        .evening
        .screens
        .over_the_video()
        .iter()
        .any(|(text, _)| text == "Play it again")
    {
        both.look();
        assert!(began.elapsed() < Duration::from_secs(40), "it never ends");
        thread::sleep(Duration::from_millis(10));
    }
    both.save("real-end.png");
    tap(&both.evening, "Play it again");
    both.until("it begins again", |number| (3..200).contains(&number));
}

#[test]
fn d40_a_real_sponsor_is_skipped_and_he_can_go_back_to_it() {
    let mut both = Together::new(PHONE);
    both.until("it begins", |number| number > 2);
    tap_picture(&both.evening);
    let (_, y) = at(&both.evening, "strip");
    // The ninth second. The sponsor is from the tenth to the twentieth.
    both.evening.hands.tap((9.0 / 60.0 * 486.0) as f32, y);
    both.until("the ninth second", |number| (255..300).contains(&number));
    both.until("the sponsor is skipped", |number| number >= 600);
    let began = Instant::now();
    while !both
        .evening
        .screens
        .over_the_video()
        .iter()
        .any(|(text, _)| text == "Go back")
    {
        both.look();
        assert!(began.elapsed() < Duration::from_secs(10), "nobody says so");
    }
    both.save("real-skipped.png");
    tap(&both.evening, "Go back");
    both.until("he sees it after all", |number| {
        (300..420).contains(&number)
    });
}
