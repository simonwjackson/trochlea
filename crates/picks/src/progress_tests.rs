#![allow(clippy::unwrap_used)]

use jiff::civil::date;
use serde_json::json;

use super::*;

const fn day(day: i8) -> Day {
    Day::from_date(date(2026, 12, day))
}

const fn others(others: u32) -> Spent {
    Spent { feeds: 0, others }
}

#[test]
fn a_killed_night_keeps_its_whole_lines() {
    let folder = tempfile::tempdir().unwrap();
    let mut night = Progress::open(folder.path(), day(24));
    night.keep("one", others(2), &[1, 2]);
    night.count(others(1));
    night.keep(
        "two",
        Spent {
            feeds: 1,
            others: 0,
        },
        &[3],
    );
    let file = folder.path().join(FILE);
    let whole = fs::read(&file).unwrap();
    for cut in 0..=whole.len() {
        fs::write(&file, &whole[..cut]).unwrap();
        let mut again = Progress::open(folder.path(), day(24));
        let one: Option<Vec<u32>> = again.get("one");
        assert!(one.is_none_or(|one| one == [1, 2]));
        again.keep("three", others(1), &[4]);
        let spent = again.spent;
        let last = Progress::open(folder.path(), day(24));
        let three = last.get::<Vec<u32>>("three");
        assert_eq!((three, last.spent), (Some(vec![4]), spent), "cut at {cut}");
    }
}

#[test]
fn another_day_starts_empty() {
    let folder = tempfile::tempdir().unwrap();
    Progress::open(folder.path(), day(23)).keep("one", others(1), &1);
    let next = Progress::open(folder.path(), day(24));
    assert_eq!((next.get::<u32>("one"), next.spent), (None, others(0)));
}

#[test]
fn without_a_disk_the_night_goes_on() {
    let mut night = Progress::open(Path::new("/nowhere/at/all"), day(24));
    night.keep("one", others(1), &1);
    assert_eq!(night.get::<u32>("one"), Some(1));
}

/// A night with this video as a question, and in the answer to another one.
fn night_with(video: &VideoId, folder: &Path) -> Progress {
    let mut night = Progress::open(folder, day(24));
    let cards = json!([{ "video": { "id": video.as_str(), "title": "Its title" } }, { "video": { "id": "other" } }]);
    night.keep("beside inv0002kiln", others(1), &cards);
    night.keep(
        &format!("beside {}", video.as_str()),
        others(1),
        &json!([{ "video": "x" }]),
    );
    night
}

#[test]
fn d31_a_deleted_video_goes_from_every_line_and_the_rest_stays() {
    let folder = tempfile::tempdir().unwrap();
    let video = VideoId::new("inv0001cloc").unwrap();
    let mut night = night_with(&video, folder.path());
    forget(folder.path(), &video).unwrap();
    // The night runs on, and writes into the new file.
    night.keep("beside inv0003moss", others(1), &json!([]));

    let text = fs::read_to_string(folder.path().join(FILE)).unwrap();
    assert!(
        !text.contains("inv0001cloc") && !text.contains("Its title"),
        "{text}"
    );
    let again = Progress::open(folder.path(), day(24));
    assert_eq!(
        again.get::<Value>("beside inv0002kiln"),
        Some(json!([{ "video": { "id": "other" } }]))
    );
    assert_eq!(again.get::<Value>("beside inv0003moss"), Some(json!([])));
    assert_eq!(again.spent, others(3), "what it cost still counts");
    assert_eq!(
        fs::read_dir(folder.path()).unwrap().count(),
        1,
        "nothing beside it"
    );
}

#[test]
fn d31_what_cannot_be_cleaned_goes_as_a_whole() {
    let folder = tempfile::tempdir().unwrap();
    let file = folder.path().join(FILE);
    let video = VideoId::new("inv0001cloc").unwrap();
    drop(night_with(&video, folder.path()));
    // A folder stands where the new file would be written, as if the disk were full.
    fs::create_dir(folder.path().join("picks.new")).unwrap();
    forget(folder.path(), &video).unwrap();
    assert!(!file.exists());
    // Something else entirely stands in the file.
    fs::write(&file, b"\xffinv0001cloc").unwrap();
    forget(folder.path(), &video).unwrap();
    assert!(!file.exists());
    forget(folder.path(), &video).unwrap();
}

#[test]
fn d31_when_nothing_works_it_says_that_a_trace_is_left() {
    use std::os::unix::fs::PermissionsExt;
    let folder = tempfile::tempdir().unwrap();
    let video = VideoId::new("inv0001cloc").unwrap();
    drop(night_with(&video, folder.path()));
    let allow =
        |mode| fs::set_permissions(folder.path(), fs::Permissions::from_mode(mode)).unwrap();
    allow(0o500);
    let locked = forget(folder.path(), &video);
    allow(0o700);
    assert!(matches!(locked, Err(Trouble::Disk { .. })), "{locked:?}");
    forget(folder.path(), &video).unwrap();
    let text = fs::read_to_string(folder.path().join(FILE)).unwrap();
    assert!(
        !text.contains("inv0001cloc"),
        "the same call again finishes the work"
    );
}
