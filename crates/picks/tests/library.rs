//! Evenings with the real library, and the nights after them. No network.
#![allow(clippy::unwrap_used)]

mod common;

use std::{
    collections::BTreeSet,
    fs,
    path::Path,
    sync::{Arc, Mutex},
};

use common::{Goes, Invented, channel, morning, night, parts, special, video, youtube};
use jiff::{SignedDuration, Timestamp, ZonedDateTime};
use tempfile::TempDir;
use trochlea_core::{DailySet, Pick, Reason, Video, VideoId};
use trochlea_library::{Library, Setting};
use trochlea_picks::{Past, choose, forget};
use trochlea_youtube::{Answer, HandClock, Net, NetTrouble, Request, YouTube};

const LONG: u32 = 1000;

fn whole(id: &VideoId) -> Video {
    Video {
        id: id.clone(),
        title: title(id),
        channel: channel(parts(id.as_str()).0),
        seconds: Some(LONG),
        published: None,
        was_live: false,
    }
}

/// As the invented YouTube names it. The id is in it, so no other video has this title.
fn title(id: &VideoId) -> String {
    format!("How to repair {}", id.as_str())
}

/// The person of the other tests, as real deeds in a real file: eight channels, and twenty videos of nine channels.
fn person() -> (TempDir, Library) {
    let folder = tempfile::tempdir().unwrap();
    let start: Timestamp = "2026-12-20T19:00:00Z".parse().unwrap();
    let (library, trouble) = Library::open(folder.path(), start).unwrap();
    assert_eq!(trouble, None);
    for of in [12, 24, 37, 49, 61, 74, 86, 95] {
        library.follow(&channel(of), start).unwrap();
    }
    for n in (0..20).rev() {
        let of = [12, 24, 37, 110, 122, 133, 145, 157, 170][n % 9];
        let when = start + SignedDuration::from_hours(20 - i64::try_from(n).unwrap());
        library
            .played_to(&whole(&video(of, 20 + n)), 900, when)
            .unwrap();
    }
    (folder, library)
}

fn a_day(library: &Library, now: &ZonedDateTime) -> DailySet {
    let folder = tempfile::tempdir().unwrap();
    let (youtube, ..) = youtube(now, Goes::Well, folder.path());
    choose(&night(now.clone()), library, &youtube, folder.path()).unwrap()
}

fn all(set: &DailySet) -> BTreeSet<VideoId> {
    let picks = set.twelve.iter().chain(&set.more);
    picks.map(|pick| pick.video.id.clone()).collect()
}

fn watched_in(set: &DailySet) -> BTreeSet<VideoId> {
    let mut named = BTreeSet::new();
    for pick in set.twelve.iter().chain(&set.more) {
        if let Reason::BesideWatched { videos } = &pick.reason {
            named.extend(videos.iter().map(|video| video.id.clone()));
        }
    }
    named
}

