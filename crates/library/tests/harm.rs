//! What he did survives a killed app, a full disk, a damaged file and missing rights.

#![allow(clippy::unwrap_used)]

mod common;
#[path = "common/evening.rs"]
mod evening;

use std::{
    collections::BTreeMap,
    fs,
    os::unix::fs::PermissionsExt,
    path::Path,
    process::Command,
    sync::atomic::{AtomicBool, AtomicUsize, Ordering},
    thread,
};

use common::{answers, at, channel, id, open, quiet, tempdir, video};
use evening::{ASIDE, CHANGES, DEEDS, FILES, Play, VERSION_1, check_after, deed, done, step};
use tempfile::TempDir;
use trochlea_core::{ChannelId, Trouble};
use trochlea_library::{Library, Refusal};

/// Not a test. The tests below start it in a process of its own, and harm that.
#[test]
#[ignore = "started by the other tests"]
fn an_evening() {
    evening::play();
}

/// How often a play makes each call to the files of the library.
fn calls(play: Play) -> BTreeMap<String, usize> {
    let folder = tempdir().unwrap();
    play.prepare(folder.path());
    let log = tempdir().unwrap();
    let log = log.path().join("calls");
    let trace = format!("trace={CHANGES},pread64,read");
    let status = play.run(folder.path(), &["-o", log.to_str().unwrap(), "-e", &trace]);
    assert_eq!(status.code(), Some(0), "{play:?} without harm");
    let mut calls = BTreeMap::new();
    for line in fs::read_to_string(log).unwrap().lines() {
        // A line begins with the number of the process and the name of the call.
        let call = line.split_whitespace().nth(1).unwrap_or_default();
        if let Some((name, _)) = call.split_once('(') {
            *calls.entry(name.to_owned()).or_default() += 1;
        }
    }
    calls
}

/// Harms one play after the other: at the first call of a kind, at the second, and so on.
/// The check gets the play, its folder, the harm, and how the process ended.
fn at_every_call(
    names: &[&str],
    harm: &str,
    check: impl Fn(Play, &Path, &str, Option<i32>) + Sync,
) {
    for play in Play::ALL {
        let calls = calls(play);
        let is_wanted = |name: &str| names.iter().any(|wanted| name.starts_with(wanted));
        let cases: Vec<_> = calls
            .iter()
            .filter(|(name, _)| is_wanted(name))
            .flat_map(|(name, count)| (1..=*count).map(move |nth| (name, nth)))
            .collect();
        for wanted in names {
            let known = calls.keys().any(|name| name.starts_with(wanted));
            assert!(known, "{play:?} never calls {wanted}: {calls:?}");
        }
        // The short plays are the ones that only happen once in the life of a library.
        let step = if play == Play::Evening {
            step()
        } else {
            step().min(3)
        };
        let cases: Vec<_> = cases.into_iter().step_by(step).collect();
        let next = AtomicUsize::new(0);
        thread::scope(|threads| {
            for _ in 0..4 {
                threads.spawn(|| {
                    while let Some((name, nth)) = cases.get(next.fetch_add(1, Ordering::Relaxed)) {
                        let folder = tempdir().unwrap();
                        play.prepare(folder.path());
                        let harm = harm.replace("NTH", &nth.to_string());
                        let inject = format!("inject={name}:{harm}");
                        let status = play.run(folder.path(), &["-o", "/dev/null", "-e", &inject]);
                        check(play, folder.path(), &inject, status.code());
                    }
                });
            }
        });
        println!("{play:?}: {} times {names:?} {harm}", cases.len());
    }
}

/// The states of every play, worked out once.
struct States([Vec<String>; 3]);

impl States {
    fn new() -> Self {
        Self(Play::ALL.map(Play::states))
    }

    /// The state after the deeds that were done, and `also` the ones behind it.
    fn after(&self, play: Play, folder: &Path, also: usize) -> Vec<&String> {
        let states = &self.0[Play::ALL.iter().position(|one| *one == play).unwrap()];
        states.iter().skip(done(folder)).take(1 + also).collect()
    }
}

