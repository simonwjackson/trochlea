//! Whole evenings without a network, without a screen and without a speaker: a stream server on this computer, the
//! processor's decoders, and one minute of video that says in its picture and its sound where it is.
//!
//! `tests/make-videos` made the video. Frame N has N as 16 bars, and second N has the pitch 300 + 20 x N.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

#[path = "player_evening.rs"]
mod evening;

use std::{sync::atomic::Ordering::SeqCst, thread, time::Duration};

use trochlea_core::{Helper, Trouble};
use trochlea_stream::Codec;
use trochlea_youtube::{CaptionLine, Part, PartKind};

use super::*;
use crate::server::Rules;
use crate::{
    messages::{Extra, Quality, Speed},
    outside::InLibrary,
};
use evening::{Evening, Says, film, is_near, part, picture, track};

#[test]
fn every_codec_plays_with_its_sound() {
    for (id, codec) in [
        ("h264.mp4", Codec::H264),
        ("vp9.webm", Codec::Vp9),
        ("av1.mp4", Codec::Av1),
    ] {
        let evening = Evening::with(Says {
            pictures: vec![picture(id, codec, 1080)],
            ..Says::default()
        });
        evening.open(film());
        let opened = evening.wait(id, |event| matches!(event, Event::Opened { .. }));
        let Event::Opened {
            length_ms,
            lines,
            now,
        } = opened
        else {
            unreachable!()
        };
        assert!((59_900..60_200).contains(&length_ms), "{id}: {length_ms}");
        assert_eq!((lines, now), (vec![1080], Some(1080)), "{id}");
        evening.wait_for_place(id, 2000);
        evening.begins_at(0);
        let seen = evening.seen();
        for frame in &seen {
            assert!(is_near(*frame), "{id}: {frame:?}");
        }
        assert!(seen.len() >= 10, "{id}: only {} frames", seen.len());
        assert_eq!(evening.pitch_near(1500), 320, "{id}");
    }
}

#[test]
fn a_jump_lands_on_the_exact_frame_with_its_sound() {
    for (id, codec) in [
        ("h264.mp4", Codec::H264),
        ("vp9.webm", Codec::Vp9),
        ("av1.mp4", Codec::Av1),
    ] {
        let evening = Evening::with(Says {
            pictures: vec![picture(id, codec, 1080)],
            ..Says::default()
        });
        evening.open(film());
        evening.wait_for_place(id, 300);
        // Into the middle of a frame: WebM rounds its times to whole milliseconds.
        for (to_ms, number) in [(47_115, 1413), (9515, 285), (30_015, 900)] {
            // In a pause nothing comes after the first frame, so a busy screen cannot miss it.
            let is_paused = |event: &Event| matches!(event, Event::Paused { .. });
            evening.forget();
            evening.player.send(Command::Pause);
            evening.wait(id, is_paused);
            evening.orders_done();
            evening.forget();
            evening.player.send(Command::Jump { to_ms });
            assert_eq!(
                evening.wait(id, is_paused),
                Event::Paused { at_ms: to_ms },
                "{id}"
            );
            let first = evening.wait_for_frame();
            assert_eq!(first.number, number, "{id}: jump to {to_ms}");
            evening.player.send(Command::Play);
            evening.wait_for_place(id, to_ms + 700);
            let second = i64::from(to_ms / 1000);
            assert_eq!(
                evening.pitch_near(to_ms + 400),
                300 + 20 * second,
                "{id}: jump to {to_ms}"
            );
        }
    }
}

#[test]
fn a_jump_in_mp4_does_not_load_what_lies_between() {
    let evening = Evening::new();
    evening.open(film());
    evening.wait_for_place("the start", 300);
    evening.server.forget_asked();
    evening.player.send(Command::Jump { to_ms: 50_000 });
    evening.wait_for_place("the jump", 50_300);
    // The picture has 7.5 MB, and 80 % of them lie between. With the index GStreamer reads the last ten seconds.
    let picture = evening
        .server
        .asked()
        .into_iter()
        .filter(|asked| asked.path.starts_with("h264"));
    let before = picture
        .filter(|asked| (2_000_000..5_500_000).contains(&asked.from))
        .count();
    assert_eq!(before, 0, "pieces of what lies between");
}

