//! What he does, and what the other parts ask.

#![allow(clippy::unwrap_used)]

mod common;

use std::{fs, os::unix::fs::PermissionsExt, thread};

use common::{answers, at, channel, id, open, quiet, tempdir, video};
use trochlea_core::{Trouble, Video};
use trochlea_library::{How, Library, PAGE, Setting, Settings, WatchLater};

#[test]
fn a_follow_stays_after_the_app_closed() {
    let folder = tempdir().unwrap();
    let library = quiet(folder.path());
    library.follow(&channel(2), at(1)).unwrap();
    library.follow(&channel(1), at(2)).unwrap();
    drop(library);

    let followed = quiet(folder.path()).followed().unwrap();
    let names: Vec<_> = followed.iter().map(|one| &one.channel.name[..]).collect();
    assert_eq!(names, ["Invented channel 1", "Invented channel 2"]);
    assert_eq!(followed[1].since, at(1));
}

#[test]
fn d43_a_second_follow_keeps_the_first_day_and_takes_the_new_name() {
    let folder = tempdir().unwrap();
    let library = quiet(folder.path());
    library.follow(&channel(1), at(1)).unwrap();
    let mut renamed = channel(1);
    renamed.name = "Another name".to_owned();
    let undo = library.follow(&renamed, at(50)).unwrap();
    let followed = library.followed().unwrap();
    assert_eq!(followed[0].channel.name, "Another name");
    assert_eq!(followed[0].since, at(1));

    // The second press changed no follow, so its undo does not end the first one.
    library.undo(undo).unwrap();
    assert_eq!(library.followed().unwrap().len(), 1);
}

#[test]
fn r2_every_press_can_be_undone() {
    let folder = tempdir().unwrap();
    let library = quiet(folder.path());
    library.follow(&channel(1), at(1)).unwrap();
    library.refuse_channel(&channel(2), at(5)).unwrap();
    let before = answers(&library, 5);

    let presses: [&dyn Fn(&Library) -> _; 7] = [
        &|library| library.follow(&channel(3), at(9)),
        &|library| library.follow(&channel(2), at(9)),
        &|library| library.unfollow(&channel(1).id),
        &|library| library.refuse_channel(&channel(1), at(5)),
        &|library| library.refuse_channel(&channel(4), at(5)),
        &|library| library.refuse_video(&video(3), at(5)),
        &|library| library.swipe_away(&id(3)),
    ];
    for (number, press) in presses.iter().enumerate() {
        let undo = press(&library).unwrap();
        assert_ne!(answers(&library, 5), before, "press {number} did nothing");
        library.undo(undo).unwrap();
        assert_eq!(
            answers(&library, 5),
            before,
            "press {number} left something"
        );
    }
}

#[test]
fn r2_an_undo_does_not_take_back_what_he_had_done_before() {
    let folder = tempdir().unwrap();
    let library = quiet(folder.path());
    library.swipe_away(&id(1)).unwrap();
    library.refuse_video(&video(1), at(5)).unwrap();
    let again = library.swipe_away(&id(1)).unwrap();
    library.undo(again).unwrap();
    let again = library.refuse_video(&video(1), at(5)).unwrap();
    library.undo(again).unwrap();
    assert!(library.is_swiped(&id(1)).unwrap());
    assert!(library.is_refused(&id(1), &channel(1).id).unwrap());
}

#[test]
fn a_channel_is_followed_or_refused_and_never_both() {
    let folder = tempdir().unwrap();
    let library = quiet(folder.path());
    library.follow(&channel(1), at(1)).unwrap();
    library.refuse_channel(&channel(1), at(5)).unwrap();
    assert_eq!(library.followed().unwrap(), []);
    assert!(library.is_refused(&id(9), &channel(1).id).unwrap());

    library.follow(&channel(1), at(2)).unwrap();
    assert_eq!(library.followed().unwrap().len(), 1);
    assert!(!library.is_refused(&id(9), &channel(1).id).unwrap());
}

