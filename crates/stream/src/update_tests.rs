//! Updates, lookups and refusals with real programs: Python, a small program in place of yt-dlp, and a stream server
//! on this computer. `tests/make-releases` made the releases.
#![allow(clippy::unwrap_used, clippy::expect_used)]

#[path = "../tests/common/server.rs"]
mod server;

use std::{
    fs,
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicI64, AtomicU32, Ordering::SeqCst},
    },
    time::{Duration, Instant},
};

use jiff::Timestamp;
use serde_json::{Value, json};
use server::Server;

use super::*;
use crate::{Folder, Outside, Shipped, Tools, ask::Program, errors::Fault};

const START: i64 = 1_798_000_000;

fn from_nix(name: &str) -> PathBuf {
    std::env::var_os(name)
        .unwrap_or_else(|| {
            panic!("{name} is not set: run the tests with `nix develop` or `nix build`")
        })
        .into()
}

fn releases(case: &str) -> Folder {
    Folder(from_nix("TROCHLEA_RELEASES").join(case))
}

fn tools() -> Tools {
    Tools {
        python: from_nix("TROCHLEA_PYTHON"),
        quickjs: from_nix("TROCHLEA_QUICKJS"),
        certificates: None,
    }
}

fn shipped(case: &str, version: &str) -> Shipped {
    let folder = releases(case).0.join(version);
    let list = fs::read_to_string(folder.join("SHA2-256SUMS")).unwrap();
    Shipped {
        file: folder.join("yt-dlp"),
        version: Version::read(version).unwrap(),
        sha256: list.split(' ').next().unwrap().to_owned(),
    }
}

fn video() -> VideoId {
    VideoId::new("inv0001cloc").unwrap()
}

/// One installation, with a clock that stands still until a test moves it.
struct Home {
    folder: tempfile::TempDir,
    server: Server,
    now: Arc<AtomicI64>,
    turns: Arc<AtomicU32>,
}

impl Home {
    fn new() -> Self {
        let long = vec![7; 4 << 20];
        let home = Self {
            folder: tempfile::tempdir().unwrap(),
            server: Server::new([("whole", long.clone()), ("short", long)]),
            now: Arc::new(AtomicI64::new(START)),
            turns: Arc::default(),
        };
        home.server
            .change(|rules| rules.ends_after = Some(("short", 1 << 20)));
        home.say(&json!({}));
        home
    }

    /// Tells the small program what to do.
    fn say(&self, what: &Value) {
        let mut all = json!({"server": self.server.address(""), "expires": START + 6 * 3600});
        for (name, value) in what.as_object().unwrap() {
            all[name] = value.clone();
        }
        fs::create_dir_all(self.folder.path().join("cache")).unwrap();
        fs::write(self.folder.path().join("cache/say.json"), all.to_string()).unwrap();
    }

    fn open(&self) -> Streams {
        self.open_with(shipped("start", "2026.1.1")).unwrap()
    }

    fn open_with(&self, shipped: Shipped) -> Result<Streams, Trouble> {
        let (now, turns) = (self.now.clone(), self.turns.clone());
        let outside = Outside {
            now: Arc::new(move || Timestamp::from_second(now.load(SeqCst)).unwrap()),
            turn: Arc::new(move |ask| {
                turns.fetch_add(1, SeqCst);
                ask();
                Ok(())
            }),
            visitor: Arc::new(|| Some("invented-visitor".to_owned())),
        };
        Streams::open(self.folder.path(), tools(), shipped, outside)
    }

    fn minutes_pass(&self, minutes: i64) {
        self.now.fetch_add(minutes * 60, SeqCst);
    }

    fn notes(&self, name: &str) -> Vec<Value> {
        fs::read_to_string(self.folder.path().join("cache").join(name))
            .unwrap_or_default()
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect()
    }

    fn on_disk(&self) -> Vec<String> {
        let mut names: Vec<_> = fs::read_dir(self.folder.path().join("versions"))
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    }
}

fn update(streams: &Streams, case: &str, occasion: Occasion) -> Result<Updated, Trouble> {
    let key = fs::read_to_string(from_nix("TROCHLEA_RELEASES").join("key.asc")).unwrap();
    let key = Key::read(&key).unwrap();
    streams.update_signed_by(&key, &releases(case), occasion, &video())
}