#[test]
fn only_the_last_of_many_jumps_counts() {
    let evening = Evening::new();
    evening.open(film());
    evening.wait_for_place("the start", 1000);
    // The first one waits for the network, and each later one takes the place of the one before.
    evening.server.change(|rules| rules.silent = true);
    for to_ms in (15_000..=40_000).step_by(1000) {
        evening.player.send(Command::Jump { to_ms });
    }
    evening.player.send(Command::Jump { to_ms: 50_015 });
    evening.orders_done();
    evening.server.change(|rules| rules.silent = false);
    evening.begins_at(1500);
    let between = |frame: &evening::Seen| (100..1500).contains(&frame.number);
    assert!(
        !evening.seen().iter().any(between),
        "it went from place to place"
    );
}

#[test]
fn a_pause_stands_still_and_shows_where_he_jumps() {
    let evening = Evening::new();
    evening.open(film());
    evening.wait_for_place("the start", 1000);
    evening.player.send(Command::Pause);
    let Event::Paused { at_ms } =
        evening.wait("a pause", |event| matches!(event, Event::Paused { .. }))
    else {
        unreachable!()
    };
    assert_eq!(
        evening.kept.saved(),
        Some(at_ms / 1000),
        "a pause saves the place"
    );
    thread::sleep(Duration::from_millis(300));
    evening.forget();
    thread::sleep(Duration::from_millis(700));
    assert!(evening.seen().is_empty(), "it stands still");
    evening.player.send(Command::Jump { to_ms: 20_000 });
    assert_eq!(
        evening.wait("the jump", |event| matches!(event, Event::Paused { .. })),
        Event::Paused { at_ms: 20_000 }
    );
    assert_eq!(
        evening.wait_for_frame().number,
        600,
        "the frame of the new place"
    );
    thread::sleep(Duration::from_millis(500));
    assert_eq!(evening.seen().len(), 1, "and only this one");
    evening.player.send(Command::Play);
    evening.wait_for_place("it goes on", 20_500);
    let next = evening.seen()[1].number;
    assert!(
        (601..700).contains(&next),
        "after 600, and not 600 twice: {next}"
    );
}

#[test]
fn the_speed_changes_and_the_pitch_does_not() {
    let evening = Evening::new();
    evening.open(film());
    evening.wait_for_place("the start", 300);
    for (percent, slowest, fastest, start) in [(200, 1.6, 2.4, 15), (50, 0.35, 0.65, 40)] {
        evening.player.send(Command::Jump {
            to_ms: start * 1000,
        });
        evening.player.send(Command::Speed(Speed::percent(percent)));
        evening.begins_at(start * 30);
        let speed = evening.speed_from(start * 1000);
        assert!((slowest..fastest).contains(&speed), "{percent} %: {speed}");
        // With the samples only played faster, second 15 would sound like 1200 and not like 600.
        let second = start + u32::from(percent) / 100 * 2 + 1;
        assert_eq!(
            evening.pitch_near(second * 1000 + 500),
            300 + 20 * i64::from(second),
            "{percent} %"
        );
    }
}

#[test]
fn d47_a_video_goes_on_where_he_stopped() {
    let evening = Evening::new();
    evening.open(film());
    evening.player.send(Command::Jump { to_ms: 33_000 });
    evening.wait_for_place("the place", 34_100);
    evening.player.send(Command::Stop);
    evening.wait_until("the picture is gone", || evening.went() == 1);
    let saved = evening.kept.saved().unwrap();
    let last = evening.seen().last().unwrap().at_ms / 1000;
    assert!(
        saved >= 34 && u64::from(saved).abs_diff(last) <= 1,
        "{saved} and not {last}"
    );
    evening.forget();
    evening.open(film());
    evening.begins_at(saved * 30);
    // A link that names a second is stronger than the place.
    evening.player.send(Command::Stop);
    evening.wait_until("the picture is gone", || evening.went() == 2);
    evening.forget();
    evening.open(Open {
        from_ms: Some(5000),
        ..film()
    });
    evening.wait_until("the second of the link", || {
        evening
            .seen()
            .last()
            .is_some_and(|frame| frame.number >= 150)
    });
    evening.begins_at(150);
}

