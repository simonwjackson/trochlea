//! The list of what he refused, and taking a refusal back.

#![allow(clippy::unwrap_used)]

mod common;
#[path = "common/evening.rs"]
mod evening;

use std::fs;

use common::{all_refused, answers, at, channel, id, open, quiet, tempdir, video};
use evening::{FILES, OLD_DEEDS, VERSION_1, deed, refusal_of_video};
use trochlea_library::{Library, PAGE, Refusal, Refused, Undo};

fn refused_channel(number: u32, minute: Option<i64>) -> Refused {
    Refused {
        refusal: Refusal::Channel(channel(number)),
        at: minute.map(at),
    }
}

fn refused_video(number: u32, minute: Option<i64>) -> Refused {
    Refused {
        refusal: refusal_of_video(number),
        at: minute.map(at),
    }
}

#[test]
fn channels_and_videos_are_in_one_list_with_the_newest_first() {
    let folder = tempdir().unwrap();
    let library = quiet(folder.path());
    assert_eq!(library.refused(0).unwrap().items, []);
    library.refuse_video(&video(1), at(10)).unwrap();
    library.refuse_channel(&channel(2), at(30)).unwrap();
    library.refuse_video(&video(3), at(20)).unwrap();
    // Pressed twice: the first time counts.
    library.refuse_video(&video(1), at(40)).unwrap();
    drop(library);
    let list = all_refused(&quiet(folder.path()));
    let expected = [
        refused_channel(2, Some(30)),
        refused_video(3, Some(20)),
        refused_video(1, Some(10)),
    ];
    assert_eq!(list, expected);
}

#[test]
fn it_has_twenty_on_a_page() {
    let folder = tempdir().unwrap();
    let library = quiet(folder.path());
    for number in 0..25 {
        let minute = i64::from(number);
        library.refuse_video(&video(number), at(minute)).unwrap();
        library
            .refuse_channel(&channel(number), at(minute))
            .unwrap();
    }
    let pages: Vec<_> = (0..4).map(|page| library.refused(page).unwrap()).collect();
    let sizes: Vec<_> = pages
        .iter()
        .map(|page| (page.items.len(), page.more))
        .collect();
    let full = PAGE as usize;
    assert_eq!(sizes, [(full, true), (full, true), (10, false), (0, false)]);
    // Two at the same minute, and none of them twice or missing.
    let mut all = all_refused(&library);
    assert!(all.windows(2).all(|pair| pair[0].at >= pair[1].at));
    all.dedup();
    assert_eq!(all.len(), 50);
    assert_eq!(library.refused(u32::MAX).unwrap().items, []);
}

#[test]
fn a_channel_that_he_takes_back_is_neither_refused_nor_followed() {
    let folder = tempdir().unwrap();
    let library = quiet(folder.path());
    // He followed it once. Taking the refusal back does not bring that back.
    library.follow(&channel(1), at(1)).unwrap();
    library.refuse_channel(&channel(1), at(2)).unwrap();
    let before = answers(&library, 3);
    let undo = library.take_back(&Refusal::Channel(channel(1))).unwrap();
    assert!(!library.is_refused(&id(1), &channel(1).id).unwrap());
    assert_eq!(library.followed().unwrap(), []);
    assert_eq!(library.refused(0).unwrap().items, []);

    // The undo brings the old time back too.
    library.undo(undo).unwrap();
    assert_eq!(answers(&library, 3), before);
    assert_eq!(all_refused(&library), [refused_channel(1, Some(2))]);
}

#[test]
fn a_video_that_he_takes_back_keeps_everything_else() {
    let folder = tempdir().unwrap();
    let library = quiet(folder.path());
    library.played_to(&video(1), 400, at(1)).unwrap();
    library.swipe_away(&id(1)).unwrap();
    library.do_not_skip(&id(1), 5, 10).unwrap();
    let before = answers(&library, 3);
    library.refuse_video(&video(1), at(2)).unwrap();
    // Its channel is refused as well, and stays so.
    library.refuse_channel(&channel(1), at(3)).unwrap();
    let undo = library.take_back(&refusal_of_video(1)).unwrap();
    assert_eq!(all_refused(&library), [refused_channel(1, Some(3))]);
    library.undo(undo).unwrap();
    assert_eq!(library.refused(0).unwrap().items.len(), 2);
    library.take_back(&refusal_of_video(1)).unwrap();
    library.take_back(&Refusal::Channel(channel(1))).unwrap();
    assert_eq!(answers(&library, 3), before);
}

#[test]
fn what_is_not_refused_cannot_be_taken_back() {
    let folder = tempdir().unwrap();
    let library = quiet(folder.path());
    library.follow(&channel(1), at(1)).unwrap();
    let before = fs::read(folder.path().join(FILES[0])).unwrap();
    for refusal in [Refusal::Channel(channel(1)), refusal_of_video(1)] {
        let undo = library.take_back(&refusal).unwrap();
        library.undo(undo).unwrap();
    }
    assert!(fs::read(folder.path().join(FILES[0])).unwrap() == before);
}

