//! Every page of words and every list, drawn without a window.
//!
//! With `TROCHLEA_DRAWN=folder` the pictures are written there, together with `chosen.json`, from which the drawing code of
//! the design guide draws the same pages.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::{collections::BTreeMap, env, fs, path::PathBuf};

use common::{Evening, SIZES, guide, invented};
use jiff::SignedDuration;
use serde_json::{Map, Value, json};
use slint::platform::Key;
use trochlea_core::Trouble;
use trochlea_screens::{
    messages::{Ask, Deed, Import, Listing, More, Page, Refusal, Search, Tell, Today},
    pages::{Act, Filter, Place},
};

/// Goes to a page, and tells what stands there.
type Scene = fn(&mut Evening);

fn go(evening: &mut Evening, act: Act) -> Vec<Ask> {
    evening.act(act);
    evening.asks()
}

fn search(evening: &mut Evening, words: &str) -> Search {
    go(evening, Act::Go(Place::Search));
    evening.typed(words);
    let asked = evening.asks();
    let Some(Ask::Show(Page::Search(search))) = asked.last() else {
        panic!("he pressed Enter: {asked:?}");
    };
    search.clone()
}

fn found(evening: &mut Evening) {
    let search = search(evening, "how maps are drawn");
    evening.tell(Tell::Found(search, invented::found()));
}

fn refused(evening: &mut Evening, count: usize) {
    go(evening, Act::Go(Place::Refused));
    let things = Ok(invented::refused(count));
    evening.tell(Tell::Refused {
        things,
        more: false,
    });
}

fn followed(evening: &mut Evening, count: usize) {
    go(evening, Act::Go(Place::Followed));
    evening.tell(Tell::Followed(Ok(invented::followed(count))));
}

fn new(evening: &mut Evening, listing: Listing) {
    go(evening, Act::Go(Place::New));
    evening.tell(Tell::New(listing));
}

const NONE: Listing = Listing::Rows {
    rows: Vec::new(),
    more: More::End,
};

