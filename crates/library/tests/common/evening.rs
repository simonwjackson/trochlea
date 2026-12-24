//! A short evening of deeds, in a process of its own.
//!
//! `strace` harms that process at a chosen call to the system: the 37th write kills it, or the
//! 12th finds no room. The files afterwards are real ones that a real SQLite left behind.

#![allow(dead_code, clippy::unwrap_used, clippy::expect_used)]

use std::{
    env, fs,
    ops::Range,
    path::{Path, PathBuf},
    process::{Command, exit},
};

use trochlea_core::Trouble;
use trochlea_library::{Library, Refusal, Setting};

use crate::common::{answers, at, channel, id, open, quiet, tempdir, video};

pub const FILES: [&str; 3] = ["library.db", "library-copy.db", "library-day.db"];

/// The deeds of a short evening. Each one is one save.
pub const DEEDS: u32 = 18;

/// How many of them version 1 of the file already had. `files/version-1.db` holds these.
pub const OLD_DEEDS: u32 = 15;

/// Those that take something away. When one fails, it may be done already, except in a copy.
const TAKE_AWAY: [u32; 6] = [6, 9, 10, 11, 16, 17];

/// The file that version 1 wrote for the first 15 deeds, with the code of that time.
pub const VERSION_1: &[u8] = include_bytes!("../files/version-1.db");

/// Files from which nothing can be saved. The first one never got its first byte, so nobody has
/// looked at its journal.
pub const DAMAGED: [(&str, &[u8]); 4] = [
    ("library.db-journal", b"half a journal"),
    ("library.db", b""),
    ("library-copy.db", b"no library"),
    ("library-day.db", b"no library either"),
];

/// Where they go when he begins again at `at(0)`.
pub const ASIDE: &str = "damaged-2026-12-24";

pub fn refusal_of_video(number: u32) -> Refusal {
    let video = video(number);
    Refusal::Video {
        id: video.id,
        title: video.title,
        channel: video.channel,
    }
}

pub fn deed(library: &Library, number: u32) -> Result<(), Trouble> {
    let now = at(i64::from(number));
    match number {
        0 => library.follow(&channel(1), now).map(drop),
        1 => library.follow(&channel(2), now).map(drop),
        2 => library.played_to(&video(1), 500, now),
        3 => library.played_to(&video(1), 950, now),
        4 => library.played_to(&video(2), 300, now),
        5 => library.refuse_channel(&channel(3), now).map(drop),
        6 => library.follow(&channel(3), now).map(drop),
        7 => library.do_not_skip(&id(2), 1000, 9000),
        8 => library.change(Setting::Endless(false)),
        9 => library.unfollow(&channel(1).id).map(drop),
        10 => library.forget(&id(1)),
        11 => library.refuse_channel(&channel(2), now).map(drop),
        12 => {
            let export = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/material/export");
            let takeout = Path::new(export).join("Takeout");
            library.import(&takeout, now).map(drop)
        }
        13 => library.swipe_away(&id(4)).map(drop),
        14 => library.refuse_video(&video(3), now).map(drop),
        15 => library.refuse_channel(&channel(4), now).map(drop),
        16 => library.take_back(&Refusal::Channel(channel(2))).map(drop),
        _ => library.take_back(&refusal_of_video(3)).map(drop),
    }
}

/// What the harmed process does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Play {
    /// All deeds, from the very first start on.
    Evening,
    /// It opens a file of version 1, and does what that version could not.
    OldFile,
    /// Every file is damaged. He begins again, and does the first deeds.
    BeginAgain,
}

impl Play {
    pub const ALL: [Self; 3] = [Self::Evening, Self::OldFile, Self::BeginAgain];

    fn deeds(self) -> Range<u32> {
        match self {
            Self::Evening => 0..DEEDS,
            Self::OldFile => OLD_DEEDS..DEEDS,
            Self::BeginAgain => 0..3,
        }
    }

    /// How many deeds it has.
    pub fn length(self) -> usize {
        self.deeds().len()
    }

    /// Whether the deed after the first `done` ones takes something away.
    pub fn takes_away_after(self, done: usize) -> bool {
        self.deeds()
            .nth(done)
            .is_some_and(|number| TAKE_AWAY.contains(&number))
    }

    /// What lies in the folder before it starts.
    pub fn files(self) -> Vec<(&'static str, &'static [u8])> {
        match self {
            Self::Evening => Vec::new(),
            Self::OldFile => FILES.map(|name| (name, VERSION_1)).to_vec(),
            Self::BeginAgain => DAMAGED.to_vec(),
        }
    }

    pub fn prepare(self, folder: &Path) {
        for (name, bytes) in self.files() {
            fs::write(folder.join(name), bytes).unwrap();
        }
    }

    fn open(self, folder: &Path) -> Result<Library, Trouble> {
        if self == Self::BeginAgain {
            return Library::begin_again(folder, at(0)).map(|(library, _)| library);
        }
        Library::open(folder, at(0)).map(|(library, _)| library)
    }