fn version(name: &str) -> Version {
    Version::read(name).unwrap()
}

#[test]
fn a_lookup_gives_every_picture_and_is_not_repeated() {
    let home = Home::new();
    let streams = home.open();
    let stream = streams.find(&video()).unwrap();
    let lines: Vec<_> = stream.pictures.iter().map(crate::Picture::lines).collect();
    assert_eq!(lines, [360, 1080]);
    assert_eq!(
        stream.sound.as_ref().unwrap().language.as_deref(),
        Some("en")
    );
    assert_eq!(streams.find(&video()).unwrap(), stream);
    assert_eq!((home.notes("asked").len(), home.turns.load(SeqCst)), (1, 1));
    // The switches of `start.py` worked, and the kept visitor id went along.
    let asked = &home.notes("asked")[0];
    assert_eq!(
        (&asked["prepared"], &asked["captions"]),
        (&json!(true), &json!(["json3"]))
    );
    let arguments = asked["arguments"].to_string();
    assert!(
        arguments.contains("visitor_data=invented-visitor"),
        "{arguments}"
    );
    assert!(
        arguments.contains("player_client=tv_samsung"),
        "{arguments}"
    );
    // The addresses end six hours later. Before that a new lookup is due.
    home.minutes_pass(5 * 60 + 31);
    streams.find(&video()).unwrap();
    assert_eq!(home.notes("asked").len(), 2);
}

#[test]
fn a_refused_address_costs_one_lookup_for_picture_and_sound_together() {
    let home = Home::new();
    let streams = home.open();
    let old = streams.find(&video()).unwrap();
    home.minutes_pass(10);
    home.say(&json!({"sleeps": 0.3}));
    let found = std::thread::scope(|scope| {
        let ask = || streams.find_again(&video(), &old).unwrap();
        let both = [scope.spawn(ask), scope.spawn(ask)];
        both.map(|asking| asking.join().unwrap())
    });
    assert_eq!(found[0], found[1]);
    assert!(found[0].found > old.found);
    assert_eq!(home.notes("asked").len(), 2);
}

#[test]
fn a_refusal_ends_every_lookup_and_survives_a_new_start() {
    let home = Home::new();
    home.say(&json!({"reason": "Sign in to confirm you\u{2019}re not a bot"}));
    let streams = home.open();
    let until = Timestamp::from_second(START + 15 * 60).unwrap();
    let refused = Err(Trouble::Refused { until });
    assert_eq!(streams.find(&video()), refused);
    assert_eq!(
        home.notes("clients"),
        [json!("first")],
        "nobody asks under another name"
    );
    assert_eq!(home.notes("asked").len(), 1, "nor in the usual way");
    home.minutes_pass(1);
    assert_eq!(streams.find(&video()), refused);
    drop(streams);
    let streams = home.open();
    assert_eq!(
        streams.find(&video()),
        refused,
        "after a new start of the app"
    );
    assert_eq!(home.notes("asked").len(), 1);

    // He tries once more by hand. YouTube still refuses, and the pause gets longer.
    let longer = Timestamp::from_second(START + 60 + 30 * 60).unwrap();
    let refused = Err(Trouble::Refused { until: longer });
    assert_eq!(streams.find_by_hand(&video()), refused);
    assert_eq!(streams.find_by_hand(&video()), refused);
    assert_eq!(home.notes("asked").len(), 2);

    // After the pause it works again, and the next refusal begins with a short pause.
    home.say(&json!({}));
    home.minutes_pass(31);
    assert!(streams.find(&video()).is_ok());
}

#[test]
fn an_unclear_answer_is_asked_for_once_more_in_the_usual_way() {
    let home = Home::new();
    let streams = home.open();
    home.say(
        &json!({"error": "ERROR: [youtube] inv0001cloc: Failed to extract", "only_short": true}),
    );
    assert!(streams.find(&video()).is_ok());
    let asked = home.notes("asked");
    let ways: Vec<_> = asked
        .iter()
        .map(|asked| {
            asked["arguments"]
                .to_string()
                .contains("player_client=default")
        })
        .collect();
    assert_eq!(ways, [false, true]);
}