/// The names are those of the gallery. What the gallery does not have stands behind the empty line.
const SCENES: &[(&str, Scene)] = &[
    ("start", |evening| {
        evening.tell(Tell::Today(Today::NothingToStartFrom))
    }),
    ("night-now", |evening| {
        evening.tell(Tell::Today(Today::BeingChosen))
    }),
    ("night-waits", |evening| {
        evening.tell(Tell::Today(Today::WaitsForCharger))
    }),
    ("import", |evening| {
        go(evening, Act::Go(Place::Import));
    }),
    ("import-done", |evening| {
        go(evening, Act::Go(Place::Import));
        evening.tell(Tell::Import(Import::Done {
            channels: 41,
            watched: 3208,
            left_out: invented::LEFT_OUT,
        }));
    }),
    ("import-wrong", |evening| {
        go(evening, Act::Go(Place::Import));
        evening.tell(Tell::Import(Import::Trouble(Trouble::NoExport)));
    }),
    ("import-no-chooser", |evening| {
        go(evening, Act::Go(Place::Import));
        evening.tell(Tell::Import(Import::NoChooser));
    }),
    ("settings", |evening| {
        go(evening, Act::Go(Place::Settings));
        evening.tell(Tell::Settings(invented::settings()));
    }),
    ("new", |evening| new(evening, invented::new())),
    ("new-none", |evening| new(evening, NONE)),
    ("history", |evening| {
        go(evening, Act::Go(Place::History));
        evening.tell(Tell::History(invented::history()));
    }),
    ("history-sure", |evening| {
        go(evening, Act::Go(Place::History));
        evening.tell(Tell::History(invented::history()));
        go(evening, Act::AreYouSure(invented::video(3).id));
    }),
    ("history-none", |evening| {
        go(evening, Act::Go(Place::History));
        evening.tell(Tell::History(NONE));
    }),
    ("search", found),
    ("search-end", |evening| {
        found(evening);
        evening.hands.scroll(120.0, 400.0, 9999.0);
    }),
    ("search-date", |evening| {
        found(evening);
        go(evening, Act::Open(Filter::When));
    }),
    ("search-none", |evening| {
        search(evening, "plorfnagle");
        go(
            evening,
            Act::Length(Some(trochlea_screens::messages::Length::From3To20Minutes)),
        );
        let search = Search {
            words: "plorfnagle".to_owned(),
            length: Some(trochlea_screens::messages::Length::From3To20Minutes),
            when: None,
        };
        evening.tell(Tell::Found(search, NONE));
    }),
    ("channel", |evening| {
        let channel = invented::channel("The Drafting Floor");
        go(evening, Act::Go(Place::Channel(channel.id.clone())));
        evening.tell(Tell::Channel {
            channel,
            follows: true,
            videos: invented::of_a_channel(),
        });
    }),
    ("followed", |evening| followed(evening, 24)),
    ("followed-find", |evening| {
        followed(evening, 24);
        evening.typed("th");
    }),
    ("followed-few", |evening| {
        followed(evening, 7);
        let gone = invented::followed(7).remove(2);
        go(evening, Act::Do(Deed::Unfollow(gone.channel.clone())));
        let mut left = invented::followed(7);
        left.remove(2);
        evening.tell(Tell::Followed(Ok(left)));
    }),
    ("followed-none", |evening| followed(evening, 0)),
    ("refused-list", |evening| refused(evening, 7)),
    ("refused-back", |evening| {
        refused(evening, 7);
        let mut things = invented::refused(7);
        let back: Refusal = things.remove(1).refusal;
        go(evening, Act::Do(Deed::TakeBack(back)));
        evening.tell(Tell::Refused {
            things: Ok(things),
            more: false,
        });
    }),
    ("refused-long", |evening| refused(evening, 16)),
    ("refused-none", |evening| refused(evening, 0)),
    ("library-damaged", |evening| {
        evening.tell(Tell::Library(Trouble::LibraryDamaged))
    }),
    ("new-large", |evening| {
        evening.large(1.5);
        new(evening, invented::new());
    }),
    ("history-large", |evening| {
        evening.large(1.5);
        go(evening, Act::Go(Place::History));
        evening.tell(Tell::History(invented::history()));
    }),
    ("search-large", |evening| {
        evening.large(1.5);
        found(evening);
    }),
    ("settings-large", |evening| {
        evening.large(1.5);
        go(evening, Act::Go(Place::Settings));
        evening.tell(Tell::Settings(invented::settings()));
    }),
    ("start-large", |evening| {
        evening.large(1.5);
        evening.tell(Tell::Today(Today::NothingToStartFrom));
    }),
    ("followed-large", |evening| {
        evening.large(1.5);
        followed(evening, 24);
    }),
    ("library-damaged-large", |evening| {
        evening.large(1.5);
        evening.tell(Tell::Library(Trouble::LibraryDamaged));
    }),
    ("settings-focus", |evening| {
        go(evening, Act::Go(Place::Settings));
        evening.tell(Tell::Settings(invented::settings()));
        // Three switches with two words each, then "Show" twice, then "Import".
        for _ in 0..9 {
            evening.hands.key(Key::Tab);
        }
    }),
    ("search-focus", |evening| {
        found(evening);
        // Play, the channel, "Follow".
        for _ in 0..3 {
            evening.hands.key(Key::Tab);
        }
    }),
    // Not in the gallery.
    ("start-focus", |evening| {
        evening.tell(Tell::Today(Today::NothingToStartFrom));
        evening.hands.key(Key::Tab);
    }),
    ("new-focus-tool", |evening| {
        new(evening, invented::new());
        // Play, the channel, "Following", "Put away", the way back, and the first tool.
        for _ in 0..6 {
            evening.hands.key(Key::Tab);
        }
    }),
    ("new-light", |evening| {
        new(evening, invented::new());
        evening.light(6);
    }),
    ("new-last", |evening| {
        new(evening, invented::new());
        evening.light(19);
    }),
    ("new-put-away", |evening| {
        new(evening, invented::new());
        evening.light(2);
        go(evening, Act::Do(Deed::PutAway(invented::video(2).id)));
        let Listing::Rows { mut rows, more } = invented::new() else {
            return;
        };
        rows.remove(2);
        evening.tell(Tell::New(Listing::Rows { rows, more }));
    }),
    ("new-one", |evening| {
        let rows = vec![invented::row(1, invented::ago(0, 1))];
        new(
            evening,
            Listing::Rows {
                rows,
                more: More::End,
            },
        );
    }),
    ("new-looking", |evening| new(evening, Listing::Looking)),
    ("new-offline", |evening| {
        new(evening, Listing::Trouble(Trouble::Offline))
    }),
    ("new-no-picture", |evening| {
        let mut row = invented::row(1, invented::ago(0, 1));
        row.picture = None;
        new(
            evening,
            Listing::Rows {
                rows: vec![row, invented::row(2, invented::ago(0, 2))],
                more: More::End,
            },
        );
    }),
    ("new-not-saved", |evening| {
        new(evening, invented::new());
        evening.tell(Tell::NotDone(Trouble::Disk {
            why: "no space".to_owned(),
        }));
    }),
    ("history-watched", |evening| {
        go(evening, Act::Go(Place::History));
        evening.tell(Tell::History(invented::history()));
        evening.light(4);
    }),
    ("search-begin", |evening| {
        go(evening, Act::Go(Place::Search));
    }),
    ("search-long-word", |evening| {
        found(evening);
        evening.light(13);
    }),
    ("import-reading", |evening| {
        go(evening, Act::Go(Place::Import));
        evening.tell(Tell::Import(Import::Reading));
    }),
    ("library-began-again", |evening| {
        evening.tell(Tell::BeganAgain {
            folder: Some(PathBuf::from(
                "/home/ada/.local/share/trochlea/damaged-2026-12-24",
            )),
        });
    }),
    ("library-in-use", |evening| {
        evening.tell(Tell::Library(Trouble::LibraryInUse))
    }),
    ("library-disk", |evening| {
        evening.tell(Tell::Library(Trouble::Disk {
            why: "no space".to_owned(),
        }));
    }),
    ("first-night-refused", |evening| {
        let until = common::now().timestamp() + SignedDuration::from_mins(15);
        evening.tell(Tell::Today(Today::Trouble(Trouble::Refused { until })));
    }),
];