#[test]
fn killed_at_every_write_it_keeps_every_deed_that_was_saved() {
    let states = States::new();
    let writes = [
        "pwrite64",
        "write",
        "fsync",
        "ftruncate",
        "unlink",
        "rename",
        "mkdir",
    ];
    at_every_call(
        &writes,
        "signal=KILL:when=NTH",
        |play, folder, harm, code| {
            assert_eq!(code, None, "{harm} did not kill it");
            // The deed that was cut off is there as a whole, or not at all.
            check_after(play, folder, harm, &states.after(play, folder, 1));
        },
    );
}

#[test]
fn on_a_disk_that_fills_up_it_keeps_every_deed_that_was_saved() {
    let states = States::new();
    let writes = ["pwrite64", "write", "ftruncate"];
    // From this write on, nothing finds room.
    at_every_call(
        &writes,
        "error=ENOSPC:when=NTH+",
        |play, folder, harm, code| {
            assert!(matches!(code, Some(0 | 3 | 4)), "{harm}: {code:?}");
            // He was told that the next one failed. It may be done where it takes something away.
            let also = usize::from(play.takes_away_after(done(folder)));
            check_after(play, folder, harm, &states.after(play, folder, also));
        },
    );
}

#[test]
fn when_the_disk_has_room_again_the_evening_goes_on() {
    let states = States::new();
    // One call fails. The second try of the deed finds room.
    let names = ["pwrite64", "write", "ftruncate", "mkdir"];
    at_every_call(
        &names,
        "error=ENOSPC:when=NTH",
        |play, folder, harm, code| {
            assert_eq!(
                (code, done(folder)),
                (Some(0), play.length()),
                "{play:?}, {harm}"
            );
            check_after(play, folder, harm, &states.after(play, folder, 0));
        },
    );
}

#[test]
fn a_disk_that_fails_to_read_or_to_sync_loses_nothing() {
    let states = States::new();
    for (names, harm) in [
        (&["fsync", "unlink", "rename"][..], "error=EIO:when=NTH"),
        (&["pread64", "read"], "error=EIO:when=NTH"),
        (&["pread64", "read"], "error=EIO:when=NTH+"),
    ] {
        at_every_call(names, harm, |play, folder, harm, code| {
            assert!(matches!(code, Some(0 | 3 | 4)), "{harm}: {code:?}");
            // A sync that failed after the last step can mean that the deed is there after all.
            check_after(play, folder, harm, &states.after(play, folder, 1));
        });
    }
}

/// Bytes that a disk does not give today may be fine. Nobody is asked to begin again for that.
#[test]
fn files_that_cannot_be_read_are_not_moved_aside() {
    let folder = tempdir().unwrap();
    Play::OldFile.prepare(folder.path());
    let strace = ["-o", "/dev/null", "-e", "inject=pread64:error=EIO"];
    let status = Play::BeginAgain.run(folder.path(), &strace);
    assert_eq!(status.code(), Some(3));
    for name in FILES {
        assert!(
            fs::read(folder.path().join(name)).unwrap() == VERSION_1,
            "{name}"
        );
    }
    assert!(!folder.path().join(ASIDE).exists());
}

/// The three files after a whole evening, and what the library answers.
struct Evening {
    files: [Vec<u8>; 3],
    answers: String,
    followed: usize,
}

impl Evening {
    fn whole() -> Self {
        let folder = tempdir().unwrap();
        let library = quiet(folder.path());
        for number in 0..DEEDS {
            deed(&library, number).unwrap();
        }
        let answers = answers(&library, 6);
        let followed = library.followed().unwrap().len();
        drop(library);
        Self {
            files: FILES.map(|name| fs::read(folder.path().join(name)).unwrap()),
            answers,
            followed,
        }
    }

    /// A folder with these files, of which some are others.
    fn with(&self, changed: &[(usize, &[u8])]) -> TempDir {
        let folder = tempdir().unwrap();
        for (number, (name, bytes)) in FILES.iter().zip(&self.files).enumerate() {
            let other = changed.iter().find(|(changed, _)| *changed == number);
            let bytes = other.map_or(&bytes[..], |(_, bytes)| bytes);
            fs::write(folder.path().join(name), bytes).unwrap();
        }
        folder
    }
}

/// The first 100 bytes of the file say how to read all others, so each of them is taken.
const HEAD: usize = 100;

