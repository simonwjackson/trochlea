//! Whole nights against an invented YouTube. No network.
#![allow(clippy::unwrap_used, clippy::panic)]

mod common;

use std::{
    collections::{BTreeMap, BTreeSet},
    ops::Range,
    path::Path,
};

use common::{
    EVERYWHERE, Goes, STREAMS_FROM, Shelf, Special, at, channel, morning, night, number, parts,
    published, special, video, youtube,
};
use jiff::ZonedDateTime;
use trochlea_core::{DailySet, Named, Pick, Playable, Reason, Trouble, VideoId};
use trochlea_picks::{Watched, choose, look_for_new, more_like_this, new_page};
use trochlea_youtube::{Clock, HandClock};

fn day(shelf: &Shelf, now: ZonedDateTime, goes: Goes, folder: &Path) -> Result<DailySet, Trouble> {
    let (youtube, ..) = youtube(&now, goes, folder);
    choose(&night(now), shelf, &youtube, folder)
}

fn a_day(shelf: &Shelf, now: ZonedDateTime) -> DailySet {
    day(shelf, now, Goes::Well, tempfile::tempdir().unwrap().path()).unwrap()
}

fn plays(id: &VideoId) -> bool {
    !matches!(special(id.as_str()), Special::Gone | Special::Live)
}

/// Streams have a test of their own: their age is rounded.
fn is_stream(id: &VideoId) -> bool {
    parts(id.as_str()).1 >= STREAMS_FROM
}

fn is_followed(shelf: &Shelf, pick: &Pick) -> bool {
    shelf
        .followed
        .iter()
        .any(|channel| channel.id == pick.video.channel.id)
}

#[test]
fn d11_twelve_videos_of_twelve_channels_and_at_least_four_he_does_not_follow() {
    for shelf in [
        Shelf::usual(),
        Shelf::of(0..200, (0..60).map(|n| (n * 3, 30))),
    ] {
        for date in 21..28 {
            let set = a_day(&shelf, morning(date));
            assert_eq!(set.twelve.len(), 12);
            let channels: BTreeSet<_> = set
                .twelve
                .iter()
                .map(|pick| pick.video.channel.id.clone())
                .collect();
            assert_eq!(channels.len(), 12, "one video for each channel");
            let unknown = set
                .twelve
                .iter()
                .filter(|pick| !is_followed(&shelf, pick))
                .count();
            assert!(unknown >= 4, "{unknown} on the {date}th");
        }
    }
}

#[test]
fn d11_followed_channels_compete_and_get_no_sure_place() {
    let shelf = Shelf::of(0..200, (0..60).map(|n| (n * 3, 30)));
    let new = |date| {
        let followed = a_day(&shelf, morning(date))
            .twelve
            .into_iter()
            .filter(|pick| is_followed(&shelf, pick));
        followed
            .inspect(|pick| assert_eq!(pick.reason, Reason::NewFromFollowed))
            .count()
    };
    let days: Vec<usize> = (21..28).map(new).collect();
    assert!(days.iter().all(|count| (1..=8).contains(count)), "{days:?}");
}

#[test]
fn the_same_day_gives_the_same_set_at_any_hour() {
    let shelf = Shelf {
        endless: true,
        ..Shelf::usual()
    };
    let set = a_day(&shelf, morning(24));
    assert_eq!(a_day(&shelf, morning(24)), set);
    assert_ne!(a_day(&shelf, morning(25)).twelve, set.twelve);
}

#[test]
fn a_killed_night_goes_on_where_it_stopped_and_asks_nothing_twice() {
    let shelf = Shelf {
        endless: true,
        ..Shelf::usual()
    };
    let whole = tempfile::tempdir().unwrap();
    let now = morning(24);
    let (quiet, asked, _) = youtube(&now, Goes::Well, whole.path());
    let set = choose(&night(now.clone()), &shelf, &quiet, whole.path()).unwrap();
    let all = asked.all();
    for stop in (0..all).step_by(5) {
        let folder = tempfile::tempdir().unwrap();
        let (broken, before, _) = youtube(&now, Goes::OfflineAfter(stop), folder.path());
        assert_eq!(
            choose(&night(now.clone()), &shelf, &broken, folder.path()).unwrap_err(),
            Trouble::Offline
        );
        let (again, after, _) = youtube(&now, Goes::Well, folder.path());
        assert_eq!(
            choose(&night(now.clone()), &shelf, &again, folder.path()).unwrap(),
            set,
            "stopped after {stop}"
        );
        let sent = before.all() - 1 + after.all();
        // The request that failed counts for the second start. A search whose second half was missing is asked again.
        assert!(sent <= all + 1, "{sent} instead of {all}");
    }
}

