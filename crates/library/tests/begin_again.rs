//! When every file is damaged, he can begin again. Nothing is deleted for it.

#![allow(clippy::unwrap_used)]

mod common;
#[path = "common/evening.rs"]
mod evening;

use std::{
    fs,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
};

use common::{answers, at, channel, id, quiet, tempdir, video};
use evening::{ASIDE, DAMAGED, FILES, Play, VERSION_1};
use trochlea_core::Trouble;
use trochlea_library::Library;

/// Begins again, and gives the library and the folder with the damaged files.
fn again(folder: &Path, minute: i64) -> (Library, Option<PathBuf>) {
    Library::begin_again(folder, at(minute)).unwrap()
}

fn names(folder: &Path) -> Vec<String> {
    let mut names: Vec<_> = fs::read_dir(folder)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    names
}

fn holds_the_damaged(aside: &Path) {
    let expected: Vec<_> = DAMAGED.iter().map(|(name, _)| (*name).to_owned()).collect();
    let mut expected = expected;
    expected.sort();
    assert_eq!(names(aside), expected);
    for (name, bytes) in DAMAGED {
        assert_eq!(fs::read(aside.join(name)).unwrap(), bytes, "{name}");
    }
}

#[test]
fn the_damaged_files_move_into_a_folder_with_the_date_and_an_empty_library_begins() {
    let folder = tempdir().unwrap();
    Play::BeginAgain.prepare(folder.path());
    let opened = Library::open(folder.path(), at(0)).map(drop);
    assert_eq!(opened, Err(Trouble::LibraryDamaged));

    let (library, aside) = again(folder.path(), 0);
    let aside = aside.unwrap();
    assert_eq!(aside, folder.path().join(ASIDE));
    holds_the_damaged(&aside);
    let rights = fs::metadata(&aside).unwrap().permissions().mode() & 0o777;
    assert_eq!(rights, 0o700, "others on this computer could read it (D58)");

    let empty = tempdir().unwrap();
    assert_eq!(answers(&library, 5), answers(&quiet(empty.path()), 5));
    library.follow(&channel(1), at(1)).unwrap();
    library.played_to(&video(1), 900, at(1)).unwrap();
    library.forget(&id(1)).unwrap();
    drop(library);
    let library = quiet(folder.path());
    assert_eq!(library.followed().unwrap().len(), 1);
    holds_the_damaged(&aside);
}

#[test]
fn a_second_time_on_the_same_day_gets_a_folder_of_its_own() {
    let folder = tempdir().unwrap();
    for (minute, expected) in [
        (0, ASIDE.to_owned()),
        (1, format!("{ASIDE}-2")),
        (2, format!("{ASIDE}-3")),
        (24 * 60, "damaged-2026-12-25".to_owned()),
    ] {
        Play::BeginAgain.prepare(folder.path());
        let (_, aside) = again(folder.path(), minute);
        assert_eq!(aside.unwrap(), folder.path().join(expected));
    }
    for name in [ASIDE, "damaged-2026-12-24-2", "damaged-2026-12-24-3"] {
        holds_the_damaged(&folder.path().join(name));
    }
}

#[test]
fn a_library_that_opens_is_never_moved() {
    // Whole, never there, and damaged with a good copy.
    let folder = tempdir().unwrap();
    let library = quiet(folder.path());
    library.follow(&channel(1), at(1)).unwrap();
    drop(library);
    for damaged in [None, Some(FILES[0]), Some(FILES[1])] {
        if let Some(name) = damaged {
            fs::write(folder.path().join(name), "damaged").unwrap();
        }
        let (library, aside) = again(folder.path(), 2);
        assert_eq!(aside, None);
        assert_eq!(library.followed().unwrap().len(), 1, "{damaged:?}");
    }
    let empty = tempdir().unwrap();
    assert_eq!(again(empty.path(), 0).1, None);
    assert_eq!(names(folder.path()).len(), 4);
}

#[test]
fn a_library_that_is_open_is_not_moved() {
    let folder = tempdir().unwrap();
    let library = quiet(folder.path());
    let second = Library::begin_again(folder.path(), at(1)).map(drop);
    assert_eq!(second, Err(Trouble::LibraryInUse));
    library.follow(&channel(1), at(1)).unwrap();
}

#[test]
fn what_was_moved_before_a_kill_and_the_rest_end_up_together() {
    let folder = tempdir().unwrap();
    Play::BeginAgain.prepare(folder.path());
    let aside = folder.path().join(ASIDE);
    fs::create_dir(&aside).unwrap();
    for (name, _) in &DAMAGED[..2] {
        fs::rename(folder.path().join(name), aside.join(name)).unwrap();
    }
    assert_eq!(again(folder.path(), 5).1, Some(aside.clone()));
    holds_the_damaged(&aside);
}

#[test]
fn a_name_that_is_taken_by_something_else_is_left_alone() {
    let folder = tempdir().unwrap();
    Play::BeginAgain.prepare(folder.path());
    fs::write(folder.path().join(ASIDE), "his own file").unwrap();
    let aside = again(folder.path(), 0).1.unwrap();
    assert_eq!(aside, folder.path().join("damaged-2026-12-24-2"));
    holds_the_damaged(&aside);
    let his = fs::read_to_string(folder.path().join(ASIDE)).unwrap();
    assert_eq!(his, "his own file");
}

#[test]
fn without_the_rights_nothing_is_moved() {
    let set =
        |path: &Path, mode| fs::set_permissions(path, fs::Permissions::from_mode(mode)).unwrap();
    // Nobody may write into the folder.
    let folder = tempdir().unwrap();
    Play::BeginAgain.prepare(folder.path());
    fs::write(folder.path().join("library.lock"), "").unwrap();
    let before = names(folder.path());
    set(folder.path(), 0o500);
    let result = Library::begin_again(folder.path(), at(0)).map(drop);
    assert!(matches!(result, Err(Trouble::Disk { .. })), "{result:?}");
    assert_eq!(names(folder.path()), before);
    set(folder.path(), 0o700);
    holds_the_damaged(&again(folder.path(), 0).1.unwrap());

    // Good files that nobody may read are not damaged.
    let folder = tempdir().unwrap();
    for name in FILES {
        fs::write(folder.path().join(name), VERSION_1).unwrap();
        set(&folder.path().join(name), 0o000);
    }
    let result = Library::begin_again(folder.path(), at(0)).map(drop);
    assert!(matches!(result, Err(Trouble::Disk { .. })), "{result:?}");
    for name in FILES {
        set(&folder.path().join(name), 0o600);
    }
    let (library, aside) = again(folder.path(), 0);
    assert_eq!(aside, None);
    assert!(!library.followed().unwrap().is_empty());
}