#[test]
fn d49_an_age_restricted_video_is_asked_for_once() {
    let home = Home::new();
    let streams = home.open();
    home.say(&json!({"error": "ERROR: [youtube] inv0001cloc: Sign in to confirm your age."}));
    assert_eq!(streams.find(&video()), Err(Trouble::OnlyInBrowser));
    assert_eq!(home.notes("asked").len(), 1);
}

#[test]
fn a_program_that_hangs_is_ended_with_all_that_it_started() {
    let home = Home::new();
    let streams = home.open();
    home.say(&json!({"sleeps": 600}));
    let part = &streams.part;
    let started = Instant::now();
    let answer = part.with(&version("2026.1.1"), |program: Program<'_>| {
        program.run_for_a_test(Duration::from_secs(2))
    });
    assert_eq!(answer, Err(Fault::Clear(Trouble::NotAnswering)));
    assert!(started.elapsed() < Duration::from_secs(60));
}

#[test]
fn a_new_version_that_plays_is_used_and_the_old_one_stays_for_going_back() {
    let home = Home::new();
    let streams = home.open();
    assert_eq!(
        update(&streams, "works", Occasion::Daily).unwrap(),
        Updated::Newer(version("2026.2.1"))
    );
    assert_eq!(home.on_disk(), ["2026.1.1", "2026.2.1"]);
    let late = home
        .server
        .asked()
        .iter()
        .filter(|asked| asked.from == 3 << 20)
        .count();
    assert_eq!(late, 2, "a late piece of the picture and one of the sound");
    assert_eq!(
        update(&streams, "works", Occasion::Daily).unwrap(),
        Updated::UpToDate(version("2026.2.1"))
    );
    assert_eq!(
        home.notes("asked").len(),
        1,
        "nothing newer costs no lookup"
    );
    drop(streams);
    let streams = home.open();
    assert_eq!(
        streams.version(),
        Some(version("2026.2.1")),
        "after a new start"
    );
    assert_eq!(streams.go_back().unwrap(), version("2026.1.1"));
    assert_eq!(home.on_disk(), ["2026.1.1"]);
    assert_eq!(
        update(&streams, "works", Occasion::Daily).unwrap(),
        Updated::UpToDate(version("2026.1.1")),
        "the one that was sent back stays away"
    );
    assert!(matches!(
        update(&streams, "later", Occasion::Daily).unwrap(),
        Updated::Newer(_)
    ));
}

#[test]
fn what_yt_dlp_did_not_sign_is_never_unpacked() {
    let home = Home::new();
    let streams = home.open();
    for case in [
        "changed-file",
        "changed-list",
        "other-key",
        "no-signature",
        "half-a-file",
        "not-in-list",
        "odd-name",
    ] {
        let refused = update(&streams, case, Occasion::Daily);
        assert!(
            matches!(refused, Err(Trouble::Changed { .. })),
            "{case}: {refused:?}"
        );
        assert_eq!(home.on_disk(), ["2026.1.1"], "{case}");
    }
    assert!(streams.find(&video()).is_ok(), "the old one still works");
}

#[test]
fn a_version_that_fails_here_is_not_tried_again() {
    for (case, new) in [
        ("does-not-start", "2026.2.1"),
        ("finds-nothing", "2026.2.1"),
        ("breaks-off", "2026.2.1"),
        ("old-as-new", "2026.9.9"),
    ] {
        let home = Home::new();
        let streams = home.open();
        let stays = update(&streams, case, Occasion::Daily).unwrap();
        assert!(
            matches!(&stays, Updated::Stays { at, refused, .. } if *at == version("2026.1.1") && *refused == version(new)),
            "{case}: {stays:?}"
        );
        assert_eq!(home.on_disk(), ["2026.1.1"], "{case}");
        let lookups = home.notes("asked").len();
        assert_eq!(
            update(&streams, case, Occasion::Daily).unwrap(),
            Updated::UpToDate(version("2026.1.1")),
            "{case}"
        );
        assert_eq!(home.notes("asked").len(), lookups, "{case}");
    }
}

#[test]
fn when_no_version_finds_a_stream_the_new_one_is_used() {
    let home = Home::new();
    let streams = home.open();
    home.say(&json!({"error": "ERROR: [youtube] inv0001cloc: Failed to extract"}));
    assert_eq!(
        update(&streams, "works", Occasion::LookupsFail).unwrap(),
        Updated::Newer(version("2026.2.1"))
    );
}

