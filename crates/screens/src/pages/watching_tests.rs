#![allow(clippy::unwrap_used)]

use super::*;
use jiff::{civil, tz};
use trochlea_core::{Channel, ChannelId, VideoId};

fn at(seconds: i64) -> Timestamp {
    now().timestamp() + SignedDuration::from_secs(seconds)
}

fn now() -> ZonedDateTime {
    civil::date(2026, 12, 24)
        .at(19, 10, 0, 0)
        .to_zoned_datetime(tz::TimeZone::fixed(tz::offset(-7)))
        .unwrap()
}

fn video() -> Video {
    Video {
        id: VideoId::new("invented-01").unwrap(),
        title: "How to Draw a Mountain You've Never Seen".to_owned(),
        channel: Channel {
            id: ChannelId::new("UCabcdefghijklmnopqrstuv").unwrap(),
            name: "The Drafting Floor".to_owned(),
        },
        seconds: Some(1865),
        published: None,
        was_live: false,
    }
}

fn plays() -> Watching {
    let mut watching = Watching::open(video(), None, 1);
    watching.told(
        Playback::Opened {
            length_ms: 1_865_000,
            lines: vec![1080, 720, 360],
            now: Some(1080),
        },
        at(0),
    );
    watching.told(Playback::Playing { at_ms: 100_000 }, at(0));
    watching
}

fn seen(watching: &Watching, seconds: i64) -> Watched {
    let now = &now() + SignedDuration::from_secs(seconds);
    watching.shown(&Habits::default(), &now)
}

#[test]
fn nothing_lies_on_the_picture_until_he_asks_for_it() {
    let opening = Watching::open(video(), None, 1);
    assert!(
        seen(&opening, 60).controls,
        "the way back is there while it opens"
    );
    let mut watching = plays();
    assert!(!seen(&watching, 0).controls);
    watching.tap(at(1));
    assert!(seen(&watching, 2).controls);
    // They go by themselves, and the page knows when to look again.
    assert_eq!(watching.next_tick(), Some(at(5)));
    assert!(!watching.tick(at(4)));
    assert!(watching.tick(at(5)) && !seen(&watching, 5).controls);
    // A second tap takes them away at once.
    watching.tap(at(6));
    watching.tap(at(7));
    assert!(!seen(&watching, 7).controls);
}

#[test]
fn the_first_frame_takes_the_controls_away_whatever_the_player_says_first() {
    let opened = || Playback::Opened {
        length_ms: 1_865_000,
        lines: Vec::new(),
        now: None,
    };
    let playing = || Playback::Playing { at_ms: 0 };
    for (one, other) in [(opened(), playing()), (playing(), opened())] {
        let mut watching = Watching::open(video(), None, 1);
        // The real player waits for its first bytes, and says so.
        watching.told(Playback::Waiting { at_ms: 0 }, at(0));
        assert!(seen(&watching, 0).controls);
        watching.told(one.clone(), at(1));
        watching.told(other.clone(), at(1));
        assert!(!seen(&watching, 1).controls, "{one:?} came first");
        // He asked for them while it opened, so they stay a moment.
        let mut watching = Watching::open(video(), None, 1);
        watching.tap(at(0));
        watching.told(one, at(1));
        watching.told(other, at(1));
        assert!(seen(&watching, 2).controls && !seen(&watching, 6).controls);
    }
}

#[test]
fn the_controls_stay_as_long_as_he_needs_them() {
    let mut watching = plays();
    watching.tap(at(0));
    assert_eq!(watching.play_or_pause(at(1)), Ask::Control(Control::Pause));
    assert!(seen(&watching, 900).controls && watching.next_tick().is_none());
    assert_eq!(watching.play_or_pause(at(900)), Ask::Control(Control::Play));
    watching.told(Playback::Playing { at_ms: 100_000 }, at(900));
    assert!(seen(&watching, 903).controls && !seen(&watching, 905).controls);
    watching.menu(at(905));
    assert!(seen(&watching, 2000).controls, "an open menu waits for him");
}

#[test]
fn d40_what_was_skipped_is_said_and_can_be_taken_back_for_ten_seconds() {
    let mut watching = plays();
    let cut = Cut {
        from_ms: 100_000,
        to_ms: 140_000,
        part: Part::Sponsor,
    };
    watching.told(Playback::Skipped(cut), at(0));
    let shown = seen(&watching, 1);
    let note = shown.note.unwrap();
    assert!(note.back && note.text == "Sponsor skipped" && !shown.controls);
    assert_eq!(shown.at_ms, 140_000);
    assert_eq!(watching.next_tick(), Some(at(10)));
    assert!(watching.tick(at(10)) && seen(&watching, 10).note.is_none());
    watching.told(Playback::Skipped(cut), at(20));
    assert_eq!(watching.go_back(), Ask::Control(Control::GoBack));
    assert!(seen(&watching, 21).note.is_none());
}

