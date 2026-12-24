//! Finished streams of followed channels, night after night. No network.
#![allow(clippy::unwrap_used)]

mod common;

use std::{collections::BTreeSet, sync::Arc};

use common::{
    Counts, Goes, LATE_STARTERS, Shelf, Stream, channel, is_stream, minutes, morning, night,
    number, parts, stream, streams_of, video, youtube,
};
use jiff::{SignedDuration, Timestamp, ZonedDateTime};
use trochlea_core::{DailySet, VideoId};
use trochlea_picks::{NewPage, Night, Tonight, choose, look_for_new, new_page};
use trochlea_youtube::Clock;

/// Nights one after the other, as the app runs them: each one gets the New page of the one before.
struct Nights {
    shelf: Shelf,
    page: NewPage,
}

/// What one of them did.
struct One {
    now: ZonedDateTime,
    set: DailySet,
    page: NewPage,
    asked: Arc<Counts>,
    minutes: i64,
    /// When it was done. A stream can be over while the night still asks others.
    end: Timestamp,
}

impl Nights {
    fn of(shelf: Shelf) -> Self {
        Self {
            shelf: Shelf {
                endless: true,
                ..shelf
            },
            page: NewPage::default(),
        }
    }

    fn next(&mut self, date: i8) -> One {
        self.goes(date, Goes::Well)
    }

    fn goes(&mut self, date: i8, goes: Goes) -> One {
        let folder = tempfile::tempdir().unwrap();
        let now = morning(date);
        let (youtube, asked, clock) = youtube(&now, goes, folder.path());
        let night = Night {
            before: std::mem::take(&mut self.page),
            ..night(now.clone())
        };
        let found = look_for_new(&night, &self.shelf, &youtube, folder.path()).unwrap();
        self.page = new_page(&night.before, &found, &self.shelf, now.timestamp()).unwrap();
        let set = choose(&night, &self.shelf, &youtube, folder.path()).unwrap();
        One {
            minutes: minutes(&clock, &now),
            end: clock.now(),
            page: self.page.clone(),
            now,
            set,
            asked,
        }
    }
}

impl One {
    /// The streams that the day offers.
    fn offered(&self) -> BTreeSet<VideoId> {
        let picks = self.set.twelve.iter().chain(&self.set.more);
        let ids = picks.map(|pick| pick.video.id.clone());
        ids.filter(is_stream).collect()
    }

    fn on_page(&self) -> BTreeSet<VideoId> {
        let ids = self.page.cards.iter().map(|card| card.video.id.clone());
        ids.filter(is_stream).collect()
    }

    /// The streams of these channels that were over in so many hours before the day began.
    fn over(&self, channels: impl Iterator<Item = usize>, hours: i64) -> BTreeSet<VideoId> {
        // At ten past four, that was ten minutes ago.
        let morning = self.now.timestamp() - SignedDuration::from_mins(10);
        let since = morning - SignedDuration::from_hours(hours);
        let mut over = BTreeSet::new();
        for of in channels {
            for (n, stream) in streams_of(of, morning) {
                if matches!(stream, Stream::Over(at) if since <= at && at < morning) {
                    over.insert(video(of, n));
                }
            }
        }
        over
    }

    /// Nothing that runs or is still to come, neither among the picks nor on the New page.
    fn has_only_what_is_over(&self) {
        for id in self.on_page().union(&self.offered()) {
            let (of, n) = parts(id.as_str());
            let state = stream(of, n, self.end);
            assert!(
                matches!(state, Some(Stream::Over(_))),
                "{id:?} is {state:?}"
            );
        }
    }
}