    /// What the library answers after no deed, after the first, and so on.
    pub fn states(self) -> Vec<String> {
        let folder = tempdir().unwrap();
        self.prepare(folder.path());
        let library = self.open(folder.path()).unwrap();
        let mut states = vec![answers(&library, 6)];
        for number in self.deeds() {
            deed(&library, number).unwrap();
            states.push(answers(&library, 6));
        }
        states
    }

    /// Runs it in another process, under `strace`.
    pub fn run(self, folder: &Path, strace: &[&str]) -> std::process::ExitStatus {
        let mut command = Command::new("strace");
        command.args(["-f", "-qq"]).args(strace);
        let aside = folder.join(ASIDE);
        let mut paths: Vec<PathBuf> = vec![folder.to_owned(), aside.clone()];
        for file in FILES {
            paths.extend(["", ".new", "-journal"].map(|end| folder.join(format!("{file}{end}"))));
            paths.extend(["", "-journal"].map(|end| aside.join(format!("{file}{end}"))));
        }
        paths.extend((0..DEEDS).map(|number| folder.join(format!("done-{number}"))));
        for path in paths {
            command.arg("-P").arg(path);
        }
        command
            .arg(env::current_exe().unwrap())
            .args(["--ignored", "--exact", "an_evening"])
            .env(FOLDER, folder)
            .env(PLAY, format!("{self:?}"))
            .output()
            .expect("these tests need strace")
            .status
    }
}

const FOLDER: &str = "TROCHLEA_HARMED_FOLDER";
const PLAY: &str = "TROCHLEA_HARMED_PLAY";

/// The deeds, in the process that gets harmed.
///
/// Everything gets three tries, because a disk can have room again. It ends with 3 when the
/// library did not open, and with 4 when a deed was refused.
pub fn play() {
    let (Some(folder), Ok(name)) = (env::var_os(FOLDER), env::var(PLAY)) else {
        return;
    };
    let folder = Path::new(&folder);
    let play = Play::ALL
        .into_iter()
        .find(|play| format!("{play:?}") == name);
    let play = play.expect("a play that exists");
    let Some(library) = (0..3).find_map(|_| play.open(folder).ok()) else {
        exit(3);
    };
    for (done, number) in play.deeds().enumerate() {
        let told = folder.join(format!("done-{done}"));
        if !(0..3).any(|_| deed(&library, number).is_ok())
            || !(0..3).any(|_| fs::create_dir(&told).is_ok())
        {
            exit(4);
        }
    }
    exit(0);
}

/// The changes that an evening makes to the disk, for `strace`. ARM has other names for some,
/// and a name behind `?` may be missing.
pub const CHANGES: &str = "pwrite64,write,fsync,fdatasync,ftruncate,?unlink,?unlinkat,?rename,\
    ?renameat,?renameat2,?mkdir,?mkdirat";

/// Which part of all cases a test takes: every 13th, or every one with `TROCHLEA_STEP=1`.
pub fn step() -> usize {
    env::var("TROCHLEA_STEP").map_or(13, |step| step.parse().expect("a number"))
}

/// How many deeds the process was told were saved.
pub fn done(folder: &Path) -> usize {
    (0..DEEDS)
        .take_while(|number| folder.join(format!("done-{number}")).exists())
        .count()
}

/// Opens the library after the harm. It must hold what was saved, and be whole and usable.
pub fn check_after(play: Play, folder: &Path, harm: &str, allowed: &[&String]) {
    let harm = format!("{play:?}, {harm}");
    let library = if play == Play::BeginAgain {
        // Killed half-way, he begins again once more. If it had been done, nothing moves now.
        play.open(folder)
            .unwrap_or_else(|why| panic!("{harm}: {why}"))
    } else {
        let (library, trouble) = open(folder);
        assert_eq!(trouble, None, "{harm}: this is no damage");
        library
    };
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
    drop(quiet(folder));
    let file = |name: &str| fs::read(folder.join(name)).unwrap();
    assert!(
        file(FILES[0]) == file(FILES[1]),
        "{harm}: the copy is another"
    );
    let names: Vec<_> = fs::read_dir(folder)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    let left = |end| names.iter().any(|name| name.ends_with(end));
    assert!(!left(".new") && !left("-journal"), "{harm}: {names:?}");
    if play == Play::BeginAgain {
        for (name, bytes) in DAMAGED {
            let kept = fs::read(folder.join(ASIDE).join(name));
            assert_eq!(kept.ok().as_deref(), Some(bytes), "{harm}: {name}");
        }
        let asides = names.iter().filter(|name| name.starts_with("damaged-"));
        assert_eq!(asides.count(), 1, "{harm}: {names:?}");
        return;
    }
    // What he deleted, and the deed after which it is gone.
    for (deed, text) in [(10, "inv00000001"), (17, "Invented video number 3")] {
        if play.deeds().start as usize + done(folder) > deed {
            for name in FILES {
                let bytes = file(name);
                let there = bytes
                    .windows(text.len())
                    .any(|part| part == text.as_bytes());
                assert!(!there, "{harm}: {name} holds {text}");
            }
        }
    }
}