#[test]
fn d16_d47_what_he_did_with_the_page_does_not_come_back() {
    let (_file, library) = person();
    let first = a_day(&library, &morning(23));
    let followed: BTreeSet<_> = library
        .followed()
        .unwrap()
        .into_iter()
        .map(|one| one.channel.id)
        .collect();
    // Those that his history leads to. What his channels lead to changes with every new video of theirs.
    let from_history = |pick: &&Pick| matches!(pick.reason, Reason::BesideWatched { .. });
    let unknown: Vec<_> = first
        .twelve
        .iter()
        .chain(&first.more)
        .filter(from_history)
        .collect();
    let new: Vec<_> = first
        .twelve
        .iter()
        .filter(|pick| followed.contains(&pick.video.channel.id))
        .collect();
    assert!(unknown.len() >= 5 && !new.is_empty());

    // An evening: one watched, one swiped away, two refused, one half-watched, and a new video watched.
    let evening = morning(23).timestamp() + SignedDuration::from_hours(15);
    let play = |id: &VideoId, seconds| library.played_to(&whole(id), seconds, evening).unwrap();
    play(&unknown[0].video.id, 900);
    library.swipe_away(&unknown[1].video.id).unwrap();
    library.refuse_video(&unknown[2].video, evening).unwrap();
    library
        .refuse_channel(&unknown[3].video.channel, evening)
        .unwrap();
    play(&unknown[4].video.id, 300);
    play(&new[0].video.id, 900);

    // The next night, and the same day of the next week, when each of them would have its turn again (D30).
    let (tomorrow, next_week) = (a_day(&library, &morning(24)), a_day(&library, &morning(30)));
    let (_other_file, idle) = person();
    let without_the_evening = all(&a_day(&idle, &morning(30)));
    for (n, done) in [
        (0, unknown[0]),
        (1, unknown[1]),
        (2, unknown[2]),
        (3, unknown[3]),
    ] {
        let id = &done.video.id;
        assert!(
            without_the_evening.contains(id),
            "number {n} would be there again"
        );
        assert!(
            !all(&tomorrow).contains(id) && !all(&next_week).contains(id),
            "number {n} came back"
        );
    }
    for set in [&tomorrow, &next_week] {
        assert!(!all(set).contains(&new[0].video.id));
        let picks = || set.twelve.iter().chain(&set.more);
        assert!(
            picks().all(|pick| pick.video.channel.id != unknown[3].video.channel.id),
            "nothing of a refused channel"
        );
        assert_eq!(set.twelve.len(), 12);
    }
    assert!(
        all(&next_week).contains(&unknown[4].video.id),
        "half-watched is not watched"
    );
    // What he watched leads to others from now on, and what he refused does not.
    let named: BTreeSet<_> = watched_in(&tomorrow)
        .union(&watched_in(&next_week))
        .cloned()
        .collect();
    assert!(named.contains(&unknown[0].video.id) && !named.contains(&unknown[2].video.id));
}

#[test]
fn d13_the_setting_decides_whether_the_page_goes_on() {
    let (_file, library) = person();
    assert!(
        !a_day(&library, &morning(24)).more.is_empty(),
        "the default"
    );
    library.change(Setting::Endless(false)).unwrap();
    assert!(a_day(&library, &morning(24)).more.is_empty());
}

#[test]
fn d53_an_export_counts_as_watched_and_not_as_watched_here() {
    let (_file, library) = person();
    let export = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/material/export/Takeout");
    let imported = library.import(&export, morning(23).timestamp()).unwrap();
    assert!(imported.watched > 0);
    let watched = Past::watched(&library, 4000).unwrap();
    let (here, there): (Vec<_>, Vec<_>) = watched.iter().partition(|watched| watched.here);
    assert_eq!(here.len(), 20);
    assert!(!there.is_empty());
    assert!(
        watched
            .iter()
            .all(|watched| library.is_done_with(&watched.id).unwrap())
    );
}

/// Everything that a night wrote into its folder.
fn written(folder: &Path) -> String {
    let files = fs::read_dir(folder)
        .unwrap()
        .map(|file| file.unwrap().path());
    files
        .map(|file| String::from_utf8(fs::read(file).unwrap()).unwrap())
        .collect()
}

#[test]
fn d31_a_deleted_video_leaves_no_trace_in_the_night_or_in_the_set() {
    let (_file, library) = person();
    let folder = tempfile::tempdir().unwrap();
    let now = morning(24);
    let (youtube, asked, _) = youtube(&now, Goes::Well, folder.path());
    let mut set = choose(&night(now.clone()), &library, &youtube, folder.path()).unwrap();
    let before = set.clone();
    let named = watched_in(&set);
    assert!(named.len() > 5);
    let traces = |set: &DailySet, id: &VideoId| {
        let all = written(folder.path()) + &serde_json::to_string(set).unwrap();
        all.contains(id.as_str()) || all.contains(&title(id))
    };
    for id in &named {
        assert!(traces(&set, id), "the search finds nothing at all");
        library.forget(id).unwrap();
        forget(id, folder.path(), Some(&mut set)).unwrap();
        assert!(!traces(&set, id), "{id:?}");
        forget(id, folder.path(), Some(&mut set)).unwrap();
    }
    // Only the reasons lost something. The page is the same (D11), and those that nothing explains still say what they are.
    assert_eq!(all(&set), all(&before));
    assert!(watched_in(&set).is_empty());
    let kind = |set: &DailySet| -> Vec<_> {
        set.twelve
            .iter()
            .map(|pick| std::mem::discriminant(&pick.reason))
            .collect()
    };
    assert_eq!(kind(&set), kind(&before));

    // A night that goes on from this folder asks only for what the shorter history leads to now.
    let sent = asked.all();
    let again = choose(&night(now), &library, &youtube, folder.path()).unwrap();
    assert!(watched_in(&again).is_disjoint(&named) && again.twelve.len() == 12);
    assert!(asked.all() - sent < 40, "{}", asked.all() - sent);
}