#[test]
fn d47_a_killed_app_loses_ten_seconds_at_most() {
    let evening = Evening::new();
    evening.open(film());
    evening.wait_for_place("eleven seconds", 11_500);
    let saved = evening
        .kept
        .saved()
        .expect("the place was saved while it played");
    let place = evening.named_place() / 1000;
    assert!(saved <= place && place - saved <= 11, "{saved} of {place}");
    assert!(evening.kept.saves.load(SeqCst) <= 2, "and not every second");
}

#[test]
fn a_player_that_goes_saves_the_place() {
    let evening = Evening::new();
    evening.open(film());
    evening.player.send(Command::Jump { to_ms: 40_000 });
    evening.wait_for_place("the place", 40_200);
    let kept = evening.kept.clone();
    drop(evening);
    assert!(matches!(kept.saved(), Some(40..=59)), "{:?}", kept.saved());
}

#[test]
fn d47_after_a_stop_whoever_waits_finds_the_place_saved() {
    let evening = Evening::new();
    evening.open(film());
    evening.player.send(Command::Jump { to_ms: 40_000 });
    evening.wait_for_place("the place", 40_200);
    evening.player.send(Command::Stop);
    evening.player.finish();
    let saved = evening.kept.saved();
    assert!(matches!(saved, Some(40..=59)), "{saved:?}");
}

#[test]
fn d40_a_sponsor_is_skipped_and_go_back_brings_it_back_for_ever() {
    let says = || Says {
        parts: Ok(vec![part(2000, 30_000, PartKind::Sponsor)]),
        ..Says::default()
    };
    let evening = Evening::with(says());
    evening.open(film());
    let skipped = evening.wait("the sponsor", |event| {
        matches!(event, Event::Skipped { .. })
    });
    assert_eq!(
        skipped,
        Event::Skipped {
            from_ms: 2000,
            to_ms: 30_000,
            kind: PartKind::Sponsor
        }
    );
    let sponsor = part(2000, 30_000, PartKind::Sponsor);
    assert!(evening.heard(|event| *event == Event::WillSkip(vec![sponsor])));
    evening.wait_for_place("after it", 30_400);
    let inside = evening
        .seen()
        .into_iter()
        .filter(|frame| (2200..29_900).contains(&frame.at_ms))
        .count();
    assert_eq!(inside, 0, "frames of the sponsor");
    evening.begins_at(900);

    evening.forget();
    evening.player.send(Command::GoBack);
    evening.wait_for_place("the sponsor", 3500);
    evening.begins_at(60);
    assert!(evening.heard(|event| *event == Event::WillSkip(Vec::new())));
    assert_eq!(evening.kept.parts(), [(2000, 30_000)], "R3");
    assert!(!evening.heard(|event| matches!(event, Event::Skipped { .. })));

    // Another day, with the same library.
    let another = Evening::again(says(), &evening);
    drop(evening);
    another.kept.forget_place();
    another.open(film());
    another.wait_for_place("the sponsor again", 4000);
    assert!(
        !another.heard(|event| matches!(event, Event::Skipped { .. })),
        "R3"
    );
}

#[test]
fn r1_a_jump_into_a_sponsor_plays_it() {
    let evening = Evening::with(Says {
        parts: Ok(vec![part(10_000, 40_000, PartKind::Sponsor)]),
        ..Says::default()
    });
    evening.open(film());
    evening.wait_for_place("the start", 500);
    evening.player.send(Command::Jump { to_ms: 20_000 });
    evening.wait_for_place("inside", 21_000);
    assert!(!evening.heard(|event| matches!(event, Event::Skipped { .. })));
}