#[test]
fn d30_every_finished_stream_has_its_chance_the_morning_after_it_is_over() {
    // 300 channels, of which 60 stream, and 60 channels, of which 12 stream.
    for channels in [100..400, 100..160] {
        let all = u32::try_from(channels.len()).unwrap();
        let mut nights = Nights::of(Shelf::of(channels.clone(), []));
        let first = nights.next(12);
        first.has_only_what_is_over();
        let asked = (first.asked.feeds(), first.asked.signals());
        assert_eq!(asked, (all, all), "the first night knows nobody");
        // It has more lists to ask than fit. The rest has its chance on the second morning.
        let mut offered = first.offered();
        offered.extend(nights.next(13).offered());
        assert!(offered.is_superset(&first.over(channels.clone(), 24)));

        let mut cost = vec![(first.asked.signals(), first.asked.others(), first.minutes)];
        for date in 14..28 {
            let one = nights.next(date);
            one.has_only_what_is_over();
            let yesterday = one.over(channels.clone(), 24);
            assert_eq!(one.offered(), yesterday, "{all} channels on the {date}th");
            // The New page has every one of the last 14 days (D43).
            let fortnight = one.over(channels.clone(), 14 * 24 - 1);
            assert!(
                one.on_page().is_superset(&fortnight),
                "{all} channels on the {date}th"
            );
            assert!(one.asked.others() < 150 && one.asked.feeds() == all);
            cost.push((one.asked.signals(), one.asked.others(), one.minutes));
        }
        // 60 that stream, and a seventh of the others: 34. Or 12, and a seventh of 48.
        let (signals, minutes) = if all == 300 { (110, 19) } else { (30, 9) };
        let usual = &cost[1..];
        let fits = usual
            .iter()
            .all(|night| night.0 < signals && night.2 < minutes);
        assert!(
            fits,
            "{all} channels, each night as (feeds of streams, others, minutes of gaps): {cost:?}"
        );
    }
}

#[test]
fn a_channel_that_streams_for_the_first_time_is_found_within_a_week() {
    let mut nights = Nights::of(Shelf::of(LATE_STARTERS, []));
    let (mut found, mut asked, mut over) = (BTreeSet::new(), Vec::new(), BTreeSet::new());
    for date in 14..28 {
        let one = nights.next(date);
        one.has_only_what_is_over();
        asked.push(one.asked.signals());
        for id in one.offered() {
            assert!(found.insert(id), "one chance, also after a week");
        }
        over = one.over(LATE_STARTERS, 24 * 10);
    }
    // Until its first stream, a channel is asked once a week. Then every stream since the last time has its chance.
    assert_eq!(found, over, "all since the 18th");
    assert_eq!(asked[0], 14, "the first night asks all");
    let quiet: u32 = asked[1..4].iter().sum();
    assert!(quiet <= 12, "then a few each night: {asked:?}");
}

#[test]
fn a_night_without_feeds_loses_nothing_on_the_new_page() {
    let mut nights = Nights::of(Shelf::of(100..160, []));
    for date in 12..16 {
        nights.next(date);
    }
    let down = nights.goes(16, Goes::FeedsDown);
    down.has_only_what_is_over();
    assert_eq!(down.asked.signals(), 0);
    // The next night sees what that one did not.
    let after = nights.next(17);
    after.has_only_what_is_over();
    assert!(after.on_page().is_superset(&after.over(100..160, 13 * 24)));
    assert!(after.offered().is_superset(&after.over(100..160, 24)));
}

#[test]
fn d53_nothing_is_kept_about_the_streams_of_a_channel_that_he_left() {
    let mut nights = Nights::of(Shelf::of(100..130, []));
    let page = nights.next(14).page;
    let kept = |page: &NewPage, of: usize| {
        let text = serde_json::to_string(page).unwrap();
        text.contains(channel(of).id.as_str())
    };
    // One that streams all the time, and one that never does.
    assert!(kept(&page, 100) && kept(&page, 101));
    let followed = &mut nights.shelf.followed;
    followed.retain(|channel| number(&channel.id) > 101);
    let now = morning(14).timestamp();
    let later = new_page(&page, &Tonight::default(), &nights.shelf, now).unwrap();
    assert!(!kept(&later, 100) && !kept(&later, 101));
    assert!(
        kept(&later, 103) && later.cards.len() < page.cards.len(),
        "the others stay as they were"
    );
}