#[test]
fn d11_a_pick_that_he_watched_and_deleted_stays_on_the_page() {
    let (_file, library) = person();
    let folder = tempfile::tempdir().unwrap();
    let mut set = a_day(&library, &morning(24));
    let before = set.clone();
    let id = set.twelve[3].video.id.clone();
    library
        .played_to(&whole(&id), 900, morning(24).timestamp())
        .unwrap();
    library.forget(&id).unwrap();
    forget(&id, folder.path(), Some(&mut set)).unwrap();
    assert_eq!(set, before, "it is an offer, and says nothing about him");
}

/// The invented YouTube, and something that happens while it answers.
struct Meanwhile {
    net: Invented,
    at: u32,
    happens: Mutex<Option<Box<dyn FnOnce() + Send>>>,
}

impl Net for Meanwhile {
    fn send(&self, request: Request) -> Result<Answer, NetTrouble> {
        if self.net.asked.all() == self.at {
            self.happens.lock().unwrap().take().unwrap()();
        }
        self.net.send(request)
    }
}

#[test]
fn d31_a_video_that_he_deletes_while_the_night_runs_is_named_nowhere() {
    let now = morning(24);
    let quiet = tempfile::tempdir().unwrap();
    let (undisturbed, asked, _) = youtube(&now, Goes::Well, quiet.path());
    choose(&night(now.clone()), &person().1, &undisturbed, quiet.path()).unwrap();
    // The first requests are feeds, the last ones the pages of the picks.
    for at in (1..asked.all()).step_by(7) {
        let (_file, library) = person();
        let library = Arc::new(library);
        let folder = tempfile::tempdir().unwrap();
        // The third latest: it is one of the first that the night asks about.
        let id = Past::watched(&*library, 3).unwrap().remove(2).id;
        let happens = {
            let (library, folder, id) = (library.clone(), folder.path().to_owned(), id.clone());
            move || {
                library.forget(&id).unwrap();
                forget(&id, &folder, None).unwrap();
            }
        };
        let clock = Arc::new(HandClock::at(now.timestamp()));
        let net = Meanwhile {
            net: Invented {
                clock: clock.clone(),
                goes: Goes::Well,
                asked: Arc::default(),
            },
            at,
            happens: Mutex::new(Some(Box::new(happens))),
        };
        let youtube = YouTube::new(net, clock, &folder.path().join("visitor.json"));
        let set = choose(&night(now.clone()), &*library, &youtube, folder.path()).unwrap();
        assert!(
            !library.is_watched(&id).unwrap(),
            "it happened at request {at}"
        );
        assert!(!watched_in(&set).contains(&id), "request {at}");
        // YouTube may place it beside others, as it does with every video. Nobody asked about it, that is what counts.
        assert!(
            !written(folder.path()).contains(&format!("beside {}", id.as_str())),
            "request {at}"
        );
    }
}

#[test]
fn the_invented_titles_are_what_these_tests_say() {
    let id = video(12, 20);
    assert_ne!(special(id.as_str()), common::Special::Foreign);
    assert!(common::published(12, 20) > "2026-10-01T00:00:00Z".parse().unwrap());
}