/// Changes single bytes, each in two ways, and gives how often the file was replaced.
fn damage(evening: &Evening, file: usize, step: usize) -> usize {
    let size = evening.files[file].len();
    let places: Vec<_> = (0..HEAD).chain((HEAD..size).step_by(step)).collect();
    let next = AtomicUsize::new(0);
    let restored = AtomicUsize::new(0);
    thread::scope(|threads| {
        for _ in 0..4 {
            threads.spawn(|| {
                while let Some(&place) = places.get(next.fetch_add(1, Ordering::Relaxed)) {
                    for change in [0x01, 0xff] {
                        let mut bytes = evening.files[file].clone();
                        bytes[place] ^= change;
                        let folder = evening.with(&[(file, &bytes)]);
                        let (library, trouble) = open(folder.path());
                        let said =
                            format!("{}, byte {place} ^ {change:#x}: {trouble:?}", FILES[file]);
                        assert_eq!(answers(&library, 6), evening.answers, "{said}");
                        match trouble {
                            None => {}
                            Some(Trouble::LibraryRestored { .. }) if file == 0 => {
                                restored.fetch_add(1, Ordering::Relaxed);
                            }
                            _ => panic!("{said}"),
                        }
                        // Both are whole again, and the next deed works.
                        library.follow(&channel(5), at(99)).unwrap();
                        drop(library);
                        let file = |name| fs::read(folder.path().join(name)).unwrap();
                        assert!(file(FILES[0]) == file(FILES[1]), "{said}");
                        let followed = quiet(folder.path()).followed().unwrap();
                        assert_eq!(followed.len(), evening.followed + 1, "{said}");
                    }
                }
            });
        }
    });
    restored.into_inner()
}

/// `TROCHLEA_STEP=1` changes every single byte. That takes some minutes.
#[test]
fn a_single_damaged_byte_loses_nothing() {
    let step = if step() == 1 { 1 } else { 83 };
    let evening = Evening::whole();
    for (file, name) in FILES.iter().enumerate() {
        let restored = damage(&evening, file, step);
        println!(
            "{name}: {} bytes, every {step}., replaced {restored} times",
            evening.files[file].len()
        );
        assert_eq!(restored > 0, file == 0);
    }
}

/// An undo writes back what a deed has read. A damaged row must not get a number that makes it
/// look good. Both files are changed alike here, so that opening finds them equal.
#[test]
fn a_deed_refuses_a_damaged_row_and_does_not_write_it_back() {
    let evening = Evening::whole();
    let changes = [
        "UPDATE followed SET name = 'changed'",
        "UPDATE refused_channel SET name = 'changed'",
        "UPDATE refused_channel SET at = 7",
        "UPDATE seen SET place = 7",
    ];
    for (number, change) in changes.iter().enumerate() {
        let folder = evening.with(&[]);
        let file = rusqlite::Connection::open(folder.path().join(FILES[0])).unwrap();
        assert!(file.execute(change, []).unwrap() > 0, "{change}");
        drop(file);
        fs::copy(folder.path().join(FILES[0]), folder.path().join(FILES[1])).unwrap();

        let library = quiet(folder.path());
        let followed = library.followed().unwrap()[0].channel.id.clone();
        let result = match number {
            0 => library.unfollow(&followed).map(drop),
            1 => library.follow(&channel(4), at(70)).map(drop),
            2 => {
                let refusal = Refusal::Channel(channel(4));
                library.take_back(&refusal).map(drop)
            }
            _ => library.played_to(&video(2), 400, at(70)),
        };
        assert!(
            matches!(result, Err(Trouble::Disk { .. })),
            "{change}: {result:?}"
        );
    }
}

type Deed<'a> = &'a dyn Fn(&Library) -> Result<(), Trouble>;

/// Damage while the app runs must not travel: a deed reads a row, and writes it back.
#[test]
fn a_byte_that_is_damaged_while_the_app_runs_does_not_spread() {
    let step = if step() == 1 { 1 } else { 83 };
    let evening = Evening::whole();
    let followed = ChannelId::new("UCinventedchannel0000004").unwrap();
    let mut refused = 0;
    for place in (0..evening.files[0].len()).step_by(step) {
        let (harmed, sound) = (evening.with(&[]), evening.with(&[]));
        let (library, reference) = (quiet(harmed.path()), quiet(sound.path()));
        let mut bytes = evening.files[0].clone();
        bytes[place] ^= 0x01;
        fs::write(harmed.path().join(FILES[0]), bytes).unwrap();
        // What is refused is not done. What is saved is there after the next start.
        let deeds: [Deed; 6] = [
            &|library| {
                let undo = library.unfollow(&followed)?;
                library.undo(undo)
            },
            &|library| library.played_to(&video(2), 400, at(70)),
            &|library| library.swipe_away(&id(5)).map(drop),
            &|library| library.follow(&channel(3), at(71)).map(drop),
            &|library| library.forget(&id(4)),
            &|library| library.do_not_skip(&id(2), 9000, 9500),
        ];
        for deed in deeds {
            match deed(&library) {
                Ok(()) => deed(&reference).unwrap(),
                Err(_) => refused += 1,
            }
        }
        drop(library);
        let (library, _) = open(harmed.path());
        assert_eq!(answers(&library, 6), answers(&reference, 6), "byte {place}");
    }
    println!("{refused} deeds were refused");
}