#[test]
fn d47_eighty_percent_makes_it_watched() {
    let folder = tempdir().unwrap();
    let library = quiet(folder.path());
    library.played_to(&video(1), 799, at(1)).unwrap();
    assert!(!library.is_watched(&id(1)).unwrap());
    assert_eq!(library.place(&id(1)).unwrap(), Some(799));

    library.played_to(&video(1), 800, at(2)).unwrap();
    assert!(library.is_watched(&id(1)).unwrap());
    assert_eq!(library.place(&id(1)).unwrap(), Some(800));

    // It ended. The next time it starts from the beginning.
    library.played_to(&video(1), 995, at(3)).unwrap();
    assert!(library.is_watched(&id(1)).unwrap());
    assert_eq!(library.place(&id(1)).unwrap(), None);

    // Watching it again does not make it unwatched.
    library.played_to(&video(1), 300, at(4)).unwrap();
    assert!(library.is_watched(&id(1)).unwrap());
    assert_eq!(library.place(&id(1)).unwrap(), Some(300));
}

#[test]
fn d47_a_video_without_a_length_keeps_its_place_and_is_not_watched() {
    let folder = tempdir().unwrap();
    let library = quiet(folder.path());
    let unknown = Video {
        seconds: None,
        ..video(1)
    };
    library.played_to(&unknown, 90_000, at(1)).unwrap();
    assert!(!library.is_watched(&id(1)).unwrap());
    assert_eq!(library.place(&id(1)).unwrap(), Some(90_000));

    // The length that came once is known from then on.
    library.played_to(&video(1), 500, at(2)).unwrap();
    library.played_to(&unknown, 850, at(3)).unwrap();
    assert!(library.is_watched(&id(1)).unwrap());
}

#[test]
fn a_video_opened_by_mistake_is_not_in_the_history() {
    let folder = tempdir().unwrap();
    let library = quiet(folder.path());
    library.played_to(&video(1), 9, at(1)).unwrap();
    assert_eq!(library.history(0).unwrap().items, []);

    // Nor does a short look take away the place where he really was.
    library.played_to(&video(1), 500, at(2)).unwrap();
    library.played_to(&video(1), 3, at(3)).unwrap();
    assert_eq!(library.place(&id(1)).unwrap(), Some(500));

    // A Short of eight seconds is watched after seven.
    let short = Video {
        seconds: Some(8),
        ..video(2)
    };
    library.played_to(&short, 7, at(4)).unwrap();
    assert!(library.is_watched(&id(2)).unwrap());
}

#[test]
fn r3_the_parts_he_went_back_to_are_kept() {
    let folder = tempdir().unwrap();
    let library = quiet(folder.path());
    for (from, to) in [
        (9000, 12_000),
        (0, 5000),
        (4000, 6000),
        (6000, 7000),
        (8, 8),
    ] {
        library.do_not_skip(&id(1), from, to).unwrap();
    }
    library.do_not_skip(&id(2), 1, 2).unwrap();
    drop(library);
    let library = quiet(folder.path());
    assert_eq!(
        library.kept_parts(&id(1)).unwrap(),
        [(0, 7000), (9000, 12_000)]
    );
    assert_eq!(library.kept_parts(&id(3)).unwrap(), []);
}

#[test]
fn d21_d32_d69_the_six_settings_and_their_defaults() {
    let folder = tempdir().unwrap();
    let library = quiet(folder.path());
    let defaults = Settings {
        endless: true,
        quiet: false,
        comments: false,
        sponsorblock: true,
        dearrow: false,
        watch_later: WatchLater::UntilRemoved,
    };
    assert_eq!(library.settings().unwrap(), defaults);
    for setting in [
        Setting::Endless(false),
        Setting::Quiet(true),
        Setting::Comments(true),
        Setting::SponsorBlock(false),
        Setting::DeArrow(true),
        Setting::WatchLater(WatchLater::ThirtyDays),
    ] {
        library.change(setting).unwrap();
    }
    drop(library);
    let changed = Settings {
        endless: false,
        quiet: true,
        comments: true,
        sponsorblock: false,
        dearrow: true,
        watch_later: WatchLater::ThirtyDays,
    };
    assert_eq!(quiet(folder.path()).settings().unwrap(), changed);
}

