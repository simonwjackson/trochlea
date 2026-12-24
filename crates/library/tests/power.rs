//! What he did survives an empty battery.
//!
//! A killed app loses nothing that it gave to the system. A power cut does: what was not synced is
//! there, or not, or half. This records every call of an evening, builds the disk as it can be
//! after each of them, and opens the library on it.

#![allow(clippy::unwrap_used)]

mod common;
#[path = "common/evening.rs"]
mod evening;

use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::Path,
    sync::atomic::{AtomicUsize, Ordering},
    thread,
};

use common::tempdir;
use evening::{CHANGES, Play, check_after, step};

/// Not a test. The test below records it.
#[test]
#[ignore = "started by the other test"]
fn an_evening() {
    evening::play();
}

/// One call, as far as the disk cares. A name is the way from the folder of the library, and the
/// folder itself has an empty one.
#[derive(Debug)]
enum Call {
    Make(String),
    MakeFolder(String),
    Write {
        name: String,
        at: usize,
        bytes: Vec<u8>,
    },
    Cut {
        name: String,
        length: usize,
    },
    Remove(String),
    Rename {
        from: String,
        to: String,
    },
    /// A file or a folder. The names in a folder are synced with the folder.
    Sync(String),
    /// The evening was told that one more deed is saved.
    Done,
}

/// Text as `strace -xx` writes it.
fn unhex(text: &str) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(text.len() / 4);
    let mut rest = text.as_bytes();
    while let Some(first) = rest.first() {
        if rest.starts_with(b"\\x") {
            let digits = std::str::from_utf8(&rest[2..4]).unwrap();
            bytes.push(u8::from_str_radix(digits, 16).unwrap());
            rest = &rest[4..];
        } else {
            bytes.push(*first);
            rest = &rest[1..];
        }
    }
    bytes
}

fn read_calls(log: &str, folder: &Path) -> Vec<Call> {
    let folder = folder.to_str().unwrap();
    let inside = |path: &str| {
        let path = String::from_utf8(unhex(path)).unwrap();
        let name = path.strip_prefix(folder);
        name.map(|name| name.trim_start_matches('/').to_owned())
    };
    // Only paths in the folder are recorded.
    let name_of = |path: &str| inside(path).unwrap();
    // Where the next `write` goes, for each number of an open file.
    let mut places: BTreeMap<String, usize> = BTreeMap::new();
    let mut calls = Vec::new();
    for line in log.lines() {
        let Some((_, call)) = line.split_once(' ') else {
            continue;
        };
        let Some((name, rest)) = call.trim_start().split_once('(') else {
            continue;
        };
        let Some((arguments, result)) = rest.rsplit_once(" = ") else {
            continue;
        };
        if result.starts_with('-') {
            continue;
        }
        let quoted: Vec<&str> = arguments.split('"').skip(1).step_by(2).collect();
        // `4</folder/library.db>` is the open file with the number 4.
        let open = arguments.split_once('<').map(|(number, path)| {
            let name = inside(path.split_once('>').unwrap().0);
            (number.to_owned(), name.unwrap_or_default())
        });
        let last = || {
            arguments
                .trim_end_matches(')')
                .rsplit(", ")
                .next()
                .unwrap()
                .trim()
        };
        match name {
            "openat" => {
                let number = result.split('<').next().unwrap().to_owned();
                places.insert(number, 0);
                if arguments.contains("O_CREAT") {
                    calls.push(Call::Make(name_of(quoted[0])));
                }
            }
            "pwrite64" => {
                let (at, bytes) = (last().parse().unwrap(), unhex(quoted[0]));
                calls.push(Call::Write {
                    name: open.unwrap().1,
                    at,
                    bytes,
                });
            }
            "write" => {
                let (number, name) = open.unwrap();
                let bytes = unhex(quoted[0]);
                let at = places.get_mut(&number).unwrap();
                calls.push(Call::Write {
                    name,
                    at: *at,
                    bytes: bytes.clone(),
                });
                *at += bytes.len();
            }
            "ftruncate" => {
                let length = last().parse().unwrap();
                calls.push(Call::Cut {
                    name: open.unwrap().1,
                    length,
                });
            }
            "unlink" | "unlinkat" => calls.push(Call::Remove(name_of(quoted[0]))),
            "rename" | "renameat" | "renameat2" => calls.push(Call::Rename {
                from: name_of(quoted[0]),
                to: name_of(quoted[1]),
            }),
            "fsync" | "fdatasync" => calls.push(Call::Sync(open.unwrap().1)),
            "mkdir" | "mkdirat" => {
                let name = name_of(quoted[0]);
                calls.push(if name.starts_with("done-") {
                    Call::Done
                } else {
                    Call::MakeFolder(name)
                });
            }
            other => panic!("{other} is not known here"),
        }
    }
    calls
}