#[test]
fn r7_a_finished_video_stops_and_offers_to_begin_again() {
    let mut watching = plays();
    watching.told(Playback::Ended, at(0));
    let shown = seen(&watching, 500);
    assert!(shown.phase == Phase::Ended && shown.controls && shown.at_ms == shown.length_ms);
    assert_eq!(watching.play_or_pause(at(500)), Ask::Control(Control::Play));
    assert_eq!(seen(&watching, 500).at_ms, 0);
}

#[test]
fn a_hand_on_the_strip_moves_the_time_and_finds_the_way_back() {
    let mut watching = plays();
    watching.tap(at(0));
    watching.holds(700_000);
    let shown = seen(&watching, 60);
    assert_eq!((shown.at_ms, shown.held_from), (700_000, Some(100_000)));
    assert!(shown.controls, "they stay as long as the hand is there");
    // The video goes on meanwhile, and the hand keeps its place.
    watching.told(Playback::Playing { at_ms: 101_000 }, at(1));
    assert_eq!(seen(&watching, 1).at_ms, 700_000);
    let jump = watching.lets_go(3800.0, at(2));
    assert_eq!(jump, Some(Ask::Control(Control::Jump { to_ms: 700_000 })));
    assert_eq!(seen(&watching, 2).at_ms, 700_000);
    // Back where it was: 5 px beside it is no jump.
    watching.holds(719_000);
    assert_eq!(watching.lets_go(3800.0, at(3)), None);
    assert_eq!(seen(&watching, 3).at_ms, 700_000);
}

#[test]
fn ten_seconds_add_up_and_never_leave_the_video() {
    let mut watching = plays();
    let to = |ask| match ask {
        Ask::Control(Control::Jump { to_ms }) => to_ms,
        other => panic!("{other:?}"),
    };
    assert_eq!(to(watching.ten_seconds(true, at(0))), 110_000);
    assert_eq!(to(watching.ten_seconds(true, at(0))), 120_000);
    watching.told(Playback::Playing { at_ms: 3_000 }, at(1));
    assert_eq!(to(watching.ten_seconds(false, at(1))), 0);
    watching.told(Playback::Playing { at_ms: 1_864_000 }, at(1));
    assert_eq!(to(watching.ten_seconds(true, at(1))), 1_865_000);
}

#[test]
fn d25_a_refusal_can_be_tried_once_for_each_pause() {
    let mut watching = plays();
    let refused = Trouble::Refused { until: at(840) };
    watching.told(Playback::Trouble(refused.clone()), at(0));
    let ways = |watching: &Watching| -> Vec<String> {
        let stuck = seen(watching, 0).stuck.unwrap();
        stuck.ways.iter().map(|way| way.text.clone()).collect()
    };
    assert_eq!(ways(&watching), ["Open in the browser", "Try once"]);
    assert_eq!(watching.try_once(), Ask::Control(Control::TryOnce));
    assert!(seen(&watching, 1).stuck.is_none());
    watching.told(Playback::Trouble(refused), at(2));
    assert_eq!(ways(&watching), ["Open in the browser"]);
    assert!(
        seen(&watching, 2)
            .stuck
            .unwrap()
            .next
            .starts_with("It refused again")
    );
    watching.told(Playback::Playing { at_ms: 5 }, at(900));
    assert!(
        seen(&watching, 900).stuck.is_none(),
        "it plays again by itself"
    );
}

#[test]
fn r4_the_video_goes_on_without_what_is_missing() {
    let mut watching = plays();
    let what = Playback::Without {
        what: Extra::Skipping,
        why: Trouble::Offline,
    };
    watching.told(what, at(0));
    let shown = seen(&watching, 1);
    let note = shown.note.unwrap();
    assert!(!note.back && note.text.starts_with("SponsorBlock"));
    assert!(shown.stuck.is_none() && shown.phase == Phase::Playing);
}

#[test]
fn the_menu_shows_what_is_chosen_and_only_real_choices() {
    let mut watching = plays();
    watching.menu(at(0));
    let habits = Habits {
        speed: 125,
        lines: Some(720),
        full: false,
    };
    let rows = watching.shown(&habits, &now()).menu.unwrap();
    let on = |row: &[(String, bool, Act)]| -> Vec<String> {
        let on = row.iter().filter(|(_, on, _)| *on);
        on.map(|(text, ..)| text.clone()).collect()
    };
    // This video has no captions, so there is no row for them.
    assert_eq!(rows.len(), 2);
    assert_eq!(
        (on(&rows[0]), on(&rows[1])),
        (vec!["1.25×".into()], vec!["720p".into()])
    );
}