#[test]
fn d69_a_file_from_before_quiet_mode_has_it_off() {
    let folder = tempdir().unwrap();
    let old = include_bytes!("files/version-1.db");
    fs::write(folder.path().join("library.db"), old).unwrap();
    let library = quiet(folder.path());
    // He had changed one setting there, and that one stays.
    let expected = Settings {
        endless: false,
        ..Settings::default()
    };
    assert_eq!(library.settings().unwrap(), expected);
    assert!(!expected.quiet);
    library.change(Setting::Quiet(true)).unwrap();
    assert!(library.settings().unwrap().quiet);
}

#[test]
fn d56_half_watched_videos_are_on_top_and_then_the_latest() {
    let folder = tempdir().unwrap();
    let library = quiet(folder.path());
    for number in 0..45 {
        let seconds = if number % 20 == 3 { 400 } else { 900 };
        library
            .played_to(&video(number), seconds, at(i64::from(number)))
            .unwrap();
    }
    let first = library.history(0).unwrap();
    let ids: Vec<_> = first.items.iter().map(|seen| seen.id.clone()).collect();
    assert_eq!(ids[..5], [id(43), id(23), id(3), id(44), id(42)]);
    assert_eq!(first.items[0].how, How::Halfway { place: 400 });
    assert_eq!(first.items[3].how, How::Watched);
    assert_eq!(first.items[3].at, Some(at(44)));
    assert_eq!((first.items.len(), first.more), (PAGE as usize, true));

    let last = library.history(2).unwrap();
    assert_eq!((last.items.len(), last.more), (5, false));
    assert_eq!(library.history(3).unwrap().items, []);
    assert_eq!(library.history(u32::MAX).unwrap().items, []);
}

#[test]
fn d56_exactly_one_full_page_has_no_other_behind_it() {
    let folder = tempdir().unwrap();
    let library = quiet(folder.path());
    for number in 0..PAGE {
        library.played_to(&video(number), 900, at(1)).unwrap();
    }
    assert!(!library.history(0).unwrap().more);
}

#[test]
fn d16_the_picks_start_from_what_he_watched_and_not_from_what_he_refused() {
    let folder = tempdir().unwrap();
    let library = quiet(folder.path());
    for number in 1..=5 {
        let seconds = if number == 5 { 300 } else { 900 };
        library
            .played_to(&video(number), seconds, at(i64::from(number)))
            .unwrap();
    }
    library.refuse_video(&video(2), at(5)).unwrap();
    library.refuse_channel(&channel(3), at(5)).unwrap();
    let ids = |limit| -> Vec<_> {
        let seeds = library.seeds(limit).unwrap();
        seeds.into_iter().map(|seen| seen.id).collect()
    };
    assert_eq!(ids(10), [id(4), id(1)]);
    assert_eq!(ids(1), [id(4)]);
}