#[test]
fn credits_at_the_end_end_the_video() {
    let evening = Evening::with(Says {
        parts: Ok(vec![part(50_000, 59_900, PartKind::Credits)]),
        ..Says::default()
    });
    evening.open(Open {
        from_ms: Some(49_000),
        ..film()
    });
    evening.wait("the end", |event| *event == Event::Ended);
    assert_eq!(
        evening.kept.saved(),
        Some(60),
        "and it counts as watched to its end"
    );
    evening.forget();
    evening.player.send(Command::GoBack);
    evening.wait_for_place("the credits", 50_300);
}

#[test]
fn d17_at_the_end_it_stops_and_play_shows_it_again() {
    let evening = Evening::new();
    evening.open(Open {
        from_ms: Some(58_500),
        ..film()
    });
    evening.wait("the end", |event| *event == Event::Ended);
    assert_eq!(evening.kept.saved(), Some(60));
    let last = evening.seen().last().unwrap().number;
    // A busy processor leaves late frames out, and the last ones too.
    assert!(last >= 1700, "the last frame was {last}");
    evening.forget();
    thread::sleep(Duration::from_millis(800));
    assert!(
        evening.seen().is_empty() && !evening.heard(|_| true),
        "nothing plays by itself"
    );
    evening.player.send(Command::Play);
    evening.wait_for_place("again", 1000);
    evening.begins_at(0);
}

#[test]
fn a_jump_behind_the_end_is_the_end() {
    let evening = Evening::new();
    evening.open(film());
    evening.wait_for_place("the start", 300);
    evening.player.send(Command::Jump { to_ms: 900_000 });
    evening.wait("the end", |event| *event == Event::Ended);
}

#[test]
fn another_quality_goes_on_at_the_same_place_without_a_lookup() {
    let evening = Evening::with(Says {
        pictures: vec![
            picture("h264.mp4", Codec::H264, 1080),
            picture("vp9.webm", Codec::Vp9, 720),
        ],
        ..Says::default()
    });
    evening.open(film());
    evening.wait_for_place("the start", 1500);
    evening.forget();
    evening
        .player
        .send(Command::Quality(Quality { lines: 720 }));
    let opened = evening.wait("the smaller picture", |event| {
        matches!(event, Event::Opened { .. })
    });
    assert!(matches!(opened, Event::Opened { now: Some(720), .. }));
    evening.wait_for_place("it goes on", 3500);
    let places: Vec<_> = evening.seen().iter().map(|frame| frame.at_ms).collect();
    assert!(
        places.windows(2).all(|two| two[1] + 1200 > two[0]),
        "it did not start again: {places:?}"
    );
    assert_eq!(evening.says.lookups.load(SeqCst), 1);
}

#[test]
fn with_a_dark_screen_only_the_sound_goes_on() {
    let evening = Evening::new();
    evening.open(film());
    evening.wait_for_place("the start", 1000);
    evening.player.send(Command::SoundOnly(true));
    evening.wait_until("the picture is gone", || evening.went() == 1);
    let from = evening.place();
    evening.forget();
    evening.server.forget_asked();
    evening.wait_for_place("the sound goes on", from + 3000);
    assert!(evening.seen().is_empty(), "no frame");
    assert!(
        !evening
            .server
            .asked()
            .iter()
            .any(|asked| asked.path.starts_with("h264")),
        "and no byte for one"
    );
    assert!(
        evening.longest_silence() < 100,
        "the sound had a gap of {} ms",
        evening.longest_silence()
    );
    let second = evening.place() / 1000 - 1;
    assert_eq!(
        evening.pitch_near(second * 1000 + 500),
        300 + 20 * i64::from(second)
    );

    evening.player.send(Command::SoundOnly(false));
    let frame = evening.wait_for_frame();
    assert!(
        frame.at_ms > u64::from(from) + 2500 && is_near(frame),
        "{frame:?} after {from}"
    );
}

#[test]
fn a_video_opened_in_the_dark_has_no_picture_until_he_looks() {
    let evening = Evening::new();
    evening.player.send(Command::SoundOnly(true));
    evening.open(film());
    let opened = evening.wait("the sound", |event| matches!(event, Event::Opened { .. }));
    assert!(matches!(opened, Event::Opened { now: None, .. }));
    evening.wait_for_place("it plays", 500);
    assert!(evening.seen().is_empty());
    evening.player.send(Command::SoundOnly(false));
    assert!(evening.wait_for_frame().at_ms >= 400);
}

