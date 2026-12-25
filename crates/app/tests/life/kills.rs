//! The app is killed at random moments of its days. What it said was saved is there afterwards, and it always opens.
//!
//! `TROCHLEA_KILLS=200` kills it as often as you like. Without it, a few times.

use std::{
    collections::BTreeSet,
    env,
    io::{BufRead, BufReader, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};

use crate::common::{Phone, Since, a_minute, export, invented::channel};
use jiff::{SignedDuration, Timestamp};
use trochlea_core::{DailySet, Trouble, Video, VideoId};
use trochlea_library::{How, Library, Refusal as Refused};
use trochlea_screens::messages::{Ask, Deed, Import, Refusal, Tell, Today};

const PHONE: &str = "TROCHLEA_TEST_PHONE";
const ROUND: &str = "TROCHLEA_TEST_ROUND";
const KILLS: &str = "TROCHLEA_KILLS";
/// Each round begins an hour after the one before it, so a night has a day of rounds to get done.
const BETWEEN: i64 = 1;

/// Numbers that look like chance and are the same in every run.
fn dice(round: usize) -> u64 {
    // Numbers by Steele, Lea and Flood: "splitmix64".
    let mut mixed = (round as u64 + 1).wrapping_mul(0x9e37_79b9_7f4a_7c15);
    mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    mixed ^ (mixed >> 31)
}

fn moment(round: usize) -> Timestamp {
    let first: Timestamp = "2026-12-05T12:00:00Z".parse().unwrap();
    first + SignedDuration::from_hours(BETWEEN * i64::try_from(round).unwrap())
}

/// Says that something is saved. The test reads it, and a killed program said it before.
fn say(what: &str) {
    println!("SAVED {what}");
    std::io::stdout().flush().unwrap();
}

/// Not a test. The one below starts it and kills it.
#[test]
#[ignore = "started by the other test"]
fn a_life() {
    let folder = PathBuf::from(env::var_os(PHONE).unwrap());
    let round: usize = env::var(ROUND).unwrap().parse().unwrap();
    let phone = Phone::found(&folder, moment(round));
    *phone.outside.pictures.lock().unwrap() = true;
    let window = phone.open();
    let first = window.wait("a first word", Since(0), |tell| match tell {
        Tell::Today(today) => Some(today.clone()),
        _ => None,
    });
    say("opened");
    if matches!(first, Today::NothingToStartFrom) {
        *phone.around.file.lock().unwrap() = Some(export(&phone));
        window.ask("the import", Ask::ChooseExport, |tell| {
            matches!(tell, Tell::Import(Import::Done { .. })).then_some(())
        });
        say("import");
    }
    // Deeds go on while the night works beside them.
    let mut n = 0;
    loop {
        n += 1;
        let number = 2000 + round * 100 + n;
        let one = channel(number);
        window.ask("a follow", Ask::Do(Deed::Follow(one.clone())), |tell| {
            matches!(tell, Tell::Follows(id, true) if *id == one.id).then_some(())
        });
        say(&format!("follow {number}"));
        let refused = channel(number + 50_000);
        let deed = Deed::Refuse(Refusal::Channel(refused.clone()));
        window.ask("a refusal", Ask::Do(deed), |tell| {
            matches!(tell, Tell::Follows(id, false) if *id == refused.id).then_some(())
        });
        say(&format!("refuse {}", number + 50_000));
        if n % 2 == 0 {
            // One that no other round knows.
            let film = crate::common::invented::video(100 + round, 20_000 + n);
            let film = a_minute(&Video {
                id: film.clone(),
                title: crate::common::title(&film),
                channel: channel(100 + round),
                seconds: None,
                published: None,
                was_live: false,
            });
            window.watch_to(&film, 50_000);
            say(&format!("watch {}", film.id.as_str()));
            if n % 4 == 0 {
                window.app.ask(Ask::Forget(film.id.clone()));
                window.settled();
                say(&format!("forget {}", film.id.as_str()));
            }
        }
        // The unfollowed ones keep the nights small: their feeds do not exist.
        window.ask(
            "an unfollow",
            Ask::Do(Deed::Unfollow(one.clone())),
            |tell| matches!(tell, Tell::Follows(id, false) if *id == one.id).then_some(()),
        );
        say(&format!("unfollow {number}"));
        let page = window.last(|tell| match tell {
            Tell::Today(Today::Page { day, .. }) => Some(day.date()),
            _ => None,
        });
        if let Some(day) = page {
            say(&format!("page {day}"));
        }
        window.app.ask(Ask::ShowToday);
    }
}

/// What must be there, by what the app said.
#[derive(Default)]
struct Saved {
    lives: u32,
    is_imported: bool,
    follows: BTreeSet<usize>,
    refused: BTreeSet<usize>,
    watched: BTreeSet<String>,
    forgotten: BTreeSet<String>,
    page: Option<String>,
    /// What he did last. The deed after it may have ended it already, and the app was killed before it said so.
    last_follow: Option<usize>,
    last_watched: String,
}

impl Saved {
    fn hear(&mut self, line: &str) {
        let Some((_, what)) = line.split_once("SAVED ") else {
            return;
        };
        let (what, which) = what.split_once(' ').unwrap_or((what, ""));
        let number = || which.parse().unwrap();
        match what {
            "opened" => self.lives += 1,
            "import" => self.is_imported = true,
            "follow" => {
                self.follows.insert(number());
                self.last_follow = Some(number());
            }
            "unfollow" => drop(self.follows.remove(&number())),
            "refuse" => drop(self.refused.insert(number())),
            "watch" => {
                self.watched.insert(which.to_owned());
                which.clone_into(&mut self.last_watched);
            }
            "forget" => {
                self.watched.remove(which);
                self.forgotten.insert(which.to_owned());
            }
            "page" => self.page = Some(which.to_owned()),
            other => panic!("{other}"),
        }
    }

    /// Looks at the files that the killed app left. A deed that it had begun and not confirmed may be there or not.
    fn is_there(&mut self, folder: &Path, round: usize) {
        self.is_all_there(folder, round);
        // What had begun and was not confirmed is certain now, one way or the other.
        let folders = trochlea_app::Folders::under(folder);
        let (library, _) = Library::open(&folders.data, moment(round)).unwrap();
        let followed = library.followed().unwrap();
        self.follows.retain(|number| {
            let id = channel(*number).id;
            followed.iter().any(|one| one.channel.id == id)
        });
        self.watched.retain(|id| {
            library
                .seen(&VideoId::new(&**id).unwrap())
                .unwrap()
                .is_some()
        });
    }

    fn is_all_there(&self, folder: &Path, round: usize) {
        let folders = trochlea_app::Folders::under(folder);
        let (library, trouble) = Library::open(&folders.data, moment(round))
            .unwrap_or_else(|why| panic!("round {round}: {why}"));
        assert_eq!(trouble, None::<Trouble>, "round {round}");
        let followed = library.followed().unwrap();
        let is_followed = |number: usize| {
            let id = channel(number).id;
            followed.iter().any(|one| one.channel.id == id)
        };
        for number in &self.follows {
            let there = is_followed(*number) || self.last_follow == Some(*number);
            assert!(there, "round {round}: follow {number}");
        }
        if self.is_imported {
            assert!(is_followed(12), "round {round}: the import");
        }
        let mut refused = BTreeSet::new();
        for page in 0.. {
            let page = library.refused(page).unwrap();
            refused.extend(page.items.into_iter().map(|one| match one.refusal {
                Refused::Channel(channel) => channel.id.as_str().to_owned(),
                Refused::Video { id, .. } => id.as_str().to_owned(),
            }));
            if !page.more {
                break;
            }
        }
        for number in &self.refused {
            assert!(
                refused.contains(channel(*number).id.as_str()),
                "round {round}: refuse {number}"
            );
        }
        let how = |id: &str| {
            let seen = library.seen(&VideoId::new(id).unwrap()).unwrap();
            seen.map(|seen| seen.how)
        };
        for id in &self.watched {
            let there = how(id) == Some(How::Watched) || *id == self.last_watched;
            assert!(there, "round {round}: watch {id}");
        }
        for id in &self.forgotten {
            assert_eq!(how(id), None, "round {round}: forget {id}");
        }
        if let Some(day) = &self.page {
            let set = std::fs::read(folder.join("state/today.json")).unwrap();
            let set: DailySet = serde_json::from_slice(&set).unwrap();
            assert!(
                set.day.date().to_string() >= *day,
                "round {round}: the page of {day}"
            );
            assert!(!set.twelve.is_empty());
        }
    }
}

fn live(folder: &Path, round: usize, saved: &mut Saved, time: Duration) -> bool {
    let mut life = Command::new(env::current_exe().unwrap());
    life.args(["--exact", "kills::a_life", "--ignored", "--nocapture"]);
    life.env(PHONE, folder).env(ROUND, round.to_string());
    let mut life = life
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let (tell, heard) = mpsc::channel();
    let out = life.stdout.take().unwrap();
    let reads = thread::spawn(move || {
        for line in BufReader::new(out).lines().map_while(Result::ok) {
            let _ = tell.send(line);
        }
    });
    // Every third one is killed while it opens. The others live a little, and the time counts from their first page.
    let mut lines: Vec<String> = Vec::new();
    let began = Instant::now();
    while !round.is_multiple_of(3) && !lines.iter().any(|line| line.contains("SAVED opened")) {
        assert!(
            began.elapsed() < Duration::from_secs(120),
            "round {round}: it does not open"
        );
        lines.extend(heard.recv_timeout(Duration::from_millis(50)));
    }
    thread::sleep(time);
    let still_there = life.try_wait().unwrap().is_none();
    life.kill().unwrap();
    life.wait().unwrap();
    reads.join().unwrap();
    lines.extend(heard.try_iter());
    lines.iter().for_each(|line| saved.hear(line));
    still_there
}

#[test]
fn killed_at_random_moments_nothing_saved_is_lost_and_it_always_opens() {
    let kills: usize = env::var(KILLS).map_or(8, |kills| kills.parse().unwrap());
    let folder = tempfile::tempdir().unwrap();
    let mut saved = Saved::default();
    for round in 0..kills {
        let time = Duration::from_millis(dice(round) % 6000);
        assert!(
            live(folder.path(), round, &mut saved, time),
            "round {round}: it ended by itself"
        );
        saved.is_there(folder.path(), round);
    }
    // It opened every time when it had the time for it, and it still works.
    let before = saved.lives;
    assert!(live(
        folder.path(),
        kills,
        &mut saved,
        Duration::from_secs(20)
    ));
    assert_eq!(saved.lives, before + 1);
    saved.is_there(folder.path(), kills);
    println!(
        "{kills} kills, {before} starts got to the first page, {} deeds confirmed, the page of {:?}",
        saved.refused.len() + saved.watched.len() + saved.forgotten.len() + saved.follows.len(),
        saved.page
    );
}

/// Not a test. It makes a finished day in the folder `TROCHLEA_TEST_PHONE`, as if the last night was the real one, to
/// measure how long the app needs from its start to the first page.
#[test]
#[ignore = "started by hand"]
fn makes_a_finished_day() {
    let folder = PathBuf::from(env::var_os(PHONE).unwrap());
    let phone = Phone::found(&folder, Timestamp::now());
    *phone.outside.pictures.lock().unwrap() = true;
    let window = phone.with_a_first_day();
    phone.close(window);
    println!("{} files", crate::common::files(&folder).len());
}