#[test]
fn d16_d31_the_file_has_no_place_for_what_he_ignored() {
    let folder = tempdir().unwrap();
    drop(quiet(folder.path()));
    let file = rusqlite::Connection::open(folder.path().join("library.db")).unwrap();
    let mut columns: Vec<String> = file
        .prepare(
            "SELECT m.name || '.' || c.name FROM sqlite_schema m, pragma_table_info(m.name) c
            WHERE m.type = 'table' AND c.name <> 'seal'",
        )
        .unwrap()
        .query_map([], |row| row.get(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    columns.sort();
    // A new column fails this test on purpose. Before it goes in here, say which deed of his it
    // holds. A pick that was shown, a page that was opened and a search are none.
    let deeds = [
        "file.version",
        "followed.channel",
        "followed.name",
        "followed.since",
        "kept.from_ms",
        "kept.to_ms",
        "kept.video",
        "refused_channel.at",
        "refused_channel.channel",
        "refused_channel.name",
        "refused_video.at",
        "refused_video.channel",
        "refused_video.channel_name",
        "refused_video.title",
        "refused_video.video",
        "seen.at",
        "seen.channel",
        "seen.channel_name",
        "seen.halfway",
        "seen.place",
        "seen.seconds",
        "seen.title",
        "seen.turn",
        "seen.video",
        "seen.watched",
        "setting.name",
        "setting.value",
        "swiped.video",
    ];
    assert_eq!(columns, deeds);
}

#[test]
fn d16_a_question_leaves_nothing_behind() {
    let folder = tempdir().unwrap();
    let library = quiet(folder.path());
    library.played_to(&video(1), 900, at(1)).unwrap();
    let files = || -> Vec<_> {
        ["library.db", "library-copy.db", "library-day.db"]
            .iter()
            .map(|name| fs::read(folder.path().join(name)).unwrap())
            .collect()
    };
    let before = files();
    answers(&library, 50);
    assert!(files() == before, "asking changed a file");
    drop(library);
    assert!(files() == before, "closing changed a file");
    assert_eq!(fs::read_dir(folder.path()).unwrap().count(), 4);
}

#[test]
fn d58_nobody_else_on_the_computer_can_read_it() {
    let folder = tempdir().unwrap();
    let mine = folder.path().join("share/trochlea");
    drop(quiet(&mine));
    let rights = |path| fs::metadata(path).unwrap().permissions().mode() & 0o777;
    assert_eq!(rights(mine.clone()), 0o700);
    for name in [
        "library.db",
        "library-copy.db",
        "library-day.db",
        "library.lock",
    ] {
        assert_eq!(rights(mine.join(name)), 0o600, "{name}");
    }
}

#[test]
fn d47_one_video_says_the_same_as_the_history() {
    let folder = tempdir().unwrap();
    let library = quiet(folder.path());
    library.played_to(&video(1), 400, at(1)).unwrap();
    library.played_to(&video(2), 850, at(2)).unwrap();
    // Watched, and now he is in the middle of it once more.
    library.played_to(&video(3), 995, at(3)).unwrap();
    library.played_to(&video(3), 200, at(4)).unwrap();
    let how = |number| library.seen(&id(number)).unwrap().map(|seen| seen.how);
    assert_eq!(how(1), Some(How::Halfway { place: 400 }));
    assert_eq!(how(2), Some(How::Watched));
    assert_eq!(how(3), Some(How::Halfway { place: 200 }));
    assert_eq!(how(4), None);
    for seen in library.history(0).unwrap().items {
        assert_eq!(library.seen(&seen.id).unwrap(), Some(seen));
    }
}

#[test]
fn several_threads_share_one_library() {
    let folder = tempdir().unwrap();
    let library = quiet(folder.path());
    thread::scope(|threads| {
        for part in 0..4 {
            let library = &library;
            threads.spawn(move || {
                for number in 0..25 {
                    library
                        .played_to(&video(part * 25 + number), 900, at(1))
                        .unwrap();
                    library.history(0).unwrap();
                }
            });
        }
    });
    assert_eq!(library.seeds(1000).unwrap().len(), 100);
}

#[test]
fn a_second_start_is_told_and_changes_nothing() {
    let folder = tempdir().unwrap();
    let library = quiet(folder.path());
    library.follow(&channel(1), at(1)).unwrap();
    let second = Library::open(folder.path(), at(2)).map(|_| ());
    assert_eq!(second, Err(Trouble::LibraryInUse));
    library.follow(&channel(2), at(3)).unwrap();
    drop(library);
    assert_eq!(open(folder.path()).0.followed().unwrap().len(), 2);
}
