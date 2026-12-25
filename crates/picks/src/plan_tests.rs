#![allow(clippy::unwrap_used)]

use std::collections::BTreeMap;

use super::*;

fn channel(n: usize) -> Channel {
    Channel {
        id: ChannelId::new(format!("UCinvented{n:014}")).unwrap(),
        name: format!("Channel {n}"),
    }
}

fn video(channel: usize, n: usize) -> VideoId {
    VideoId::new(format!("v{channel:04}x{n:05}")).unwrap()
}

fn watched(of: usize, n: usize) -> Watched {
    Watched {
        id: video(of, n),
        title: format!("{of}/{n}"),
        channel: Some(channel(of)),
        here: true,
    }
}

fn day(n: i64) -> Day {
    Day::from_date(date(2026, 12, 24).checked_add(n.days()).unwrap())
}

/// The seeds of a night for somebody who follows and watched all this.
fn night(watched: &[Watched], followed: &[Channel], n: i64) -> Vec<Seed> {
    let turn = Turn::of(followed, FEEDS, day(n));
    let newest: Vec<_> = turn
        .channels
        .iter()
        .map(|channel| {
            let of: usize = channel.id.as_str()[10..].parse().unwrap();
            (
                channel.clone(),
                (900..915)
                    .map(|n| (video(of, n), format!("{of}/{n}")))
                    .collect(),
            )
        })
        .collect();
    seeds(watched, &newest, &turn, BESIDE, day(n))
}

#[test]
fn a_month_of_nights_uses_everything() {
    let followed: Vec<_> = (0..150).map(channel).collect();
    let history: Vec<_> = (0..880).map(|n| watched(200 + n, 1)).collect();
    let mut used = BTreeMap::new();
    for n in 0..28 {
        let seeds = night(&history, &followed, n);
        assert_eq!(seeds.len(), BESIDE);
        for seed in seeds {
            *used.entry(seed.source).or_insert(0) += 1;
        }
    }
    for channel in followed.iter().chain(
        history
            .iter()
            .filter_map(|watched| watched.channel.as_ref()),
    ) {
        assert!(
            used.contains_key(&Source::Channel(channel.id.clone())),
            "{} had no turn",
            channel.name
        );
    }
}

#[test]
fn what_he_watched_last_is_there_every_night() {
    let history: Vec<_> = (0..500).map(|n| watched(n, 1)).collect();
    for n in 0..5 {
        let seeds = night(&history, &[], n);
        assert!((0..LATEST).all(|place| seeds.iter().any(|seed| seed.video == video(place, 1))));
    }
}

#[test]
fn few_channels_give_several_videos_each() {
    let followed: Vec<_> = (0..8).map(channel).collect();
    let history: Vec<_> = (0..30).map(|n| watched(20 + n % 3, n)).collect();
    let seeds = night(&history, &followed, 0);
    let of = |n: usize| {
        seeds
            .iter()
            .filter(|seed| seed.source == Source::Channel(channel(n).id))
            .count()
    };
    assert!((0..8).all(|n| of(n) == DEEP) && (20..23).all(|n| of(n) == DEEP));
    assert_eq!(
        seeds
            .iter()
            .map(|seed| &seed.video)
            .collect::<BTreeSet<_>>()
            .len(),
        seeds.len()
    );
    // One of each before the second of any.
    let first: BTreeSet<_> = seeds[..11].iter().map(|seed| &seed.source).collect();
    assert_eq!(first.len(), 11);
}

#[test]
fn d44_one_channel_gives_as_many_videos_as_a_page_needs() {
    // Of fifteen in a feed all are asked about, and of a hundred in a list only some.
    for (videos, asked) in [(15, 15), (100, ENOUGH)] {
        let newest = vec![(
            channel(1),
            (0..videos).map(|n| (video(1, n), String::new())).collect(),
        )];
        let turn = Turn::of(&[channel(1)], FEEDS, day(0));
        let seeds = seeds(&[], &newest, &turn, BESIDE, day(0));
        assert_eq!(seeds.len(), asked);
        assert_eq!(seeds[0].video, video(1, 0), "the newest first");
    }
}

#[test]
fn a_followed_channel_is_asked_in_every_round_and_the_windows_touch() {
    let zone = TimeZone::fixed(jiff::tz::offset(-7));
    for count in [0, 1, 36, 300, 301, 700] {
        let followed: Vec<_> = (0..count).map(channel).collect();
        let mut last = BTreeMap::new();
        for n in 0..40 {
            let turn = Turn::of(&followed, FEEDS, day(n));
            assert!(turn.channels.len() <= FEEDS);
            assert_eq!(turn.days == 1, count <= FEEDS);
            let (from, to) = turn.window(day(n), &zone).unwrap();
            for channel in turn.channels {
                if let Some(before) = last.insert(channel.id, to) {
                    assert_eq!(before, from, "no gap and no overlap");
                }
            }
        }
        assert_eq!(last.len(), count);
    }
}

#[test]
fn following_somebody_new_moves_nobody_else() {
    let mut followed: Vec<_> = (0..100).map(channel).collect();
    let before = Turn::of(&followed, LISTS, day(0));
    followed.push(channel(500));
    let after = Turn::of(&followed, LISTS, day(0));
    assert_eq!(before.days, after.days);
    assert!(
        before
            .channels
            .iter()
            .all(|channel| after.channels.contains(channel))
    );
}