#[test]
fn a_file_that_is_cut_empty_or_another_is_replaced() {
    let evening = Evening::whole();
    let truth = &evening.files[0];
    let mut torn = truth.clone();
    torn[8192..].fill(0);
    let mut others: Vec<Vec<u8>> = vec![
        Vec::new(),
        b"something else".to_vec(),
        vec![0; 50_000],
        torn,
    ];
    others.extend((1..12).map(|part| truth[..truth.len() * part / 12].to_vec()));
    for other in &others {
        let folder = evening.with(&[(0, other)]);
        let (library, trouble) = open(folder.path());
        assert!(
            matches!(trouble, Some(Trouble::LibraryRestored { .. })),
            "{trouble:?}"
        );
        assert_eq!(answers(&library, 6), evening.answers);

        // The same with a copy that is damaged: nobody needs to hear of it.
        let folder = evening.with(&[(1, other), (2, other)]);
        assert_eq!(answers(&quiet(folder.path()), 6), evening.answers);

        // Both at once: the copy of the day helps.
        let folder = evening.with(&[(0, other), (1, other)]);
        let (library, trouble) = open(folder.path());
        assert!(
            matches!(trouble, Some(Trouble::LibraryRestored { .. })),
            "{trouble:?}"
        );
        assert!(library.is_swiped(&id(4)).is_ok());
    }
    // A file that is gone is no wish to begin again.
    let folder = evening.with(&[]);
    fs::remove_file(folder.path().join(FILES[0])).unwrap();
    let (library, trouble) = open(folder.path());
    assert!(
        matches!(trouble, Some(Trouble::LibraryRestored { .. })),
        "{trouble:?}"
    );
    assert_eq!(answers(&library, 6), evening.answers);
}

#[test]
fn a_restored_library_says_from_when_its_copy_is() {
    let folder = tempdir().unwrap();
    drop(quiet(folder.path()));
    for name in &FILES[..2] {
        fs::write(folder.path().join(name), "damaged").unwrap();
    }
    let (_, trouble) = Library::open(folder.path(), at(60)).unwrap();
    assert_eq!(trouble, Some(Trouble::LibraryRestored { copy: at(0) }));
}

#[test]
fn when_everything_is_damaged_it_touches_nothing_and_says_so() {
    let evening = Evening::whole();
    let bad = b"damaged".as_slice();
    let folder = evening.with(&[(0, bad), (1, bad), (2, bad)]);
    let opened = Library::open(folder.path(), at(0)).map(drop);
    assert_eq!(opened, Err(Trouble::LibraryDamaged));
    for name in FILES {
        assert_eq!(fs::read(folder.path().join(name)).unwrap(), bad);
    }
}

#[test]
fn the_copy_of_the_day_is_made_once_a_day() {
    let folder = tempdir().unwrap();
    let day = || fs::read(folder.path().join(FILES[2])).unwrap();
    let library = quiet(folder.path());
    let first = day();
    library.follow(&channel(1), at(1)).unwrap();
    drop(library);
    drop(Library::open(folder.path(), at(23 * 60)).unwrap());
    assert!(day() == first, "it was replaced on the same day");
    drop(Library::open(folder.path(), at(24 * 60)).unwrap());
    assert!(day() != first, "it was not replaced on the next day");
}