#[test]
fn a_lost_connection_stops_picture_and_sound_together_and_they_go_on_together() {
    let evening = Evening::new();
    evening.open(film());
    evening.wait_for_place("the start", 1000);
    evening.forget();
    evening.server.change(|rules| rules.silent = true);
    let waiting = evening.wait("it waits", |event| matches!(event, Event::Waiting { .. }));
    let Event::Waiting { at_ms } = waiting else {
        unreachable!()
    };
    thread::sleep(Duration::from_millis(500));
    let last = *evening.seen().last().unwrap();
    evening.forget();
    thread::sleep(Duration::from_secs(1));
    assert!(evening.seen().is_empty(), "it stands still at {at_ms}");
    evening.server.change(|rules| rules.silent = false);
    evening.wait_for_place("it goes on", at_ms + 1000);
    let next = evening.seen()[0];
    // On from where it stood, and nothing twice. The picture itself may have been behind that place.
    assert!(
        next.number >= last.number && next.at_ms <= u64::from(at_ms) + 1000,
        "stood at {at_ms}, {last:?}, and then {next:?}"
    );
    assert!(!evening.heard(|event| matches!(event, Event::Trouble(_))));
}

#[test]
fn a_refused_address_costs_one_lookup_and_nobody_notices() {
    let evening = Evening::new();
    evening.server.change(|rules| {
        rules.refuses_with = Some(403);
        rules.good.insert("0".to_owned());
    });
    evening.open(film());
    evening.wait_for_place("the start", 1000);
    evening.server.change(|rules| {
        rules.good.clear();
        rules.good.insert("1".to_owned());
    });
    evening.wait_for_place("far behind what was in hand", 12_000);
    assert_eq!(
        evening.says.lookups.load(SeqCst),
        2,
        "one for the start, one for both streams"
    );
    assert!(!evening.heard(|event| matches!(event, Event::Trouble(_))));
}

#[test]
fn when_youtube_refuses_on_the_way_it_plays_what_it_has_and_says_so() {
    let until = "2026-12-24T03:15:00Z".parse().unwrap();
    let evening = Evening::with(Says {
        again: Some(Trouble::Refused { until }),
        ..Says::default()
    });
    evening.server.change(|rules| {
        rules.refuses_with = Some(403);
        rules.good.insert("0".to_owned());
    });
    evening.open(film());
    evening.wait_for_place("the start", 500);
    evening.server.change(|rules| rules.good.clear());
    let trouble = evening.wait("the refusal", |event| matches!(event, Event::Trouble(_)));
    assert_eq!(trouble, Event::Trouble(Trouble::Refused { until }));
    let at = evening.place();
    assert!(at >= 1000, "what was in hand was played: {at}");
    assert_eq!(evening.kept.saved(), Some(at / 1000), "his place is safe");
    // Later it works again, and he presses play.
    evening.says.refuses_no_more();
    evening.server.change(|rules| rules.refuses_with = None);
    evening.forget();
    evening.player.send(Command::Play);
    evening.wait_for_place("it goes on", at + 500);
    assert!(evening.seen()[0].at_ms + 100 >= u64::from(at));
}

#[test]
fn a_refusal_at_the_start_is_said_and_one_more_try_goes_by_hand() {
    let until = "2026-12-24T03:15:00Z".parse().unwrap();
    let evening = Evening::with(Says {
        first: Some(Trouble::Refused { until }),
        ..Says::default()
    });
    evening.open(film());
    let trouble = evening.wait("the refusal", |event| matches!(event, Event::Trouble(_)));
    assert_eq!(trouble, Event::Trouble(Trouble::Refused { until }));
    assert_eq!(evening.kept.saved(), None, "nothing was played");
    evening.says.refuses_no_more();
    evening.open(Open {
        once_more: true,
        ..film()
    });
    evening.wait_for_place("it plays", 300);
    assert_eq!(evening.says.by_hand.load(SeqCst), 1);
}

