//! The first page: every state of it at every size, and everything that he can do there.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::{env, fs, path::PathBuf, time::Duration};

use common::{Evening, SIZES, guide, invented, invented::Morning};
use serde_json::{Map, Value, json};
use slint::platform::Key;
use trochlea_core::Trouble;
use trochlea_screens::{
    messages::{Around, Ask, Deed, Notice, Offered, Page, Refusal, Tell},
    pages::{Act, Place},
};

const PHONE: (&str, f32, f32, f64, f64) = SIZES[0];
const DESKTOP: (&str, f32, f32, f64, f64) = SIZES[2];

type Scene = (&'static str, fn(&mut Evening));

fn morning(evening: &mut Evening, morning: Morning) {
    evening.tell(Tell::Today(morning.page()));
}

/// Rolls until a picture is in sight, as the guide does it for its drawings, and gives the middle of it.
fn find(evening: &Evening, number: usize) -> (f32, f32) {
    let foot = evening.window().height - evening.window().bottom - 48.0;
    let [_, y, _, height] = evening.screens.stands(number - 1).unwrap();
    let below = y + height + 60.0 - foot;
    let above = evening.window().top - y;
    if below > 0.0 {
        evening.hands.scroll(20.0, 300.0, below as f32);
    } else if above > 0.0 {
        evening.hands.scroll(20.0, 300.0, -above as f32);
    }
    let [x, y, width, height] = evening.screens.stands(number - 1).unwrap();
    ((x + width / 2.0) as f32, (y + height / 2.0) as f32)
}

/// He taps a picture, and waits.
fn tap(evening: &mut Evening, number: usize) {
    let (x, y) = find(evening, number);
    evening.hands.tap(x, y);
    evening.pages.light(number - 1);
    evening.settled();
    evening.hands.wait(Duration::from_millis(800));
}

const SCENES: &[Scene] = &[
    ("rest", |evening| morning(evening, Morning::usual())),
    ("light-3", |evening| {
        morning(evening, Morning::usual());
        tap(evening, 3);
    }),
    ("light-4", |evening| {
        morning(evening, Morning::usual());
        tap(evening, 4);
    }),
    ("light-7", |evening| {
        morning(evening, Morning::usual());
        tap(evening, 7);
    }),
    ("light-8", |evening| {
        morning(evening, Morning::usual());
        tap(evening, 8);
    }),
    ("light-12", |evening| {
        morning(evening, Morning::usual());
        tap(evening, 12);
    }),
    ("refused", |evening| {
        morning(evening, Morning::usual());
        tap(evening, 4);
        morning(evening, Morning::usual().is(4, Offered::Refused));
    }),
    ("refused-later", |evening| {
        morning(evening, Morning::usual().is(4, Offered::Refused));
    }),
    ("put-away", |evening| {
        morning(evening, Morning::usual().is(4, Offered::PutAway));
        tap(evening, 4);
    }),
    ("browser", |evening| {
        morning(evening, Morning::usual().only_in_the_browser(6));
        tap(evening, 6);
    }),
    ("offline", |evening| {
        morning(evening, Morning::usual().says(Notice::Offline));
    }),
    ("nearly", |evening| {
        morning(evening, Morning::usual().says(Notice::NextIsBeingChosen));
    }),
    ("charger", |evening| {
        morning(evening, Morning::usual().says(Notice::NextWaitsForCharger));
    }),
    ("trouble", |evening| {
        let until = common::now().timestamp() + jiff::SignedDuration::from_mins(15);
        let trouble = Trouble::Refused { until };
        morning(evening, Morning::usual().says(Notice::Trouble(trouble)));
    }),
    ("ready", |evening| {
        morning(evening, Morning::usual().says(Notice::NextIsReady));
    }),
    ("restored", |evening| {
        let copy = invented::ago(0, 12);
        morning(evening, Morning::usual().says(Notice::Restored { copy }));
    }),
    ("nine", |evening| morning(evening, Morning::new(9))),
    ("few-5", |evening| morning(evening, Morning::new(5))),
    ("few-2", |evening| morning(evening, Morning::new(2))),
    ("few-1", |evening| morning(evening, Morning::new(1))),
    ("related", |evening| {
        morning(evening, Morning::usual());
        let video = invented::video(8);
        let id = video.id.clone();
        evening.act(Act::Go(Place::MoreLikeThis(Box::new(video))));
        evening.tell(Tell::MoreLikeThis {
            video: id,
            offers: Ok((0..12).map(invented::offer).collect()),
        });
    }),
    ("large", |evening| {
        evening.large(1.5);
        morning(evening, Morning::usual());
    }),
    ("large-light-4", |evening| {
        evening.large(1.5);
        morning(evening, Morning::usual());
        tap(evening, 4);
    }),
];

fn out() -> Option<PathBuf> {
    let out = env::var_os("TROCHLEA_DRAWN").map(PathBuf::from)?;
    fs::create_dir_all(&out).unwrap();
    Some(out)
}

#[test]
fn every_first_page_can_be_drawn_at_every_size() {
    let out = out();
    let only = env::var("TROCHLEA_ONLY").unwrap_or_default();
    let mut evening = Evening::new();
    let mut chosen = Map::new();
    for (name, scene) in SCENES.iter().filter(|(name, _)| name.contains(&only)) {
        for size in SIZES {
            evening.begin();
            evening.size(size);
            scene(&mut evening);
            let seen = evening.look();
            // Something is in the light: the eye has a place to begin.
            let bright = seen.pixels().filter(|pixel| pixel[0] > 150).count();
            assert!(
                bright > 2000,
                "{name} at {}: only {bright} pixels are bright",
                size.0
            );
            if let Some(out) = &out {
                seen.save(out.join(format!("first-{name}-{}.png", size.0)))
                    .unwrap();
            }
        }
        if let Some((_, mut page)) = guide::page(&evening.pages.shown(&common::now())) {
            if name.starts_with("large") {
                page["view"] = json!({ "large": 1.5 });
            }
            chosen.insert((*name).to_owned(), page);
        }
    }
    if let Some(out) = &out {
        let file = serde_json::to_vec_pretty(&Value::Object(chosen)).unwrap();
        fs::write(out.join("chosen-first.json"), file).unwrap();
    }
}

#[test]
fn endless_mode_goes_on_below_and_ends_with_a_line() {
    let out = out();
    let mut evening = Evening::new();
    for size in SIZES {
        evening.begin();
        evening.size(size);
        morning(&mut evening, Morning::usual().endless(17));
        for (part, by) in [("goes-on", 900.0), ("end", 99_999.0)] {
            evening.hands.scroll(20.0, 300.0, by);
            let seen = evening.look();
            if let Some(out) = &out {
                seen.save(out.join(format!("endless-{part}-{}.png", size.0)))
                    .unwrap();
            }
        }
        // The light goes to a page that slept until now.
        let (x, y) = find(&evening, 20);
        evening.hands.tap(x, y);
        evening.settled();
        let seen = evening.look();
        if let Some(out) = &out {
            seen.save(out.join(format!("endless-light-20-{}.png", size.0)))
                .unwrap();
        }
        let [_, top, _, height] = evening.screens.stands(19).unwrap();
        let foot = evening.window().height - evening.window().bottom - 48.0;
        assert!(
            top >= -0.5 && top + height <= foot + 0.5,
            "{}: {top}",
            size.0
        );
    }
}

/// Play and "Not for me" are clear of the tools, in a window where picture and words do not fit together.
fn can_be_pressed(evening: &Evening, when: &str) {
    let foot = evening.window().height - 48.0;
    let play = evening.screens.plate().unwrap();
    for [_, y, _, height] in [play, evening.screens.presses()[0]] {
        assert!(
            y > 0.0 && y + height <= foot,
            "{when}: something to press stands at {y}, and the tools begin at {foot}"
        );
    }
}

#[test]
fn a_low_window_begins_with_play_in_sight() {
    let mut evening = Evening::new();
    // The layout decides from which height on picture and words do not fit together.
    let mut size = SIZES[3];
    let rolled = loop {
        evening.begin();
        evening.size(size);
        evening.large(1.5);
        morning(&mut evening, Morning::new(12));
        can_be_pressed(&evening, "at the start");
        let rolled = evening.screens.rolled();
        if rolled > 0.0 {
            break rolled;
        }
        size.2 -= 20.0;
        assert!(size.2 > 300.0, "no window is too low for the page");
    };
    let low = |evening: &mut Evening| {
        evening.size(size);
        evening.large(1.5);
    };
    // He pulls the window to this size while the page is there.
    evening.size(DESKTOP);
    low(&mut evening);
    can_be_pressed(&evening, "after another window");
    // The page was laid out for another window before he sees it for the first time in this one.
    evening.begin();
    evening.size(DESKTOP);
    morning(&mut evening, Morning::new(12));
    evening.begin();
    low(&mut evening);
    morning(&mut evening, Morning::new(12));
    assert_eq!(evening.screens.rolled(), rolled);
    // He rolls it himself, goes away and comes back: the page is where he left it.
    evening.hands.scroll(20.0, 200.0, -9999.0);
    assert_eq!(evening.screens.rolled(), 0.0);
    evening.act(Act::Go(Place::New));
    evening.act(Act::Back);
    assert_eq!(evening.screens.rolled(), 0.0);
}

/// Ten pictures of each movement, 40 ms apart.
#[test]
fn a_movement_can_be_watched() {
    let Some(out) = out() else { return };
    let mut evening = Evening::new();
    for (size, lights) in [(PHONE, [4, 7, 1]), (DESKTOP, [4, 7, 1])] {
        evening.begin();
        evening.size(size);
        morning(&mut evening, Morning::usual());
        evening.look();
        // Every picture has been read before the film begins.
        for number in lights {
            tap(&mut evening, number);
            evening.look();
        }
        for number in lights {
            let (x, y) = find(&evening, number);
            evening.hands.press(x, y);
            evening.hands.release(x, y);
            evening.screens.laid();
            for step in 0..=10 {
                let name = format!("film-{}-to-{number}-{:03}.png", size.0, step * 40);
                evening.hands.look().save(out.join(name)).unwrap();
                evening.hands.wait(Duration::from_millis(40));
            }
            evening.settled();
            evening.hands.wait(Duration::from_millis(800));
        }
    }
}

/// The middle of Play, or of what stands in its place.
fn plate(evening: &Evening) -> (f32, f32) {
    middle(evening.screens.plate().unwrap())
}

fn middle([x, y, width, height]: [f64; 4]) -> (f32, f32) {
    ((x + width / 2.0) as f32, (y + height / 2.0) as f32)
}

fn begins(size: (&str, f32, f32, f64, f64)) -> Evening {
    let mut evening = Evening::new();
    evening.size(size);
    morning(&mut evening, Morning::new(12));
    evening.asks();
    evening
}

#[test]
fn a_tap_moves_the_light_and_only_play_plays() {
    let mut evening = begins(PHONE);
    for number in [2, 6, 12] {
        tap(&mut evening, number);
        assert!(evening.asks().is_empty(), "the light asks for nothing");
        let (x, y) = plate(&evening);
        evening.hands.tap(x, y);
        let video = invented::video(number - 1);
        assert_eq!(evening.asks(), [Ask::Watch(video)]);
        evening.leaves_the_video();
        evening.hands.wait(Duration::from_millis(800));
    }
}

#[test]
fn a_second_tap_on_the_same_place_does_nothing() {
    let evening = begins(PHONE);
    // Each picture of the phone, where Play may come to lie under the finger.
    for number in [2, 3, 4, 5, 7, 9, 10, 12] {
        let (x, y) = find(&evening, number);
        evening.hands.press(x, y);
        evening.hands.release(x, y);
        evening.hands.wait(Duration::from_millis(250));
        let lit = evening.screens.lit();
        evening.hands.press(x + 5.0, y - 5.0);
        evening.hands.release(x + 5.0, y - 5.0);
        evening.settled();
        assert!(evening.asks().is_empty(), "video {number}");
        assert_eq!(evening.screens.lit(), lit, "video {number}");
        evening.hands.wait(Duration::from_millis(800));
    }
}

#[test]
fn r2_not_for_me_and_its_undo() {
    let mut evening = begins(PHONE);
    tap(&mut evening, 4);
    let video = invented::video(3);
    let refuse = Deed::Refuse(Refusal::Video(video));
    let (x, y) = middle(evening.screens.presses()[0]);
    evening.hands.press(x, y);
    evening.hands.release(x, y);
    assert_eq!(evening.asks(), [Ask::Do(refuse.clone())]);
    morning(&mut evening, Morning::new(12).is(4, Offered::Refused));
    // The light stays, and Undo stands where Play was. It is not pressed by a second tap.
    assert_eq!(evening.screens.lit(), Some(3));
    evening.hands.wait(Duration::from_millis(800));
    let (x, y) = plate(&evening);
    evening.hands.tap(x, y);
    assert_eq!(evening.asks(), [Ask::Undo(refuse)]);
}

#[test]
fn r2_one_step_further_is_the_whole_channel() {
    let mut evening = begins(DESKTOP);
    tap(&mut evening, 4);
    evening.act(Act::Do(Deed::Refuse(Refusal::Video(invented::video(3)))));
    morning(&mut evening, Morning::new(12).is(4, Offered::Refused));
    evening.hands.wait(Duration::from_millis(800));
    evening.asks();
    let (x, y) = middle(evening.screens.presses()[0]);
    evening.hands.tap(x, y);
    let channel = invented::video(3).channel;
    let further = Deed::Refuse(Refusal::Channel(channel));
    assert_eq!(evening.asks(), [Ask::Do(further.clone())]);
    evening.settled();
    evening.hands.wait(Duration::from_millis(800));
    let (x, y) = plate(&evening);
    evening.hands.tap(x, y);
    assert_eq!(evening.asks(), [Ask::Undo(further)]);
}

#[test]
fn arrows_move_the_light_and_enter_plays() {
    {
        let evening = begins(DESKTOP);
        evening.hands.key(Key::RightArrow);
        evening.hands.key(Key::RightArrow);
        assert_eq!(evening.screens.lit(), Some(2));
        evening.hands.key(Key::LeftArrow);
        assert_eq!(evening.screens.lit(), Some(1));
        evening.hands.key(Key::DownArrow);
        let below = evening.screens.lit().unwrap();
        assert!(below > 2, "the next row: {below}");
        evening.hands.key(Key::UpArrow);
        assert!(evening.screens.lit().unwrap() < below);
        evening.asks();
        let lit = evening.screens.lit().unwrap();
        evening.hands.key(Key::Return);
        assert_eq!(evening.asks(), [Ask::Watch(invented::video(lit))]);
    }
}

#[test]
fn the_mouse_takes_the_light_along_in_a_wide_window() {
    let evening = begins(DESKTOP);
    let (x, y) = find(&evening, 6);
    evening.hands.move_to(x, y);
    evening.settled();
    assert_eq!(evening.screens.lit(), Some(5));
    // From there to Play: what is on the way does not take the light.
    let (to_x, to_y) = plate(&evening);
    let [x, y, width, height] = evening.screens.stands(5).unwrap();
    let from = ((x + width / 2.0) as f32, (y + height / 2.0) as f32);
    for step in 0..=20 {
        let part = step as f32 / 20.0;
        let at = |from: f32, to: f32| from + (to - from) * part;
        evening.hands.move_to(at(from.0, to_x), at(from.1, to_y));
        evening.hands.wait(Duration::from_millis(16));
    }
    assert_eq!(
        evening.screens.lit(),
        Some(5),
        "the light went away under way"
    );
}

#[test]
fn the_mouse_leaves_a_narrow_page_alone() {
    let evening = begins(PHONE);
    let (x, y) = find(&evening, 3);
    evening.hands.move_to(x, y);
    evening.settled();
    assert_eq!(evening.screens.lit(), Some(0));
}

#[test]
fn he_finds_the_page_as_he_left_it() {
    let mut evening = begins(PHONE);
    tap(&mut evening, 9);
    let (left, rolled) = (evening.look(), evening.screens.rolled());
    assert!(rolled > 0.0);
    evening.act(Act::Go(Place::New));
    evening.tell(Tell::New(invented::new()));
    evening.act(Act::Back);
    assert_eq!(evening.screens.rolled(), rolled);
    assert!(left == evening.look(), "the page looks different");
    // The app tells the page again. The light stays on its video, wherever that is now.
    let mut again = Morning::new(12);
    again.twelve.swap(8, 9);
    morning(&mut evening, again);
    assert_eq!(evening.screens.lit(), Some(9));
}

#[test]
fn without_movement_everything_is_there_at_once() {
    let mut evening = begins(PHONE);
    let around = evening.pages.around;
    evening.tell(Tell::Around(Around {
        still: true,
        ..around
    }));
    evening.screens.light(4);
    let at_once = evening.look();
    evening.settled();
    assert!(at_once == evening.look(), "something still moved");
}

#[test]
fn d54_more_like_this_has_a_way_back_and_says_what_it_is_like() {
    let mut evening = begins(DESKTOP);
    let video = invented::video(8);
    evening.act(Act::Go(Place::MoreLikeThis(Box::new(video.clone()))));
    let page = Page::MoreLikeThis(video.id.clone());
    assert_eq!(evening.asks(), [Ask::Show(page)]);
    let shown = evening.pages.shown(&common::now());
    assert!(shown.back);
    assert_eq!(
        shown.notice.unwrap().text,
        "More like Not Every Bee Makes Honey"
    );
    evening.tell(Tell::MoreLikeThis {
        video: video.id,
        offers: Err(Trouble::Offline),
    });
    evening.look();
    evening.act(Act::Back);
    assert_eq!(
        evening.screens.lit(),
        Some(0),
        "the first page is there again"
    );
}

#[test]
fn d48_the_new_page_comes_when_he_wants_it() {
    let mut evening = begins(PHONE);
    morning(&mut evening, Morning::usual().says(Notice::NextIsReady));
    evening.act(Act::ShowToday);
    assert_eq!(evening.asks(), [Ask::ShowToday]);
}