/// How many minutes the gaps of a night take. The answers come on top: about 0.2 s for a feed, and 0.5 s for others.
fn minutes(clock: &HandClock, now: &ZonedDateTime) -> i64 {
    Clock::now(clock).duration_since(now.timestamp()).as_mins()
}

#[test]
fn a_night_sends_fewer_than_150_requests_beside_the_feeds() {
    let huge = Shelf::of(0..400, (0..4000).map(|n| (n % 1100, 10 + n / 1100)));
    let cases = [
        (&huge, Goes::Well),
        (&huge, Goes::FeedsDown),
        (&huge, Goes::SomeFeedsFail),
        (&Shelf::usual(), Goes::Well),
    ];
    for (shelf, goes) in cases {
        for date in [24, 25, 26] {
            let folder = tempfile::tempdir().unwrap();
            let now = morning(date);
            let (youtube, asked, clock) = youtube(&now, goes, folder.path());
            let set = choose(&night(now.clone()), shelf, &youtube, folder.path()).unwrap();
            assert!(asked.others() < 150 && asked.feeds() <= 300, "{asked:?}");
            assert_eq!(set.twelve.len(), 12);
            assert!(minutes(&clock, &now) < 16);
        }
    }
}

#[test]
fn d30_a_video_of_an_unknown_channel_has_one_day_of_the_week() {
    let shelf = Shelf {
        endless: true,
        ..Shelf::usual()
    };
    let mut seen = BTreeMap::new();
    for date in 14..28 {
        let set = a_day(&shelf, morning(date));
        for pick in set
            .twelve
            .iter()
            .chain(&set.more)
            .filter(|pick| !is_followed(&shelf, pick))
        {
            assert!(set.day.may_offer(&pick.video.id));
            let first = *seen.entry(pick.video.id.clone()).or_insert(date);
            assert_eq!((date - first) % 7, 0, "never twice in a week");
        }
    }
}

#[test]
fn d30_a_new_video_of_a_followed_channel_has_one_chance_on_the_morning_after() {
    let shelf = Shelf {
        endless: true,
        ..Shelf::usual()
    };
    let mut offered = BTreeSet::new();
    for date in 10..28 {
        // At any hour of the day, the same morning counts.
        let now = at(date, [4, 9, 23][usize::try_from(date).unwrap() % 3]);
        let (from, to) = (at(date - 1, 4).timestamp(), at(date, 4).timestamp());
        let set = a_day(&shelf, now);
        for pick in set
            .twelve
            .iter()
            .chain(&set.more)
            .filter(|pick| is_followed(&shelf, pick) && !is_stream(&pick.video.id))
        {
            assert!(offered.insert(pick.video.id.clone()), "offered twice");
            let (of, n) = parts(pick.video.id.as_str());
            let came_out = published(of, n);
            let ten_minutes = jiff::SignedDuration::from_mins(10);
            assert!(
                from - ten_minutes <= came_out && came_out < to,
                "{came_out} on the {date}th"
            );
        }
    }
    // Endless mode shows the rest of the day, so everything new of these days had its chance, except what does not
    // play and what he had watched.
    let expected: BTreeSet<_> = shelf
        .followed
        .iter()
        .flat_map(|channel| (0..200).map(|n| (number(&channel.id), n)))
        .filter(|(of, n)| {
            let moment = published(*of, *n);
            let minutes = jiff::SignedDuration::from_mins(10);
            at(9, 4).timestamp() - minutes <= moment && moment < at(27, 4).timestamp() - minutes
        })
        .map(|(of, n)| video(of, n))
        .collect();
    let missing: Vec<_> = expected
        .difference(&offered)
        .filter(|id| plays(id) && shelf.watched.iter().all(|watched| watched.id != **id))
        .collect();
    assert!(missing.is_empty(), "{missing:?}");
}