#[test]
fn an_old_video_with_both_in_one_file_plays() {
    let evening = Evening::with(Says {
        pictures: vec![picture("both.mp4", Codec::H264, 360)],
        sound: "both.mp4",
        ..Says::default()
    });
    evening.open(film());
    evening.wait_for_place("the start", 500);
    evening.player.send(Command::Jump { to_ms: 25_000 });
    evening.wait_for_place("a jump", 25_700);
    evening.begins_at(750);
    assert_eq!(evening.pitch_near(25_400), 800);
}

#[test]
fn a_silent_video_plays_and_a_dark_screen_pauses_it() {
    let evening = Evening::with(Says {
        sound: "",
        ..Says::default()
    });
    evening.open(film());
    evening.wait_for_place("the start", 700);
    assert!(is_near(*evening.seen().last().unwrap()));
    evening.player.send(Command::SoundOnly(true));
    evening.wait("a pause", |event| matches!(event, Event::Paused { .. }));
}

#[test]
fn r4_without_sponsorblock_the_video_plays() {
    let evening = Evening::with(Says {
        parts: Err(Trouble::HelperMissing(Helper::SponsorBlock)),
        ..Says::default()
    });
    evening.open(film());
    let without = evening.wait("one small line", |event| {
        matches!(event, Event::Without { .. })
    });
    assert_eq!(
        without,
        Event::Without {
            what: Extra::Skipping,
            why: Trouble::HelperMissing(Helper::SponsorBlock)
        }
    );
    evening.wait_for_place("it plays", 500);
}

#[test]
fn parts_of_another_cut_of_the_video_are_not_skipped() {
    let evening = Evening::with(Says {
        parts: Ok(vec![Part {
            length_ms: Some(90_000),
            ..part(500, 30_000, PartKind::Sponsor)
        }]),
        ..Says::default()
    });
    evening.open(film());
    evening.wait_for_place("inside", 1800);
    assert!(!evening.heard(|event| matches!(event, Event::Skipped { .. })));
}

#[test]
fn r7_captions_come_when_he_asks_and_go_when_he_does_not() {
    let evening = Evening::with(Says {
        lines: Ok(vec![CaptionLine {
            from_ms: 1000,
            to_ms: 20_000,
            text: "Salt gets into everything.".to_owned(),
        }]),
        ..Says::default()
    });
    evening.open(film());
    evening.wait_for_place("the start", 1500);
    assert!(!evening.heard(|event| matches!(event, Event::Caption(_))));
    evening.player.send(Command::Captions(Some(track())));
    let caption = evening.wait("a caption", |event| matches!(event, Event::Caption(_)));
    assert_eq!(
        caption,
        Event::Caption(Some("Salt gets into everything.".to_owned()))
    );
    evening.forget();
    evening.player.send(Command::Jump { to_ms: 30_000 });
    assert_eq!(
        evening.wait("it goes", |event| matches!(event, Event::Caption(_))),
        Event::Caption(None)
    );
    evening.player.send(Command::Jump { to_ms: 5000 });
    evening.wait("it comes back", |event| {
        matches!(event, Event::Caption(Some(_)))
    });
    evening.forget();
    evening.player.send(Command::Captions(None));
    assert_eq!(
        evening.wait("off", |event| matches!(event, Event::Caption(_))),
        Event::Caption(None)
    );
}

#[test]
fn what_is_no_video_is_said_and_does_not_hang() {
    let evening = Evening::new();
    evening.server.replace("h264.mp4", vec![42; 300_000]);
    evening.open(film());
    let trouble = evening.wait("trouble", |event| matches!(event, Event::Trouble(_)));
    assert!(
        matches!(trouble, Event::Trouble(Trouble::DoesNotPlay { .. })),
        "{trouble:?}"
    );
}

#[test]
fn a_computer_without_a_speaker_still_shows_the_picture() {
    // There is no sound server where the tests run.
    let evening = Evening::with(Says {
        speaker: true,
        ..Says::default()
    });
    evening.open(film());
    evening.wait_for_place("it plays", 1000);
    evening.begins_at(0);
}

