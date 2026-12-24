#![allow(clippy::unwrap_used)]

use trochlea_core::{Channel, ChannelId, Playable, Reason, Video, VideoId};

use super::*;
use crate::votes::Background;

fn id(n: usize) -> ChannelId {
    ChannelId::new(format!("UCinvented{n:014}")).unwrap()
}

fn group(n: usize, standing: Standing, sources: &[usize], videos: usize) -> Group {
    let offer = |k: usize| Offer {
        video: Video {
            id: VideoId::new(format!("v{n:04}x{k:05}")).unwrap(),
            title: String::new(),
            channel: Channel {
                id: id(n),
                name: String::new(),
            },
            seconds: Some(600),
            published: None,
            was_live: false,
        },
        playable: Playable::Unknown,
        reason: Reason::NewFromFollowed,
        beside: 1,
        unsure: false,
    };
    let sources = sources.iter().map(|n| Source::Channel(id(*n))).collect();
    Group {
        channel: id(n),
        standing,
        sources,
        offers: (0..videos).map(offer).collect(),
    }
}

const UNKNOWN: Standing = Standing::Unknown(Background { there: 0, of: 8 });

/// Every source of these groups has six videos tonight.
fn ranking(groups: Vec<Group>) -> Ranking {
    let sources = groups.iter().flat_map(|group| group.sources.clone());
    let sources = sources.map(|source| (source, 6)).collect();
    Ranking::new(groups, sources)
}

/// The channels in the order in which they come, one for each.
fn order(groups: Vec<Group>) -> Vec<usize> {
    let mut ranking = ranking(groups);
    let mut order = Vec::new();
    while let Some(strongest) = ranking.strongest(false) {
        order.push(
            strongest.offer.video.channel.id.as_str()[10..]
                .parse()
                .unwrap(),
        );
        ranking.take(strongest.place);
    }
    order
}

#[test]
fn more_of_his_channels_leading_there_make_a_channel_stronger() {
    assert_eq!(
        order(vec![
            group(1, UNKNOWN, &[90], 1),
            group(2, UNKNOWN, &[90, 91, 92], 1),
            group(3, UNKNOWN, &[90, 91], 1)
        ])[0],
        2
    );
}

#[test]
fn one_subject_does_not_take_the_whole_page() {
    // Three channels of one subject lead to 1, 2 and 3. Channel 93 leads only to 4, and has its turn before the third.
    let same = |n| group(n, UNKNOWN, &[90, 91, 92], 1);
    let order = order(vec![
        same(1),
        same(2),
        same(3),
        group(4, UNKNOWN, &[93, 94], 1),
    ]);
    assert_eq!(order.iter().position(|n| *n == 4), Some(1), "{order:?}");
}

#[test]
fn what_stands_beside_everything_loses() {
    // Beside all unrelated videos: every vote of his channels is one that anybody would give.
    let everywhere = Standing::Unknown(Background { there: 8, of: 8 });
    let groups = vec![
        group(1, everywhere, &[90, 91, 92, 93], 1),
        group(2, UNKNOWN, &[95], 1),
    ];
    assert_eq!(order(groups), [2, 1]);
}

#[test]
fn chance_grows_with_what_the_night_asks_and_shrinks_with_the_votes() {
    let votes = |there: u32, sources: usize, videos: usize, worth: i64| {
        Background { there, of: 8 }.by_chance(vec![(videos, worth); sources].into_iter()) / VOTE
    };
    // The pick test: eight channels with six videos each. Beside one, two or four of eight unrelated videos.
    let test = [
        votes(1, 8, 6, VOTE),
        votes(2, 8, 6, VOTE),
        votes(4, 8, 6, VOTE),
    ];
    assert_eq!(test, [4, 6, 7]);
    // Forty channels with one video each: a flat two votes would be nothing here.
    let many = [
        votes(0, 40, 1, VOTE),
        votes(1, 40, 1, VOTE),
        votes(8, 40, 1, VOTE),
    ];
    assert_eq!(many, [0, 5, 40]);
    // When every vote counts half, so does chance. Otherwise nothing with a background would come after the first ones.
    assert_eq!(votes(8, 40, 1, VOTE / 2), 20);
    assert_eq!(
        Background { there: 0, of: 0 }.by_chance([(1, VOTE)].into_iter()),
        0
    );
}

#[test]
fn d11_following_is_a_head_start_and_no_sure_place() {
    let followed = |watched| Standing::Followed { watched };
    assert_eq!(
        order(vec![
            group(1, followed(0), &[], 1),
            group(2, UNKNOWN, &[90], 1)
        ]),
        [1, 2]
    );
    assert_eq!(
        order(vec![
            group(1, followed(0), &[], 1),
            group(2, UNKNOWN, &[90, 91], 1)
        ]),
        [2, 1]
    );
    assert_eq!(
        order(vec![
            group(1, followed(1), &[], 1),
            group(2, UNKNOWN, &[90, 91], 1)
        ]),
        [1, 2]
    );
    // Its own videos stand beside each other. That is no vote.
    assert_eq!(
        order(vec![
            group(1, followed(0), &[1], 1),
            group(2, UNKNOWN, &[90, 91], 1)
        ]),
        [2, 1]
    );
}

#[test]
fn a_channel_has_one_place_until_all_had_theirs() {
    let mut ranking = ranking(vec![
        group(1, UNKNOWN, &[90, 91], 3),
        group(2, UNKNOWN, &[92], 1),
    ]);
    let mut order = Vec::new();
    while ranking.again() {
        while let Some(strongest) = ranking.strongest(false) {
            order.push(strongest.offer.video.id.as_str().to_owned());
            ranking.take(strongest.place);
        }
    }
    assert_eq!(
        order,
        ["v0001x00000", "v0002x00000", "v0001x00001", "v0001x00002"]
    );
}

#[test]
fn a_video_that_does_not_play_gives_its_place_to_the_next_one() {
    let mut ranking = ranking(vec![group(1, UNKNOWN, &[90], 2)]);
    for expected in ["v0001x00000", "v0001x00001"] {
        let strongest = ranking.strongest(false).unwrap();
        assert_eq!(strongest.offer.video.id.as_str(), expected);
        ranking.leave_out(strongest.place);
    }
    assert!(ranking.strongest(false).is_none() && !ranking.again());
}