/// The videos of these channels that came out since yesterday morning, and play.
fn since_yesterday(channels: Range<usize>, date: i8) -> BTreeSet<VideoId> {
    let morning = at(date - 1, 4).timestamp()..at(date, 4).timestamp();
    // At ten past four, the day began ten minutes ago.
    let minutes = jiff::SignedDuration::from_mins(10);
    let numbers = channels.flat_map(|of| (0..200).map(move |n| (of, n)));
    let new = numbers.filter(|(of, n)| morning.contains(&(published(*of, *n) + minutes)));
    new.map(|(of, n)| video(of, n)).filter(plays).collect()
}

/// What a day offers of followed channels, without streams.
fn offered(shelf: &Shelf, set: &DailySet) -> BTreeSet<VideoId> {
    let followed = set
        .twelve
        .iter()
        .chain(&set.more)
        .filter(|pick| is_followed(shelf, pick));
    let ids = followed.map(|pick| pick.video.id.clone());
    // Nobody looks at the pages of endless mode, so some of them do not play.
    ids.filter(|id| !is_stream(id) && plays(id)).collect()
}

#[test]
fn d30_with_300_followed_channels_every_new_video_has_its_chance_the_next_morning() {
    let shelf = Shelf {
        endless: true,
        ..Shelf::of(100..400, [])
    };
    for date in 14..28 {
        let folder = tempfile::tempdir().unwrap();
        let now = morning(date);
        let (youtube, asked, clock) = youtube(&now, Goes::Well, folder.path());
        let set = choose(&night(now.clone()), &shelf, &youtube, folder.path()).unwrap();
        // Endless mode shows the whole day: all of yesterday, nothing older, and nothing newer.
        assert_eq!(
            offered(&shelf, &set),
            since_yesterday(100..400, date),
            "on the {date}th"
        );
        assert_eq!(asked.feeds(), 300, "one request for each channel");
        assert!((90..150).contains(&asked.others()), "{asked:?}");
        let minutes = minutes(&clock, &now);
        assert!((13..=15).contains(&minutes), "{minutes} minutes of gaps");
        let unknown = set.twelve.iter().filter(|pick| !is_followed(&shelf, pick));
        assert!(unknown.count() >= 4 && set.twelve.len() == 12);
    }
}

#[test]
fn d30_when_a_few_feeds_fail_the_lists_stand_in_for_them() {
    // 30 of 300 channels get no answer, never three one after the other.
    let shelf = Shelf {
        endless: true,
        ..Shelf::of(100..400, [])
    };
    let folder = tempfile::tempdir().unwrap();
    let now = morning(24);
    let (youtube, asked, _) = youtube(&now, Goes::SomeFeedsFail, folder.path());
    let set = choose(&night(now), &shelf, &youtube, folder.path()).unwrap();
    assert_eq!(asked.feeds(), 300, "the others are asked all the same");
    // A list has a rounded age. Those that nobody looked at are right within an hour.
    let (offered, expected) = (offered(&shelf, &set), since_yesterday(100..400, 24));
    let by_feed = |id: &&VideoId| parts(id.as_str()).0 % 10 != 3;
    assert_eq!(
        offered.iter().filter(by_feed).collect::<Vec<_>>(),
        expected.iter().filter(by_feed).collect::<Vec<_>>()
    );
    let wrong = offered.symmetric_difference(&expected).count();
    assert!(wrong <= 1, "{wrong}");
}

#[test]
fn when_the_feeds_are_down_the_lists_come_in_turns_within_the_usual_limit() {
    let shelf = Shelf::of(100..400, []);
    for (goes, tries) in [
        (Goes::FeedsDown, 3),
        (Goes::FeedsDownAfter(100), 103),
        (Goes::FeedsMoved, 300),
    ] {
        let mut had_a_turn = BTreeSet::new();
        for date in 14..28 {
            let folder = tempfile::tempdir().unwrap();
            let now = morning(date);
            let (youtube, asked, _) = youtube(&now, goes, folder.path());
            let new = look_for_new(&night(now.clone()), &shelf, &youtube, folder.path()).unwrap();
            assert_eq!(
                asked.feeds(),
                tries,
                "after three failures nobody asks further: {goes:?}"
            );
            // The version, up to 36 lists, and up to 8 for streams.
            assert!((10..=45).contains(&asked.others()), "{asked:?}");
            had_a_turn.extend(new.into_iter().map(|asked| asked.channel));
            let set = choose(&night(now), &shelf, &youtube, folder.path()).unwrap();
            assert!(set.twelve.len() == 12 && asked.others() < 150);
        }
        assert_eq!(
            had_a_turn.len(),
            300,
            "in two weeks everybody had a turn: {goes:?}"
        );
    }
}