#[test]
fn when_the_chip_fails_the_processor_takes_over() {
    // This computer claims a decoder that cannot be started.
    let evening = Evening::on(
        Says::default(),
        Decoders::with(|name| matches!(name, "v4l2h264dec" | "avdec_h264")),
    );
    evening.open(film());
    evening.wait_for_place("it plays", 700);
    assert!(is_near(*evening.seen().last().unwrap()));
}

#[test]
fn a_screen_that_cannot_paint_gets_other_frames() {
    let evening = Evening::new();
    evening.open(film());
    evening.wait_for_place("the start", 500);
    evening.frames.cannot_paint();
    evening.wait_for_place("it goes on", 1500);
    assert_eq!(evening.says.lookups.load(SeqCst), 1);
}

#[test]
fn another_video_leaves_the_first_one_behind() {
    let evening = Evening::with(Says {
        takes: Duration::from_millis(400),
        ..Says::default()
    });
    // He opens one, and another one before the first is found.
    evening.open(Open {
        from_ms: Some(50_000),
        ..film()
    });
    thread::sleep(Duration::from_millis(100));
    evening.open(Open {
        from_ms: Some(10_000),
        ..film()
    });
    evening.wait_for_place("the second", 10_500);
    thread::sleep(Duration::from_millis(500));
    assert!(
        evening.seen().iter().all(|frame| frame.at_ms < 20_000),
        "nothing of the first"
    );
}

#[test]
fn he_can_stop_while_it_is_still_looked_for() {
    let evening = Evening::with(Says {
        takes: Duration::from_millis(300),
        ..Says::default()
    });
    evening.open(film());
    evening.player.send(Command::Stop);
    thread::sleep(Duration::from_millis(900));
    assert!(evening.seen().is_empty());
    assert_eq!(evening.kept.saved(), None);
}

#[test]
fn the_real_library_keeps_the_place_and_the_parts() {
    let folder = tempfile::tempdir().unwrap();
    let now = "2026-12-24T12:00:00Z".parse().unwrap();
    let open = || InLibrary {
        library: Arc::new(
            trochlea_library::Library::open(folder.path(), now)
                .unwrap()
                .0,
        ),
        clock: Arc::new(trochlea_youtube::HandClock::at(now)),
    };
    let says = || Says {
        parts: Ok(vec![part(15_000, 30_000, PartKind::Sponsor)]),
        ..Says::default()
    };
    let video = film().video.id;
    let evening = Evening::in_library(says(), open());
    evening.open(Open {
        from_ms: Some(14_000),
        ..film()
    });
    evening.wait("the sponsor", |event| {
        matches!(event, Event::Skipped { .. })
    });
    evening.player.send(Command::GoBack);
    // By its frames: the player has just said that it is at second 30, and that would do for `wait_for_place`.
    evening.begins_at(450);
    evening.wait_until("a second of the sponsor", || {
        let inside = |frame: &evening::Seen| (485..800).contains(&frame.number);
        evening.seen().iter().any(inside)
    });
    drop(evening);

    let library = open();
    assert_eq!(
        library.library.kept_parts(&video),
        Ok(vec![(15_000, 30_000)]),
        "R3"
    );
    let place = library.library.place(&video).unwrap().unwrap();
    assert!((16..28).contains(&place), "D47: {place}");
    assert_eq!(library.library.is_watched(&video), Ok(false));
    let evening = Evening::in_library(says(), library);
    evening.open(film());
    evening.begins_at(place * 30);
    evening.wait_for_place("he goes on inside the sponsor", place * 1000 + 1000);
    assert!(
        !evening.heard(|event| matches!(event, Event::Skipped { .. })),
        "R3"
    );
    evening.player.send(Command::Jump { to_ms: 59_000 });
    evening.wait("the end", |event| *event == Event::Ended);
    drop(evening);
    assert_eq!(open().library.is_watched(&video), Ok(true), "D47");
}