#[derive(Clone, Debug, Default)]
struct OnDisk {
    /// What a reader sees while the power is on.
    now: Vec<u8>,
    /// What is certain after the last sync.
    synced: Vec<u8>,
    /// What came after it.
    waiting: Vec<(usize, Vec<u8>)>,
}

/// A disk that only keeps for certain what was synced. The names in a folder are synced apart
/// from the files.
#[derive(Clone, Debug, Default)]
struct Disk {
    files: Vec<OnDisk>,
    names: BTreeMap<String, usize>,
    synced_names: BTreeMap<String, usize>,
    folders: BTreeSet<String>,
    synced_folders: BTreeSet<String>,
    done: usize,
}

fn folder_of(name: &str) -> &str {
    name.rsplit_once('/').map_or("", |(folder, _)| folder)
}

fn put(into: &mut Vec<u8>, at: usize, bytes: &[u8]) {
    if into.len() < at + bytes.len() {
        into.resize(at + bytes.len(), 0);
    }
    into[at..at + bytes.len()].copy_from_slice(bytes);
}

impl Disk {
    /// The files that were there long before.
    fn with(files: &[(&str, &[u8])]) -> Self {
        let mut disk = Self::default();
        for (number, (name, bytes)) in files.iter().enumerate() {
            disk.names.insert((*name).to_owned(), number);
            disk.files.push(OnDisk {
                now: bytes.to_vec(),
                synced: bytes.to_vec(),
                waiting: Vec::new(),
            });
        }
        disk.synced_names = disk.names.clone();
        disk
    }

    fn sync(&mut self, name: &str) {
        if let Some(number) = self.names.get(name) {
            let file = &mut self.files[*number];
            file.synced = file.now.clone();
            file.waiting.clear();
            return;
        }
        self.synced_names
            .retain(|other, _| folder_of(other) != name);
        let now = self
            .names
            .iter()
            .filter(|(other, _)| folder_of(other) == name);
        self.synced_names
            .extend(now.map(|(name, file)| (name.clone(), *file)));
        if name.is_empty() {
            self.synced_folders = self.folders.clone();
        }
    }

    fn take(&mut self, call: &Call) {
        match call {
            Call::MakeFolder(name) => drop(self.folders.insert(name.clone())),
            Call::Make(name) => {
                if !self.names.contains_key(name) {
                    self.names.insert(name.clone(), self.files.len());
                    self.files.push(OnDisk::default());
                }
            }
            Call::Write { name, at, bytes } => {
                let file = &mut self.files[self.names[name]];
                put(&mut file.now, *at, bytes);
                file.waiting.push((*at, bytes.clone()));
            }
            Call::Cut { name, length } => {
                let file = &mut self.files[self.names[name]];
                assert!(
                    *length == 0 && file.synced.is_empty(),
                    "only new files are cut so far"
                );
                file.now.clear();
                file.waiting.clear();
            }
            Call::Remove(name) => drop(self.names.remove(name)),
            Call::Rename { from, to } => {
                let file = self.names.remove(from).unwrap();
                self.names.insert(to.clone(), file);
            }
            Call::Sync(name) => self.sync(name),
            Call::Done => self.done += 1,
        }
    }