#[test]
fn d30_a_finished_stream_of_a_followed_channel_has_its_chance_too() {
    // Forty channels with streams are asked for them in several rounds, and then for everything since.
    let shelf = Shelf {
        endless: true,
        ..Shelf::of((100..260).step_by(4), [])
    };
    let (mut offered, mut on_the_page) = (BTreeSet::new(), BTreeSet::new());
    for date in 4..28 {
        let set = a_day(&shelf, morning(date));
        for pick in set.twelve.iter().filter(|pick| is_stream(&pick.video.id)) {
            assert!(
                on_the_page.insert(pick.video.id.clone()),
                "twice on the page"
            );
            assert!(pick.video.was_live && pick.reason == Reason::NewFromFollowed);
        }
        offered.extend(
            set.twelve
                .into_iter()
                .chain(set.more)
                .map(|pick| pick.video.id),
        );
    }
    let had_to_come = at(12, 4).timestamp()..at(18, 3).timestamp();
    let missing: Vec<_> = (100..260)
        .step_by(4)
        .flat_map(|of| (STREAMS_FROM..STREAMS_FROM + 40).map(move |n| (of, n)))
        .filter(|(of, n)| had_to_come.contains(&published(*of, *n)))
        .map(|(of, n)| video(of, n))
        .filter(|id| !offered.contains(id))
        .collect();
    assert!(!on_the_page.is_empty() && missing.is_empty(), "{missing:?}");
}

#[test]
fn d15_unknown_channels_bring_no_streams_no_short_videos_and_no_foreign_scripts() {
    let shelf = Shelf {
        endless: true,
        ..Shelf::usual()
    };
    for date in 21..28 {
        let set = a_day(&shelf, morning(date));
        for pick in set
            .twelve
            .iter()
            .chain(&set.more)
            .filter(|pick| !is_followed(&shelf, pick))
        {
            let special = special(pick.video.id.as_str());
            assert!(
                !matches!(
                    special,
                    Special::Live | Special::Streamed | Special::Short | Special::Foreign
                ),
                "{special:?}"
            );
        }
    }
}

#[test]
fn d15_every_pick_says_why() {
    let shelf = Shelf::usual();
    let titles: Vec<_> = shelf
        .watched
        .iter()
        .map(|watched| (watched.id.clone(), watched.title.clone()))
        .collect();
    let names: Vec<_> = shelf
        .followed
        .iter()
        .map(|channel| channel.name.clone())
        .collect();
    for pick in a_day(&shelf, morning(24)).twelve {
        match &pick.reason {
            Reason::NewFromFollowed => assert!(is_followed(&shelf, &pick)),
            Reason::BesideFollowed { channels } => {
                assert!(!channels.is_empty() && channels.iter().all(|name| names.contains(name)));
            }
            Reason::BesideWatched { videos } => {
                let place = |named: &Named| {
                    let known = |(id, title): &(_, _)| *id == named.id && *title == named.title;
                    titles.iter().position(known).unwrap()
                };
                let places: Vec<_> = videos.iter().map(place).collect();
                assert!(!places.is_empty() && places.is_sorted(), "the latest first");
            }
        }
    }
}

#[test]
fn d16_watched_refused_and_swiped_videos_are_never_offered() {
    let before = Shelf {
        endless: true,
        ..Shelf::usual()
    };
    let set = a_day(&before, morning(24));
    let unknown: Vec<_> = set
        .twelve
        .iter()
        .filter(|pick| !is_followed(&before, pick))
        .collect();
    let mut after = before.clone();
    after.swiped.insert(unknown[0].video.id.clone());
    after.refused_videos.insert(unknown[1].video.id.clone());
    after
        .refused_channels
        .insert(unknown[2].video.channel.id.clone());
    let later = a_day(&after, morning(24));
    for pick in later.twelve.iter().chain(&later.more) {
        assert!(
            !after.swiped.contains(&pick.video.id)
                && !after.refused_videos.contains(&pick.video.id)
        );
        assert!(!after.refused_channels.contains(&pick.video.channel.id));
        assert!(
            after
                .watched
                .iter()
                .all(|watched| watched.id != pick.video.id)
        );
    }
}