#[test]
fn without_the_rights_it_says_so_and_loses_nothing() {
    let evening = Evening::whole();
    let set =
        |path: &Path, mode| fs::set_permissions(path, fs::Permissions::from_mode(mode)).unwrap();
    let probe = tempdir().unwrap();
    set(probe.path(), 0o500);
    assert!(
        fs::write(probe.path().join("x"), "").is_err(),
        "root ignores rights, so this proves nothing"
    );

    // Each row: what loses which rights.
    for (name, mode) in [
        ("", 0o000),
        (FILES[0], 0o000),
        (FILES[0], 0o400),
        ("library.lock", 0o000),
    ] {
        let folder = evening.with(&[]);
        drop(quiet(folder.path()));
        let path = if name.is_empty() {
            folder.path().to_owned()
        } else {
            folder.path().join(name)
        };
        let before = fs::metadata(&path).unwrap().permissions().mode();
        set(&path, mode);
        let opened = Library::open(folder.path(), at(0)).map(drop);
        assert!(
            matches!(opened, Err(Trouble::Disk { .. })),
            "{name} {mode:o}: {opened:?}"
        );
        set(&path, before);
        assert_eq!(
            answers(&quiet(folder.path()), 6),
            evening.answers,
            "{name} {mode:o}"
        );
    }

    // The folder can be read and not written: what he did is there, and a new deed is refused.
    for already_open in [true, false] {
        let folder = evening.with(&[]);
        let library = quiet(folder.path());
        let library = if already_open {
            set(folder.path(), 0o500);
            library
        } else {
            drop(library);
            set(folder.path(), 0o500);
            quiet(folder.path())
        };
        for number in [0, 9, 10] {
            let result = deed(&library, number).and_then(|()| library.forget(&id(2)));
            assert!(
                matches!(result, Err(Trouble::Disk { .. })),
                "{number}: {result:?}"
            );
        }
        assert_eq!(answers(&library, 6), evening.answers);
        set(folder.path(), 0o700);
        library.swipe_away(&id(5)).unwrap();
        drop(library);
        assert!(quiet(folder.path()).is_swiped(&id(5)).unwrap());
    }

    // A copy that nobody can read is made again.
    let folder = evening.with(&[]);
    set(&folder.path().join(FILES[1]), 0o000);
    assert_eq!(answers(&quiet(folder.path()), 6), evening.answers);
    assert!(fs::read(folder.path().join(FILES[1])).unwrap() == evening.files[0]);

    // The place of the folder is taken by a file.
    let folder = tempdir().unwrap();
    fs::write(folder.path().join("taken"), "").unwrap();
    let opened = Library::open(&folder.path().join("taken"), at(0)).map(drop);
    assert!(matches!(opened, Err(Trouble::Disk { .. })), "{opened:?}");
}

#[test]
fn of_many_starts_at_once_one_gets_the_library() {
    for _ in 0..20 {
        let folder = tempdir().unwrap();
        let start = std::sync::Barrier::new(8);
        let opened: Vec<_> = thread::scope(|threads| {
            let starts: Vec<_> = (0..8)
                .map(|_| {
                    threads.spawn(|| {
                        start.wait();
                        Library::open(folder.path(), at(0))
                    })
                })
                .collect();
            starts
                .into_iter()
                .map(|start| start.join().unwrap())
                .collect()
        });
        let refused = |opened: &Result<_, _>| matches!(opened, Err(Trouble::LibraryInUse));
        assert_eq!(opened.iter().filter(|opened| opened.is_ok()).count(), 1);
        assert_eq!(opened.iter().filter(|opened| refused(opened)).count(), 7);
    }
}

/// The app starts yt-dlp and closes later. The new process has everything that is open here until
/// its own program begins.
#[test]
fn a_process_that_starts_while_the_app_closes_does_not_keep_the_library() {
    let folder = tempdir().unwrap();
    let closed = AtomicBool::new(false);
    thread::scope(|threads| {
        for _ in 0..3 {
            threads.spawn(|| {
                while !closed.load(Ordering::Relaxed) {
                    Command::new("true").status().unwrap();
                }
            });
        }
        let opened = (0..300).try_for_each(|_| Library::open(folder.path(), at(0)).map(drop));
        closed.store(true, Ordering::Relaxed);
        assert_eq!(opened, Ok(()));
    });
}

#[test]
fn a_killed_app_does_not_keep_the_library() {
    let folder = tempdir().unwrap();
    let strace = ["-o", "/dev/null", "-e", "inject=fsync:signal=KILL:when=30"];
    let status = Play::Evening.run(folder.path(), &strace);
    assert_eq!(status.code(), None);
    drop(quiet(folder.path()));
}