#[test]
fn a_refusal_says_nothing_about_a_version() {
    let home = Home::new();
    let streams = home.open();
    home.say(&json!({"reason": "Sign in to confirm you\u{2019}re not a bot"}));
    let refused = update(&streams, "works", Occasion::LookupsFail);
    assert!(
        matches!(refused, Err(Trouble::Refused { .. })),
        "{refused:?}"
    );
    assert_eq!(streams.version(), Some(version("2026.1.1")));
    let again = update(&streams, "works", Occasion::LookupsFail);
    assert!(matches!(again, Err(Trouble::Refused { .. })), "{again:?}");
    assert_eq!(
        home.notes("asked").len(),
        1,
        "a pause holds for updates too"
    );
    home.minutes_pass(16);
    home.say(&json!({}));
    assert_eq!(
        update(&streams, "works", Occasion::Daily).unwrap(),
        Updated::Newer(version("2026.2.1")),
        "it is no bad version"
    );
}

#[test]
fn when_lookups_fail_and_nothing_is_newer_the_version_before_may_help() {
    let home = Home::new();
    let streams = home.open();
    // The new version was good when it came. Then YouTube changed something, and only the old one still works.
    home.say(&json!({"error": "ERROR: [youtube] inv0001cloc: Failed to extract"}));
    update(&streams, "finds-nothing", Occasion::Daily).unwrap();
    assert_eq!(streams.version(), Some(version("2026.2.1")));
    home.say(&json!({}));
    assert_eq!(
        update(&streams, "finds-nothing", Occasion::LookupsFail).unwrap(),
        Updated::WentBack(version("2026.1.1"))
    );
    assert!(streams.find(&video()).is_ok());
}

#[test]
fn a_damaged_version_is_put_in_place_again() {
    let home = Home::new();
    let streams = home.open();
    let start = home
        .folder
        .path()
        .join("versions/2026.1.1/yt_dlp/__init__.py");
    fs::write(&start, "this is no Python").unwrap();
    assert!(streams.find(&video()).is_ok());
    // A whole folder that is gone is noticed at the next start.
    drop(streams);
    fs::remove_dir_all(home.folder.path().join("versions")).unwrap();
    assert!(home.open().find(&video()).is_ok());
}

#[test]
fn the_shipped_version_must_be_whole_and_replaces_only_an_older_one() {
    let home = Home::new();
    let wrong = Shipped {
        sha256: "00".to_owned(),
        ..shipped("start", "2026.1.1")
    };
    assert!(matches!(
        home.open_with(wrong),
        Err(Trouble::Changed { .. })
    ));
    drop(home.open());
    let streams = home.open_with(shipped("later", "2026.3.1")).unwrap();
    assert_eq!(
        streams.version(),
        Some(version("2026.3.1")),
        "a new app brings a newer one"
    );
    drop(streams);
    let streams = home.open();
    assert_eq!(
        streams.version(),
        Some(version("2026.3.1")),
        "an old one is not put back"
    );
}

#[test]
fn without_quickjs_nothing_begins() {
    let home = Home::new();
    let tools = Tools {
        quickjs: "/nowhere/qjs".into(),
        ..tools()
    };
    let outside = home.open().outside.clone();
    let opened = Streams::open(
        home.folder.path(),
        tools,
        shipped("start", "2026.1.1"),
        outside,
    );
    assert!(matches!(opened, Err(Trouble::Disk { .. })));
}

#[test]
fn old_players_do_not_pile_up() {
    let home = Home::new();
    let streams = home.open();
    let folder: &Path = &home.folder.path().join("cache/challenge-solver");
    fs::create_dir_all(folder).unwrap();
    for name in [
        "player,1.json",
        "player,2.json",
        "player,3.json",
        "lib.json",
    ] {
        fs::write(folder.join(name), "{}").unwrap();
        std::thread::sleep(Duration::from_millis(20));
    }
    streams.find(&video()).unwrap();
    let mut left: Vec<_> = fs::read_dir(folder)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    left.sort();
    assert_eq!(left, ["lib.json", "player,2.json", "player,3.json"]);
}