#[test]
fn d49_a_video_that_needs_an_account_stays_and_one_that_is_gone_leaves() {
    let shelf = Shelf::usual();
    let mut browser = 0;
    for date in 7..28 {
        for pick in a_day(&shelf, morning(date)).twelve {
            let expected = match special(pick.video.id.as_str()) {
                Special::Gone | Special::Live => panic!("it cannot play"),
                Special::AgeRestricted => Playable::OnlyInBrowser,
                _ => Playable::Yes,
            };
            browser += usize::from(expected == Playable::OnlyInBrowser);
            assert_eq!(pick.playable, expected);
            assert!(
                pick.video.seconds.is_some() && pick.video.published.is_some(),
                "its page was read"
            );
        }
    }
    assert!(browser > 0);
}

#[test]
fn d13_endless_mode_goes_on_after_the_same_twelve() {
    let (ends, goes_on) = (
        Shelf::usual(),
        Shelf {
            endless: true,
            ..Shelf::usual()
        },
    );
    let (short, long) = (a_day(&ends, morning(24)), a_day(&goes_on, morning(24)));
    assert_eq!((short.twelve, short.more.len()), (long.twelve.clone(), 0));
    assert!(long.more.len() > 20, "{}", long.more.len());
    let all: Vec<_> = long
        .twelve
        .iter()
        .chain(&long.more)
        .map(|pick| &pick.video.id)
        .collect();
    assert_eq!(
        all.iter().collect::<BTreeSet<_>>().len(),
        all.len(),
        "nothing twice"
    );
}

#[test]
fn channels_that_stand_beside_everything_are_no_discovery() {
    let shelf = Shelf::usual();
    for date in 21..28 {
        for pick in a_day(&shelf, morning(date)).twelve {
            assert!(!EVERYWHERE.contains(&parts(pick.video.id.as_str()).0));
        }
    }
}

#[test]
fn after_a_refusal_half_way_the_set_is_made_of_what_there_is() {
    let shelf = Shelf::usual();
    for after in [30, 45, 80] {
        let folder = tempfile::tempdir().unwrap();
        let now = morning(24);
        let (youtube, asked, _) = youtube(&now, Goes::RefusedAfter(after), folder.path());
        let set = choose(&night(now), &shelf, &youtube, folder.path()).unwrap();
        assert!(!set.twelve.is_empty());
        // One request for each kind that was tried after the refusal, and none after that.
        assert!(asked.all() <= after + 3, "it goes on asking");
    }
}

#[test]
fn without_anything_the_trouble_has_its_name() {
    let folder = || tempfile::tempdir().unwrap();
    let refused = day(
        &Shelf::usual(),
        morning(24),
        Goes::RefusedAfter(0),
        folder().path(),
    )
    .unwrap_err();
    assert!(matches!(refused, Trouble::Refused { .. }), "{refused:?}");
    let changed = day(&Shelf::usual(), morning(24), Goes::Changed, folder().path()).unwrap_err();
    assert!(
        matches!(changed, Trouble::Changed { .. }),
        "yesterday's page is better than a wrong one: {changed:?}"
    );
    let offline = day(
        &Shelf::usual(),
        morning(24),
        Goes::OfflineAfter(0),
        folder().path(),
    )
    .unwrap_err();
    assert_eq!(offline, Trouble::Offline);
}

#[test]
fn d44_nobody_followed_and_nothing_watched_gives_no_page() {
    let folder = tempfile::tempdir().unwrap();
    assert_eq!(
        day(&Shelf::default(), morning(24), Goes::Well, folder.path()).unwrap_err(),
        Trouble::NotFound
    );
}

#[test]
fn d53_an_export_makes_no_channel_stronger_than_one_video_watched_here() {
    let export = |times: usize| {
        let mut shelf = Shelf::usual();
        let of_export = |n| Watched {
            id: video(61, n),
            title: "From the export".to_owned(),
            channel: Some(channel(61)),
            here: false,
        };
        shelf.watched.extend((0..times).map(of_export));
        shelf
    };
    assert_eq!(a_day(&export(1), morning(24)).twelve.len(), 12);
    let places = |shelf: &Shelf| {
        let set = a_day(shelf, morning(24));
        set.twelve
            .iter()
            .map(|pick| pick.video.channel.name.clone())
            .collect::<BTreeSet<_>>()
    };
    // More seeds find more, but the followed channel itself does not rise.
    let has = |places: &BTreeSet<String>| places.contains("Channel 61");
    assert_eq!(has(&places(&export(1))), has(&places(&export(30))));
}

