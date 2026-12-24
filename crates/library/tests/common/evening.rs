//! A short evening of deeds, in a process of its own.
//!
//! `strace` harms that process at a chosen call to the system: the 37th write kills it, or the
//! 12th finds no room. The files afterwards are real ones that a real SQLite left behind.

#![allow(dead_code, clippy::unwrap_used, clippy::expect_used)]

use std::{
    env, fs,
    path::Path,
    process::{Command, exit},
};

use trochlea_core::Trouble;
use trochlea_library::{Library, Setting};

use crate::common::{answers, at, channel, id, open, quiet, tempdir, video};

pub const FILES: [&str; 3] = ["library.db", "library-copy.db", "library-day.db"];

/// The deeds of a short evening. Each one is one save.
pub const DEEDS: u32 = 15;

/// Those that take something away. When one fails, it may be done already, except in a copy.
pub const TAKE_AWAY: [u32; 4] = [6, 9, 10, 11];

pub fn deed(library: &Library, number: u32) -> Result<(), Trouble> {
    let now = at(i64::from(number));
    match number {
        0 => library.follow(&channel(1), now).map(drop),
        1 => library.follow(&channel(2), now).map(drop),
        2 => library.played_to(&video(1), 500, now),
        3 => library.played_to(&video(1), 950, now),
        4 => library.played_to(&video(2), 300, now),
        5 => library.refuse_channel(&channel(3)).map(drop),
        6 => library.follow(&channel(3), now).map(drop),
        7 => library.do_not_skip(&id(2), 1000, 9000),
        8 => library.change(Setting::Endless(false)),
        9 => library.unfollow(&channel(1).id).map(drop),
        10 => library.forget(&id(1)),
        11 => library.refuse_channel(&channel(2)).map(drop),
        12 => {
            let export = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/material/export");
            let takeout = Path::new(export).join("Takeout");
            library.import(&takeout, now).map(drop)
        }
        13 => library.swipe_away(&id(4)).map(drop),
        _ => library.refuse_video(&video(3)).map(drop),
    }
}

/// What the library answers after no deed, after the first, and so on.
pub fn states() -> Vec<String> {
    let folder = tempdir().unwrap();
    let library = quiet(folder.path());
    let mut states = vec![answers(&library, 6)];
    for number in 0..DEEDS {
        deed(&library, number).unwrap();
        states.push(answers(&library, 6));
    }
    states
}

const FOLDER: &str = "TROCHLEA_HARMED_FOLDER";

/// The deeds, in the process that gets harmed.
pub fn play() {
    let Some(folder) = env::var_os(FOLDER) else {
        return;
    };
    let folder = Path::new(&folder);
    let Ok((library, _)) = Library::open(folder, at(0)) else {
        exit(3);
    };
    for number in 0..DEEDS {
        // Three tries, because a disk can have room again.
        let done = (0..3).any(|_| deed(&library, number).is_ok());
        if !done {
            exit(4);
        }
        // Making a folder is a call that nobody harms.
        fs::create_dir(folder.join(format!("done-{number}"))).unwrap();
    }
    exit(0);
}

/// The changes that an evening makes to the disk, for `strace`. ARM has other names for some,
/// and a name behind `?` may be missing.
pub const CHANGES: &str =
    "pwrite64,write,fsync,fdatasync,ftruncate,?unlink,?unlinkat,?rename,?renameat,?renameat2";

/// Which part of all cases a test takes: every 13th, or every one with `TROCHLEA_STEP=1`.
pub fn step() -> usize {
    env::var("TROCHLEA_STEP").map_or(13, |step| step.parse().expect("a number"))
}

/// Runs the evening under `strace`.
pub fn evening(folder: &Path, strace: &[&str]) -> std::process::ExitStatus {
    let mut command = Command::new("strace");
    command.args(["-f", "-qq"]).args(strace);
    for file in FILES {
        for ending in ["", ".new", "-journal"] {
            command
                .arg("-P")
                .arg(folder.join(format!("{file}{ending}")));
        }
    }
    for number in 0..DEEDS {
        command.arg("-P").arg(folder.join(format!("done-{number}")));
    }
    command.arg("-P").arg(folder);
    command
        .arg(env::current_exe().unwrap())
        .args(["--ignored", "--exact", "an_evening"])
        .env(FOLDER, folder)
        .output()
        .expect("these tests need strace")
        .status
}

/// How many deeds the evening was told were saved.
pub fn done(folder: &Path) -> usize {
    (0..DEEDS)
        .take_while(|number| folder.join(format!("done-{number}")).exists())
        .count()
}

/// Opens the library after the harm. It must hold what was saved, and be whole and usable.
pub fn check_after(folder: &Path, harm: &str, allowed: &[&String]) {
    let (library, trouble) = open(folder);
    assert_eq!(trouble, None, "{harm}: this is no damage");
    let now = answers(&library, 6);
    assert!(
        allowed.contains(&&now),
        "{harm}: {} deeds were done, and there is\n{now}",
        done(folder)
    );
    library.follow(&channel(5), at(99)).unwrap();
    library.unfollow(&channel(5).id).unwrap();
    assert_eq!(answers(&library, 6), now, "{harm}");
    drop(library);
    let file = |name: &str| fs::read(folder.join(name)).unwrap();
    assert!(
        file(FILES[0]) == file(FILES[1]),
        "{harm}: the copy is another"
    );
    let left: Vec<_> = fs::read_dir(folder)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .filter(|name| name.ends_with(".new") || name.ends_with("-journal"))
        .collect();
    assert_eq!(left, [""; 0], "{harm}");
    if done(folder) > 10 {
        for name in FILES {
            let traces = file(name)
                .windows(11)
                .filter(|part| *part == id(1).as_str().as_bytes())
                .count();
            assert_eq!(traces, 0, "{harm}: {name} holds a deleted video");
        }
    }
}