    /// One way in which the disk can be after the power went. The bits of `chance` say which of
    /// the waiting writes arrived. A write can arrive in part: a disk writes 512 bytes at a time.
    fn after_the_cut(&self, new_names: bool, mut chance: u64, to: &Path) {
        let (names, folders) = if new_names {
            (&self.names, &self.folders)
        } else {
            (&self.synced_names, &self.synced_folders)
        };
        for folder in folders {
            fs::create_dir(to.join(folder)).unwrap();
        }
        for (name, number) in names {
            // A folder that is lost takes with it what was in there.
            if !folder_of(name).is_empty() && !folders.contains(folder_of(name)) {
                continue;
            }
            let file = &self.files[*number];
            let mut bytes = file.synced.clone();
            for (at, waiting) in &file.waiting {
                for (part, sector) in waiting.chunks(512).enumerate() {
                    if chance & 1 == 1 {
                        put(&mut bytes, at + part * 512, sector);
                    }
                    chance = chance.rotate_right(1);
                }
            }
            fs::write(to.join(name), bytes).unwrap();
        }
    }
}

#[test]
fn a_power_cut_at_any_moment_loses_no_deed_that_was_saved() {
    for play in Play::ALL {
        cut_the_power(play);
    }
}

fn cut_the_power(play: Play) {
    let states = play.states();
    let (folder, log) = (tempdir().unwrap(), tempdir().unwrap());
    play.prepare(folder.path());
    let log = log.path().join("calls");
    let trace = format!("trace={CHANGES},openat");
    let strace = [
        "-o",
        log.to_str().unwrap(),
        "-y",
        "-xx",
        "-s",
        "1000000",
        "-e",
        &trace,
    ];
    assert_eq!(play.run(folder.path(), &strace).code(), Some(0));
    let calls = read_calls(&fs::read_to_string(&log).unwrap(), folder.path());

    let mut disk = Disk::with(&play.files());
    let mut disks = vec![disk.clone()];
    for call in &calls {
        disk.take(call);
        disks.push(disk.clone());
    }
    assert_eq!(disk.done, play.length());
    // The recording is complete: the disk with everything on it equals the real one.
    for (name, number) in &disk.names {
        let real = fs::read(folder.path().join(name)).unwrap();
        assert!(disk.files[*number].now == real, "{name} was recorded wrong");
    }
    let known = evening::FILES
        .iter()
        .all(|name| disk.names.contains_key(*name));
    assert!(known, "{:?}", disk.names);

    // Nothing that waited arrived, all of it, and three mixtures.
    let chances = [
        0,
        u64::MAX,
        0x5555_5555_5555_5555,
        0x9e37_79b9_7f4a_7c15,
        0xc2b2_ae3d_27d4_eb4f,
    ];
    let step = if play == Play::Evening {
        step()
    } else {
        step().min(3)
    };
    let next = AtomicUsize::new(0);
    let cuts = AtomicUsize::new(0);
    thread::scope(|threads| {
        for _ in 0..4 {
            threads.spawn(|| {
                while let Some(disk) = disks.get(next.fetch_add(step, Ordering::Relaxed)) {
                    for (new_names, chance) in [false, true]
                        .into_iter()
                        .flat_map(|names| chances.map(|chance| (names, chance)))
                    {
                        let folder = tempdir().unwrap();
                        disk.after_the_cut(new_names, chance, folder.path());
                        for number in 0..disk.done {
                            fs::create_dir(folder.path().join(format!("done-{number}"))).unwrap();
                        }
                        let allowed: Vec<_> = states.iter().skip(disk.done).take(2).collect();
                        let harm = format!("after deed {}, {new_names} {chance:x}", disk.done);
                        check_after(play, folder.path(), &harm, &allowed);
                        cuts.fetch_add(1, Ordering::Relaxed);
                    }
                }
            });
        }
    });
    println!(
        "{play:?}: {} power cuts after {} calls",
        cuts.into_inner(),
        calls.len()
    );
}