#[test]
fn a_new_refusal_after_taking_one_back_has_its_own_time() {
    let folder = tempdir().unwrap();
    let library = quiet(folder.path());
    library.refuse_channel(&channel(1), at(1)).unwrap();
    library.take_back(&Refusal::Channel(channel(1))).unwrap();
    library.refuse_channel(&channel(1), at(9)).unwrap();
    assert_eq!(all_refused(&library), [refused_channel(1, Some(9))]);
}

#[test]
fn a_deleted_video_leaves_the_list() {
    let folder = tempdir().unwrap();
    let library = quiet(folder.path());
    library.refuse_video(&video(1), at(1)).unwrap();
    library.forget(&id(1)).unwrap();
    assert_eq!(library.refused(0).unwrap().items, []);
}

/// Every order of five moves on one channel. Each undo is kept, and pressed later.
#[test]
fn r2_no_order_of_presses_and_undos_makes_a_channel_both() {
    // A move is one of the four presses, or the undo of the oldest or of the newest press.
    let orders: Vec<u32> = (0..6_u32.pow(5)).collect();
    // Each order has a channel of its own, so that many of them share a folder.
    for some in orders.chunks(200) {
        let folder = tempdir().unwrap();
        let library = quiet(folder.path());
        for order in some {
            let one = channel(*order);
            let mut undos: Vec<Undo> = Vec::new();
            let moves: Vec<u32> = (0..5).map(|nth| order / 6_u32.pow(nth) % 6).collect();
            for (nth, number) in moves.iter().enumerate() {
                let pressed = match number {
                    0 => library.follow(&one, at(1)),
                    1 => library.unfollow(&one.id),
                    2 => library.refuse_channel(&one, at(2)),
                    3 => library.take_back(&Refusal::Channel(one.clone())),
                    _ if undos.is_empty() => continue,
                    _ => {
                        let which = if *number == 4 { 0 } else { undos.len() - 1 };
                        library.undo(undos.remove(which)).unwrap();
                        let followed = library.followed().unwrap();
                        let followed = followed.iter().any(|other| other.channel == one);
                        let refused = library.is_refused(&id(1), &one.id).unwrap();
                        assert!(!(followed && refused), "{:?}", &moves[..=nth]);
                        continue;
                    }
                };
                undos.push(pressed.unwrap());
            }
        }
    }
}

/// `files/version-1.db` was written by the code of version 1. Nothing of it may get lost.
#[test]
fn a_file_of_version_1_keeps_everything_and_shows_refusals_without_a_time() {
    let (old, new) = (tempdir().unwrap(), tempdir().unwrap());
    fs::write(old.path().join(FILES[0]), VERSION_1).unwrap();
    let library = quiet(old.path());
    let list = all_refused(&library);
    // By name, because no time is known.
    assert_eq!(list, [refused_channel(2, None), refused_video(3, None)]);

    let same = quiet(new.path());
    for number in 0..OLD_DEEDS {
        deed(&same, number).unwrap();
    }
    let without_times = |library: &Library| {
        let list = format!("{:?}\n", all_refused(library));
        answers(library, 6).replace(&list, "")
    };
    assert_eq!(without_times(&library), without_times(&same));

    // What he refuses now has a time and comes first. The old ones can be taken back, and the
    // undo invents no time for them.
    library.refuse_channel(&channel(4), at(50)).unwrap();
    let undo = library.take_back(&refusal_of_video(3)).unwrap();
    let [new, old_one] = [refused_channel(4, Some(50)), refused_channel(2, None)];
    assert_eq!(all_refused(&library), [new.clone(), old_one.clone()]);
    library.undo(undo).unwrap();
    drop(library);
    let library = quiet(old.path());
    assert_eq!(
        all_refused(&library),
        [new, old_one, refused_video(3, None)]
    );
}

/// The step gives every refusal a new number that says "undamaged". Not to a damaged one.
#[test]
fn a_damaged_row_of_version_1_does_not_come_out_as_a_good_one() {
    let folder = tempdir().unwrap();
    let file = folder.path().join(FILES[0]);
    fs::write(folder.path().join(FILES[2]), VERSION_1).unwrap();
    fs::write(&file, VERSION_1).unwrap();
    let damage = rusqlite::Connection::open(&file).unwrap();
    damage
        .execute("UPDATE refused_channel SET name = 'x'", [])
        .unwrap();
    drop(damage);
    // Both alike, so that opening finds them equal.
    fs::copy(&file, folder.path().join(FILES[1])).unwrap();
    let (library, trouble) = open(folder.path());
    assert!(trouble.is_some(), "it did not say that a copy was taken");
    assert_eq!(all_refused(&library)[0], refused_channel(2, None));
}