#[test]
fn d54_more_like_this_has_at_most_twelve_and_no_day_of_the_week() {
    let folder = tempfile::tempdir().unwrap();
    let now = morning(24);
    let (youtube, ..) = youtube(&now, Goes::Well, folder.path());
    let (shelf, night) = (Shelf::usual(), night(now));
    let more = more_like_this(&video(12, 5), &night.reads, &shelf, &youtube).unwrap();
    assert!((5..=12).contains(&more.len()), "{}", more.len());
    let channels: BTreeSet<_> = more.iter().map(|video| &video.channel.id).collect();
    assert_eq!(channels.len(), more.len());
    assert!(more.iter().any(|video| !night.day.may_offer(&video.id)));
}

#[test]
fn d43_d52_the_new_page_has_fourteen_days_newest_first() {
    let folder = tempfile::tempdir().unwrap();
    let now = morning(24);
    let (youtube, asked, _) = youtube(&now, Goes::Well, folder.path());
    let mut shelf = Shelf::usual();
    let tonight = look_for_new(&night(now.clone()), &shelf, &youtube, folder.path()).unwrap();
    let page = new_page(&[], &tonight, &shelf, now.timestamp()).unwrap();
    let latest = page.iter().map(|card| card.came_out.unwrap().latest);
    assert!(latest.rev().is_sorted(), "the newest first");
    // Exactly those of the last 14 days. A stream has a rounded age, so one can stay a day longer.
    let fortnight = jiff::SignedDuration::from_hours(14 * 24);
    let is_new = |moment| now.timestamp() - fortnight <= moment && moment <= now.timestamp();
    let on_page = |id: VideoId| page.iter().any(|card| card.video.id == id);
    for of in shelf.followed.iter().map(|channel| number(&channel.id)) {
        for n in 0..200 {
            assert_eq!(on_page(video(of, n)), is_new(published(of, n)), "{of}/{n}");
        }
        let ended = |n: &usize| of.is_multiple_of(4) && is_new(published(of, *n));
        for n in (STREAMS_FROM..STREAMS_FROM + 40).filter(ended) {
            assert!(on_page(video(of, n)), "stream {of}/{n}");
        }
    }

    // The picks ask these channels again for nothing.
    let before = asked.all();
    let (other, others, _) = common::youtube(&now, Goes::Well, folder.path());
    choose(&night(now.clone()), &shelf, &other, folder.path()).unwrap();
    assert!(before >= 8 && others.all() <= 149 - before);

    // Swiped away, watched, or its channel no longer followed (D53): gone at once.
    shelf.swiped.insert(page[0].video.id.clone());
    let left = shelf.followed.remove(0);
    let later = new_page(&page, &[], &shelf, now.timestamp()).unwrap();
    assert!(
        later
            .iter()
            .all(|card| card.video.id != page[0].video.id && card.video.channel.id != left.id)
    );
    assert!(
        !later.is_empty(),
        "yesterday's page fills in for channels that were not asked"
    );
}

#[test]
fn when_the_feeds_are_down_the_exact_time_still_decides() {
    let shelf = Shelf {
        endless: false,
        ..Shelf::usual()
    };
    for date in 21..28 {
        let folder = tempfile::tempdir().unwrap();
        let set = day(&shelf, morning(date), Goes::FeedsDown, folder.path()).unwrap();
        let normal = a_day(&shelf, morning(date));
        let followed = |set: &DailySet| -> BTreeSet<_> {
            set.twelve
                .iter()
                .filter(|pick| is_followed(&shelf, pick))
                .map(|pick| pick.video.id.clone())
                .collect()
        };
        for id in followed(&set) {
            let (of, n) = parts(id.as_str());
            let span = at(date - 1, 4).timestamp()..at(date, 4).timestamp();
            let minutes = jiff::SignedDuration::from_mins(10);
            assert!(
                span.contains(&published(of, n)) || span.contains(&(published(of, n) + minutes))
            );
        }
        assert!(!followed(&normal).is_empty() || followed(&set).is_empty());
    }
}
