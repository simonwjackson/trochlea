//! Moving whole files so that a kill or a power cut leaves the old one or the new one.

use std::{
    fs::{self, DirBuilder, File, FileTimes, OpenOptions},
    io::{self, ErrorKind, Read, Write},
    os::unix::fs::{DirBuilderExt, OpenOptionsExt},
    path::{Path, PathBuf},
    time::SystemTime,
};

/// Only he can read what he did, also when others have a login on the same computer (D58).
const HIS_FILE: u32 = 0o600;
const HIS_FOLDER: u32 = 0o700;

pub(crate) fn make_folder(folder: &Path) -> io::Result<()> {
    DirBuilder::new()
        .recursive(true)
        .mode(HIS_FOLDER)
        .create(folder)
}

/// Opens a file for writing, and makes it when it is missing. What is in it stays.
pub(crate) fn open_his(path: &Path) -> io::Result<File> {
    OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(false)
        .mode(HIS_FILE)
        .open(path)
}

/// The name with something behind it, such as `library.db-journal`.
pub(crate) fn beside(path: &Path, ending: &str) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(ending);
    PathBuf::from(name)
}

/// Makes `to` a copy of `from` in one step, with the time `saved`.
///
/// The bytes go through memory on purpose. `fs::copy` lets some file systems share the blocks
/// between both files, and then one bad spot on the disk damages the file and its copy.
pub(crate) fn replace(from: &Path, to: &Path, saved: Option<SystemTime>) -> io::Result<()> {
    let bytes = fs::read(from)?;
    let new = beside(to, ".new");
    let written = (|| {
        let mut file = open_his(&new)?;
        file.set_len(0)?;
        file.write_all(&bytes)?;
        if let Some(saved) = saved {
            file.set_times(FileTimes::new().set_modified(saved))?;
        }
        file.sync_all()
    })();
    if let Err(why) = written {
        remove(&new)?;
        return Err(why);
    }
    // SQLite would play an old journal back into the new file.
    remove(&beside(to, "-journal"))?;
    fs::rename(&new, to)?;
    sync_folder_of(to)
}

/// Removes a file. One that is not there is fine.
pub(crate) fn remove(path: &Path) -> io::Result<()> {
    match fs::remove_file(path) {
        Err(why) if why.kind() == ErrorKind::NotFound => Ok(()),
        result => result,
    }
}

/// Moves files into a new folder beside them, and gives that folder. Nothing in there is replaced.
///
/// When a move fails, the ones before it are done. The next call takes the same folder, because
/// it has nothing of the rest, and so all of them end up together.
pub(crate) fn set_aside(folder: &Path, name: &str, files: &[PathBuf]) -> io::Result<PathBuf> {
    let there = |path: &PathBuf| fs::symlink_metadata(path).is_ok();
    let files: Vec<_> = files.iter().filter(|file| there(file)).collect();
    let target = |aside: &Path, file: &Path| file.file_name().map(|name| aside.join(name));
    let names = std::iter::once(name.to_owned()).chain((2..).map(|n| format!("{name}-{n}")));
    for name in names {
        let aside = folder.join(name);
        match DirBuilder::new().mode(HIS_FOLDER).create(&aside) {
            Ok(()) => {}
            Err(why) if why.kind() == ErrorKind::AlreadyExists => {
                let taken = |file: &&PathBuf| target(&aside, file).is_none_or(|new| there(&new));
                if !aside.is_dir() || files.iter().any(taken) {
                    continue;
                }
            }
            Err(why) => return Err(why),
        }
        for file in &files {
            if let Some(new) = target(&aside, file) {
                fs::rename(file, new)?;
            }
        }
        // The new names are certain before the old ones are gone for certain.
        File::open(&aside)?.sync_all()?;
        sync_folder_of(&aside)?;
        return Ok(aside);
    }
    Err(ErrorKind::AlreadyExists.into())
}

/// Without this, a power cut can bring a removed or renamed file back.
pub(crate) fn sync_folder_of(path: &Path) -> io::Result<()> {
    path.parent()
        .map_or(Ok(()), |folder| File::open(folder)?.sync_all())
}

/// Whether two files exist and hold the same bytes.
pub(crate) fn same_bytes(one: &Path, other: &Path) -> io::Result<bool> {
    let (mut one, mut other) = match (File::open(one), File::open(other)) {
        (Ok(one), Ok(other)) => (one, other),
        (Err(why), _) | (_, Err(why)) if why.kind() == ErrorKind::NotFound => return Ok(false),
        (Err(why), _) | (_, Err(why)) => return Err(why),
    };
    if one.metadata()?.len() != other.metadata()?.len() {
        return Ok(false);
    }
    let (mut left, mut right) = (vec![0; 1 << 16], vec![0; 1 << 16]);
    loop {
        let read = one.read(&mut left)?;
        if read == 0 {
            return Ok(true);
        }
        other.read_exact(&mut right[..read])?;
        if left[..read] != right[..read] {
            return Ok(false);
        }
    }
}