#[test]
fn every_page_can_be_drawn_at_every_size() {
    let out = env::var_os("TROCHLEA_DRAWN").map(PathBuf::from);
    let only = env::var("TROCHLEA_ONLY").unwrap_or_default();
    let mut chosen: BTreeMap<&str, Map<String, Value>> = BTreeMap::new();
    let mut evening = Evening::new();
    let mut wrong: Vec<String> = Vec::new();
    for (name, scene) in SCENES.iter().filter(|(name, _)| name.contains(&only)) {
        for size in SIZES {
            evening.begin();
            evening.size(size);
            scene(&mut evening);
            let seen = evening.look();
            let hidden = evening.light_is_hidden().filter(|_| *name != "search-end");
            wrong.extend(hidden.map(|why| format!("{name} at {}: {why}", size.0)));
            wrong.extend(
                evening
                    .crowded()
                    .iter()
                    .map(|line| format!("{name} at {}: {line}", size.0)),
            );
            wrong.extend(
                evening
                    .misplaced()
                    .iter()
                    .map(|line| format!("{name} at {}: {line}", size.0)),
            );
            if let Some(out) = &out {
                fs::create_dir_all(out).unwrap();
                seen.save(out.join(format!("{name}-{}.png", size.0)))
                    .unwrap();
            }
        }
        if let Some((part, page)) = guide::page(&evening.pages.shown(&common::now())) {
            chosen
                .entry(part)
                .or_default()
                .insert((*name).to_owned(), page);
        }
    }
    if let Some(out) = &out {
        let sizes: Vec<_> = SIZES.iter().map(|size| size.0).collect();
        let file =
            json!({ "sizes": sizes, "lists": chosen.get("lists"), "words": chosen.get("words") });
        fs::write(
            out.join("chosen.json"),
            serde_json::to_vec_pretty(&file).unwrap(),
        )
        .unwrap();
        println!(
            "the prepared pictures are in {}",
            invented::prepared().display()
        );
    }
    assert!(
        wrong.is_empty(),
        "{} lines stand wrong:\n{}",
        wrong.len(),
        wrong.join("\n")
    );
}
