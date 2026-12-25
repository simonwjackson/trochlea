//! The pictures, prepared once and kept beside each other: one folder for each video.
//!
//! A folder appears in one step, so a killed app leaves whole ones. They are in the cache, and only those of the page of
//! the day and of New stay there. Everything else he looked at goes with the next sweep.

use std::{
    collections::BTreeSet,
    fs,
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex, MutexGuard, PoisonError,
        atomic::{AtomicU64, Ordering::Relaxed},
    },
};

use trochlea_core::{Trouble, VideoId};
use trochlea_pictures::Finder;
use trochlea_screens::messages::Picture;
use trochlea_youtube::YouTube;

use crate::{
    disk::{self, refused},
    folders::make,
};

const KNOWN: &str = "known.json";

#[derive(Debug)]
pub struct Album {
    folder: PathBuf,
    /// The two small models. They take memory, so nobody keeps them who does not work with them.
    finder: Mutex<Option<Arc<Finder>>>,
    /// Pictures that went while this app runs. One that is being made just then must not come back.
    gone: Mutex<Vec<VideoId>>,
    next: AtomicU64,
}

fn held<T>(what: &Mutex<T>) -> MutexGuard<'_, T> {
    what.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Album {
    /// Only one app may have a folder. What a killed one left half done goes.
    pub fn open(folder: &Path) -> Self {
        for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
            // An id of a video has no dot.
            if entry.file_name().to_string_lossy().contains('.')
                && let Err(why) = disk::remove(&entry.path())
            {
                tracing::warn!(%why, "half a picture stays");
            }
        }
        Self {
            folder: folder.to_owned(),
            finder: Mutex::default(),
            gone: Mutex::default(),
            next: AtomicU64::new(0),
        }
    }

    /// The models, read when somebody needs them.
    pub fn finder(&self) -> Result<Arc<Finder>, Trouble> {
        let mut finder = held(&self.finder);
        if let Some(finder) = &*finder {
            return Ok(finder.clone());
        }
        let new = Arc::new(Finder::new()?);
        *finder = Some(new.clone());
        Ok(new)
    }

    /// Nobody needs the models for a while.
    pub fn rest(&self) {
        *held(&self.finder) = None;
    }

    pub fn get(&self, video: &VideoId) -> Option<Picture> {
        let folder = self.folder.join(video.as_str());
        let file = folder.join(KNOWN);
        // Most pictures of a long page are not there yet, and that is nothing to write down.
        let known = file.is_file().then(|| disk::read(&file))??;
        Some(Picture { folder, known })
    }

    /// The picture of a video: the one that is there, or a new one.
    pub fn make(&self, video: &VideoId, youtube: &YouTube) -> Result<Picture, Trouble> {
        if let Some(there) = self.get(video) {
            return Ok(there);
        }
        let before = held(&self.gone).len();
        let jpeg = youtube.thumbnail(video)?;
        let number = self.next.fetch_add(1, Relaxed);
        let beside = self.folder.join(format!("{}.{number}", video.as_str()));
        let made = self
            .prepare(&beside, &jpeg)
            .and_then(|()| self.place(&beside, video, before));
        if made.is_err() {
            // Nobody looks into it, and the next start takes it away when this does not.
            let _ = disk::remove(&beside);
        }
        made
    }

    fn prepare(&self, folder: &Path, jpeg: &[u8]) -> Result<(), Trouble> {
        make(folder)?;
        let thumbnail = folder.join("thumbnail.jpg");
        fs::write(&thumbnail, jpeg).map_err(|why| refused(&why))?;
        let known = self.finder()?.prepare(&thumbnail, folder)?;
        disk::remove(&thumbnail)?;
        // The last one: a folder without it does not count.
        disk::replace(&folder.join(KNOWN), &known)
    }

    fn place(&self, beside: &Path, video: &VideoId, before: usize) -> Result<Picture, Trouble> {
        let gone = held(&self.gone);
        if gone[before..].contains(video) {
            return Err(Trouble::NotFound);
        }
        let folder = self.folder.join(video.as_str());
        if fs::rename(beside, &folder).is_err() {
            // Somebody else was faster, or half of an old one is in the way.
            if self.get(video).is_none() {
                disk::remove(&folder)?;
                fs::rename(beside, &folder).map_err(|why| refused(&why))?;
            } else {
                disk::remove(beside)?;
            }
        }
        drop(gone);
        self.get(video)
            .ok_or_else(|| refused(&"a picture is gone at once"))
    }

    /// Takes the picture of a video away, also one that is being made now.
    ///
    /// # Errors
    /// [`Trouble::Disk`] when a part of it may be left.
    pub fn forget(&self, video: &VideoId) -> Result<(), Trouble> {
        let mut gone = held(&self.gone);
        gone.push(video.clone());
        disk::remove(&self.folder.join(video.as_str()))
    }

    /// Takes away everything that is not one of these.
    pub fn keep_only(&self, these: &BTreeSet<VideoId>) {
        for entry in fs::read_dir(&self.folder).into_iter().flatten().flatten() {
            let name = entry.file_name();
            let name = name.to_string_lossy();
            let stays =
                name.contains('.') || VideoId::new(&*name).is_ok_and(|id| these.contains(&id));
            if !stays && let Err(why) = disk::remove(&entry.path()) {
                tracing::warn!(%why, "an old picture stays");
            }
        }
    }
}
