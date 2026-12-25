//! Files that are the old one or the new one, whenever the app is killed.

use std::{
    fs::{self, File, OpenOptions},
    io::{self, ErrorKind, Write},
    os::unix::fs::OpenOptionsExt,
    path::Path,
};

use serde::{Serialize, de::DeserializeOwned};
use trochlea_core::Trouble;

pub(crate) fn refused(why: &impl ToString) -> Trouble {
    Trouble::Disk {
        why: why.to_string(),
    }
}

/// Puts this in the place of a file, in one step.
pub(crate) fn replace(file: &Path, what: &impl Serialize) -> Result<(), Trouble> {
    let beside = file.with_extension("next");
    let write = || {
        let bytes = serde_json::to_vec(what)?;
        let mut new = OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .mode(0o600)
            .open(&beside)?;
        new.write_all(&bytes)?;
        new.sync_all()?;
        fs::rename(&beside, file)?;
        // Without this, a power cut can bring the old name back.
        file.parent()
            .map_or(Ok(()), |folder| File::open(folder)?.sync_all())
    };
    write().map_err(|why: io::Error| {
        // Half a file takes up room, and it may name what he deletes later.
        let _ = fs::remove_file(&beside);
        refused(&why)
    })
}

/// `None` when it is missing, damaged, or of another form.
pub(crate) fn read<T: DeserializeOwned>(file: &Path) -> Option<T> {
    let bytes = fs::read(file).ok()?;
    serde_json::from_slice(&bytes)
        .inspect_err(|why| tracing::warn!(%why, "a file of the app cannot be read"))
        .ok()
}

/// Removes a file or a whole folder. One that is not there is fine.
pub(crate) fn remove(path: &Path) -> Result<(), Trouble> {
    let is_folder = fs::symlink_metadata(path).is_ok_and(|about| about.is_dir());
    let removed = if is_folder {
        fs::remove_dir_all(path)
    } else {
        fs::remove_file(path)
    };
    match removed {
        Err(why) if why.kind() != ErrorKind::NotFound => Err(refused(&why)),
        _ => Ok(()),
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn a_file_that_cannot_be_written_leaves_the_old_one_and_no_half() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("today.json");
        replace(&file, &["old"]).unwrap();
        // A folder stands where the new file has to go first.
        fs::create_dir(folder.path().join("today.next")).unwrap();
        assert!(matches!(
            replace(&file, &["new"]),
            Err(Trouble::Disk { .. })
        ));
        assert_eq!(read::<Vec<String>>(&file).unwrap(), ["old"]);
    }

    #[test]
    fn a_damaged_file_is_a_missing_one() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("today.json");
        assert_eq!(read::<Vec<String>>(&file), None);
        fs::write(&file, "[\"hal").unwrap();
        assert_eq!(read::<Vec<String>>(&file), None);
        remove(&file).unwrap();
        remove(&file).unwrap();
    }
}
