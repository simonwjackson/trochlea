//! Invented channels and videos, and what a test asks to compare two libraries.

#![allow(dead_code, clippy::unwrap_used, clippy::expect_used)]

use std::{io, path::Path};

use jiff::{Timestamp, ToSpan};
use tempfile::TempDir;
use trochlea_core::{Channel, ChannelId, Trouble, Video, VideoId};
use trochlea_library::{Library, Refused};

/// A folder in memory, where there is one. These tests sync many thousand times, and a busy disk
/// needs minutes for that without making any of them stricter.
pub fn tempdir() -> io::Result<TempDir> {
    tempfile::tempdir_in("/dev/shm").or_else(|_| tempfile::tempdir())
}

/// Minutes after a fixed morning.
pub fn at(minutes: i64) -> Timestamp {
    let morning: Timestamp = "2026-12-24T04:00:00Z".parse().unwrap();
    morning.checked_add(minutes.minutes()).unwrap()
}

pub fn channel(number: u32) -> Channel {
    Channel {
        id: ChannelId::new(format!("UCinvented{number:014}")).unwrap(),
        name: format!("Invented channel {number}"),
    }
}

pub fn id(number: u32) -> VideoId {
    VideoId::new(format!("inv{number:08}")).unwrap()
}

/// A video of 1000 seconds, so that a second is a tenth of a percent.
pub fn video(number: u32) -> Video {
    Video {
        id: id(number),
        title: format!("Invented video number {number}"),
        channel: channel(number % 7),
        seconds: Some(1000),
        published: None,
        was_live: false,
    }
}

pub fn open(folder: &Path) -> (Library, Option<Trouble>) {
    Library::open(folder, at(0)).expect("the library opens")
}

pub fn quiet(folder: &Path) -> Library {
    let (library, trouble) = open(folder);
    assert_eq!(trouble, None);
    library
}

/// Everything he refused, page after page.
pub fn all_refused(library: &Library) -> Vec<Refused> {
    let mut all = Vec::new();
    for page in 0.. {
        let page = library.refused(page).unwrap();
        all.extend(page.items);
        if !page.more {
            break;
        }
    }
    all
}

/// Every answer the library can give about the first `videos` videos and channels, as one text.
pub fn answers(library: &Library, videos: u32) -> String {
    let mut all = format!(
        "{:?}\n{:?}\n",
        library.followed().unwrap(),
        library.settings().unwrap()
    );
    for page in 0.. {
        let page = library.history(page).unwrap();
        all += &format!("{:?}\n", page.items);
        if !page.more {
            break;
        }
    }
    all += &format!("{:?}\n", library.seeds(1000).unwrap());
    all += &format!("{:?}\n", all_refused(library));
    for number in 0..videos {
        let (id, channel) = (id(number), channel(number));
        all += &format!(
            "{number} {} {:?} {} {} {:?}\n",
            library.is_watched(&id).unwrap(),
            library.place(&id).unwrap(),
            library.is_refused(&id, &channel.id).unwrap(),
            library.is_swiped(&id).unwrap(),
            library.kept_parts(&id).unwrap(),
        );
    }
    all
}
