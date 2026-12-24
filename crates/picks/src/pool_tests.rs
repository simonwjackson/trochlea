#![allow(clippy::unwrap_used)]

use super::*;

fn at(hour: i64) -> Timestamp {
    Timestamp::from_second(1_798_000_000 + hour * 3600).unwrap()
}

#[test]
fn a_rounded_age_is_inside_outside_or_unsure() {
    let window = (at(0), at(24));
    let between = |earliest, latest| {
        came_out_in(
            window,
            CameOut {
                earliest: at(earliest),
                latest: at(latest),
            },
        )
    };
    assert_eq!(between(3, 4), Some(true));
    assert_eq!(between(-3, -1), Some(false));
    assert_eq!(
        between(24, 25),
        Some(false),
        "the end belongs to the next day"
    );
    assert_eq!(
        (between(-1, 1), between(23, 25), between(-2, 30)),
        (None, None, None)
    );
    assert!(is_in(window, at(0)) && !is_in(window, at(24)));
}

#[test]
fn the_reason_names_what_he_did_before_whom_he_follows() {
    let seed = |why| Seed {
        video: VideoId::new("inv0001cloc").unwrap(),
        title: "t".to_owned(),
        source: Source::Video(VideoId::new("inv0001cloc").unwrap()),
        why,
    };
    let watched = |place: usize| Seed {
        title: format!("title {place}"),
        ..seed(Why::Watched { place })
    };
    let follows = |name: &str| {
        seed(Why::Follows {
            name: name.to_owned(),
        })
    };
    let (one, two, kiln, moss) = (
        watched(7),
        watched(2),
        follows("The Quiet Kiln"),
        follows("Moss and Mortar"),
    );
    let titles = |titles: &[&str]| Reason::BesideWatched {
        videos: titles
            .iter()
            .map(|title| Named {
                id: VideoId::new("inv0001cloc").unwrap(),
                title: (*title).to_owned(),
            })
            .collect(),
    };
    assert_eq!(
        reason(&[&one, &kiln, &two]),
        titles(&["title 2", "title 7"])
    );
    assert_eq!(reason(&[&one, &kiln]), titles(&["title 7"]));
    let channels = vec!["Moss and Mortar".to_owned(), "The Quiet Kiln".to_owned()];
    assert_eq!(
        reason(&[&one, &moss, &kiln, &moss]),
        Reason::BesideFollowed { channels }
    );
}