#[test]
fn d31_a_video_that_he_deletes_while_it_plays_does_not_come_back() {
    let evening = Evening::new();
    let open = film();
    let id = open.video.id.clone();
    evening.open(open);
    evening.wait_for_place("it plays", 1500);
    evening.player.send(Command::Pause);
    evening.wait_until("a pause saves", || evening.kept.saved().is_some());
    evening.player.send(Command::Play);
    let another = trochlea_core::VideoId::new("inv0002cloc").unwrap();
    evening.player.forget(&another);
    assert_eq!(evening.went(), 0, "another video does not matter");
    evening.player.forget(&id);
    evening.kept.forget_place();
    let saves = evening.kept.saves.load(SeqCst);
    evening.wait_until("the picture is gone", || evening.went() == 1);
    let kept = evening.kept.clone();
    drop(evening);
    assert_eq!((kept.saved(), kept.saves.load(SeqCst)), (None, saves));
}

/// What he does while an old frame still waits for a screen that is busy.
fn leaves_an_old_frame(
    evening: &Evening,
    what: &str,
    silent: impl Fn(&mut Rules),
    command: Command,
) {
    evening.screen_is_busy();
    evening.server.change(silent);
    evening.forget();
    evening.player.send(command);
    // The player has gone away from the old place, and the new one is not there: the server says nothing.
    evening.wait(what, |event| matches!(event, Event::Waiting { .. }));
    evening.screen_is_free();
    thread::sleep(Duration::from_millis(300));
    assert_eq!(
        evening.seen(),
        [],
        "{what}: a frame of the old place came after it"
    );
    evening
        .server
        .change(|rules| (rules.silent, rules.silent_after) = (false, None));
}

#[test]
fn after_a_jump_no_frame_of_the_old_place_comes() {
    let evening = Evening::new();
    evening.open(film());
    evening.wait_for_place("the start", 1000);
    let jump = Command::Jump { to_ms: 50_015 };
    leaves_an_old_frame(&evening, "a jump", |rules| rules.silent = true, jump);
    evening.begins_at(1500);
}

#[test]
fn after_go_back_no_frame_from_behind_the_sponsor_comes() {
    let evening = Evening::with(Says {
        parts: Ok(vec![part(2000, 30_000, PartKind::Sponsor)]),
        ..Says::default()
    });
    evening.open(film());
    evening.wait_for_place("behind the sponsor", 31_000);
    leaves_an_old_frame(
        &evening,
        "go back",
        |rules| rules.silent = true,
        Command::GoBack,
    );
    evening.begins_at(60);
}

#[test]
fn after_another_quality_no_frame_of_the_old_picture_comes() {
    let evening = Evening::with(Says {
        pictures: vec![
            picture("h264.mp4", Codec::H264, 1080),
            picture("vp9.webm", Codec::Vp9, 720),
        ],
        ..Says::default()
    });
    evening.open(film());
    evening.wait_for_place("the start", 1000);
    let silent = |rules: &mut Rules| rules.silent_after = Some(("vp9", 1));
    let smaller = Command::Quality(Quality { lines: 720 });
    leaves_an_old_frame(&evening, "another quality", silent, smaller);
    assert!(evening.wait_for_frame().at_ms >= 1000);
}

#[test]
fn a_busy_screen_gets_a_later_frame_and_never_an_older_one() {
    let evening = Evening::new();
    evening.open(film());
    evening.wait_for_place("the start", 1000);
    evening.screen_is_busy();
    evening.forget();
    evening.player.send(Command::Jump { to_ms: 30_015 });
    evening.orders_done();
    let missed = evening.frames.missed();
    evening.wait_until("four frames are replaced", || {
        evening.frames.missed() >= missed + 4
    });
    evening.screen_is_free();
    assert!(evening.wait_for_frame().number >= 904);
    evening.begins_at(900);
}

#[test]
fn a_video_has_its_very_last_frame() {
    let evening = Evening::new();
    evening.open(film());
    evening.wait_for_place("the start", 300);
    evening.player.send(Command::Pause);
    evening.wait("a pause", |event| matches!(event, Event::Paused { .. }));
    evening.orders_done();
    evening.forget();
    evening.player.send(Command::Jump { to_ms: 59_990 });
    assert_eq!(evening.wait_for_frame().number, 1799);
}
