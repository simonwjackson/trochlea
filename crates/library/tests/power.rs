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
    collections::BTreeMap,
    fs,
    path::Path,
    sync::atomic::{AtomicUsize, Ordering},
    thread,
};

use common::tempdir;
use evening::{CHANGES, check_after, evening, states, step};

/// Not a test. The test below records it.
#[test]
#[ignore = "started by the other test"]
fn an_evening() {
    evening::play();
}

/// One call, as far as the disk cares.
#[derive(Debug)]
enum Call {
    Make(String),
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
    Sync(String),
    SyncFolder,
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

fn last_name(path: &str) -> String {
    let path = String::from_utf8(unhex(path)).unwrap();
    path.rsplit('/').next().unwrap().to_owned()
}

fn read_calls(log: &str, folder: &Path) -> Vec<Call> {
    let folder = folder.file_name().unwrap().to_str().unwrap();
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
            (
                number.to_owned(),
                last_name(path.split_once('>').unwrap().0),
            )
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
                    calls.push(Call::Make(last_name(quoted[0])));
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
            "unlink" | "unlinkat" => calls.push(Call::Remove(last_name(quoted[0]))),
            "rename" | "renameat" | "renameat2" => calls.push(Call::Rename {
                from: last_name(quoted[0]),
                to: last_name(quoted[1]),
            }),
            "fsync" | "fdatasync" => {
                let name = open.unwrap().1;
                calls.push(if name == folder {
                    Call::SyncFolder
                } else {
                    Call::Sync(name)
                });
            }
            "mkdir" | "mkdirat" => calls.push(Call::Done),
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
    done: usize,
}

fn put(into: &mut Vec<u8>, at: usize, bytes: &[u8]) {
    if into.len() < at + bytes.len() {
        into.resize(at + bytes.len(), 0);
    }
    into[at..at + bytes.len()].copy_from_slice(bytes);
}

impl Disk {
    fn take(&mut self, call: &Call) {
        match call {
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
            Call::Sync(name) => {
                let file = &mut self.files[self.names[name]];
                file.synced = file.now.clone();
                file.waiting.clear();
            }
            Call::SyncFolder => self.synced_names = self.names.clone(),
            Call::Done => self.done += 1,
        }
    }

    /// One way in which the disk can be after the power went. The bits of `chance` say which of
    /// the waiting writes arrived. A write can arrive in part: a disk writes 512 bytes at a time.
    fn after_the_cut(&self, new_names: bool, mut chance: u64) -> Vec<(String, Vec<u8>)> {
        let names = if new_names {
            &self.names
        } else {
            &self.synced_names
        };
        let mut files = Vec::new();
        for (name, number) in names {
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
            files.push((name.clone(), bytes));
        }
        files
    }
}

#[test]
fn a_power_cut_at_any_moment_loses_no_deed_that_was_saved() {
    let states = states();
    let (folder, log) = (tempdir().unwrap(), tempdir().unwrap());
    let log = log.path().join("calls");
    let trace = format!("trace={CHANGES},openat,?mkdir,?mkdirat");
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
    assert_eq!(evening(folder.path(), &strace).code(), Some(0));
    let calls = read_calls(&fs::read_to_string(&log).unwrap(), folder.path());

    let mut disk = Disk::default();
    let mut disks = vec![disk.clone()];
    for call in &calls {
        disk.take(call);
        disks.push(disk.clone());
    }
    assert_eq!(disk.done, evening::DEEDS as usize);
    // The recording is complete: the disk with everything on it equals the real one.
    for name in evening::FILES {
        let real = fs::read(folder.path().join(name)).unwrap();
        assert!(
            disk.files[disk.names[name]].now == real,
            "{name} was recorded wrong"
        );
    }

    // Nothing that waited arrived, all of it, and three mixtures.
    let chances = [
        0,
        u64::MAX,
        0x5555_5555_5555_5555,
        0x9e37_79b9_7f4a_7c15,
        0xc2b2_ae3d_27d4_eb4f,
    ];
    let next = AtomicUsize::new(0);
    let cuts = AtomicUsize::new(0);
    thread::scope(|threads| {
        for _ in 0..4 {
            threads.spawn(|| {
                while let Some(disk) = disks.get(next.fetch_add(step(), Ordering::Relaxed)) {
                    for (new_names, chance) in [false, true]
                        .into_iter()
                        .flat_map(|names| chances.map(|chance| (names, chance)))
                    {
                        let folder = tempdir().unwrap();
                        for (name, bytes) in disk.after_the_cut(new_names, chance) {
                            fs::write(folder.path().join(name), bytes).unwrap();
                        }
                        for number in 0..disk.done {
                            fs::create_dir(folder.path().join(format!("done-{number}"))).unwrap();
                        }
                        let allowed: Vec<_> = states.iter().skip(disk.done).take(2).collect();
                        let harm = format!("after deed {}, {new_names} {chance:x}", disk.done);
                        check_after(folder.path(), &harm, &allowed);
                        cuts.fetch_add(1, Ordering::Relaxed);
                    }
                }
            });
        }
    });
    println!(
        "{} power cuts after {} calls",
        cuts.into_inner(),
        calls.len()
    );
}
