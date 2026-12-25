//! The page of the day and the New page: what he sees, and what is on the disk.
//!
//! `today.json` always holds the newest set, whether he saw it or not, and it is replaced in one step. `new.json` is what
//! the next night starts from, so it is replaced only when the set of a night is in place.

use std::{
    collections::BTreeSet,
    path::PathBuf,
    sync::{Mutex, MutexGuard, PoisonError},
};

use jiff::Timestamp;
use trochlea_core::{DailySet, Day, Trouble, VideoId};
use trochlea_library::Library;
use trochlea_picks::{NewPage, Past, Tonight, forget, new_page};

use crate::{
    disk::{self, read, replace},
    folders::{Folders, make},
};

#[derive(Debug)]
pub struct Shelf {
    folders: Folders,
    /// Whoever changes a file holds this, and may wait for the library meanwhile. An import can keep it for seconds.
    changing: Mutex<()>,
    /// Only for a moment, because the middle asks for it too.
    held: Mutex<Held>,
}

#[derive(Debug)]
struct Held {
    /// What he sees.
    shown: Option<DailySet>,
    /// The set of a later day. It waits until he wants to see it (D48).
    next: Option<DailySet>,
    /// The New page of the last night, with what he put away since the app started: he may undo that (R2).
    new: NewPage,
    /// What the night that runs has found so far.
    tonight: Tonight,
    /// What he deleted since that night began. Its set may name it.
    deleted: Vec<VideoId>,
}

impl Held {
    const fn newest(&self) -> Option<&DailySet> {
        match &self.next {
            Some(next) => Some(next),
            None => self.shown.as_ref(),
        }
    }
}

impl Shelf {
    pub fn open(folders: &Folders) -> Self {
        let held = Held {
            shown: read(&folders.today()),
            next: None,
            new: read(&folders.new_page()).unwrap_or_default(),
            tonight: Tonight::default(),
            deleted: Vec::new(),
        };
        Self {
            folders: folders.clone(),
            changing: Mutex::default(),
            held: Mutex::new(held),
        }
    }

    fn changing(&self) -> MutexGuard<'_, ()> {
        self.changing.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn held(&self) -> MutexGuard<'_, Held> {
        self.held.lock().unwrap_or_else(PoisonError::into_inner)
    }

    // The page of the day.

    pub fn shown(&self) -> Option<DailySet> {
        self.held().shown.clone()
    }

    /// Whether the set of a later day waits.
    pub fn has_next(&self) -> bool {
        self.held().next.is_some()
    }

    /// He wants to see it.
    pub fn show_next(&self) {
        let mut held = self.held();
        if let Some(next) = held.next.take() {
            held.shown = Some(next);
        }
    }

    /// The day of the newest set.
    pub fn day(&self) -> Option<Day> {
        self.held().newest().map(|set| set.day)
    }

    /// A video of the newest set that surely plays, to try a new yt-dlp with.
    pub fn one_that_plays(&self) -> Option<VideoId> {
        let held = self.held();
        let twelve = held.newest().into_iter().flat_map(|set| &set.twelve);
        let mut plays = twelve.filter(|pick| pick.playable == trochlea_core::Playable::Yes);
        plays.next().map(|pick| pick.video.id.clone())
    }

    /// Whether one of the pages offers this video. Its picture belongs to the page then, and says nothing about him.
    pub fn offers(&self, video: &VideoId) -> bool {
        self.offered().contains(video)
    }

    /// Everything on the pages.
    pub fn offered(&self) -> BTreeSet<VideoId> {
        let held = self.held();
        let sets = held.shown.iter().chain(&held.next);
        let picks = sets.flat_map(|set| set.twelve.iter().chain(&set.more));
        let picks = picks.map(|pick| pick.video.id.clone());
        let new = held.new.cards.iter().map(|card| card.video.id.clone());
        picks.chain(new).collect()
    }

    // The New page.

    /// The New page as it is now (D43, D52). While a night runs, with what it found already.
    ///
    /// # Errors
    /// When the library cannot be read.
    pub fn new_page(&self, library: &Library, now: Timestamp) -> Result<NewPage, Trouble> {
        let (new, tonight) = {
            let held = self.held();
            (held.new.clone(), held.tonight.clone())
        };
        new_page(&new, &tonight, library, now)
    }

    /// He watched a video, put one away, or left a channel. The file must not say anything about it any more.
    ///
    /// # Errors
    /// When the library cannot be read, or the disk refuses.
    pub fn renew(&self, library: &Library, now: Timestamp) -> Result<(), Trouble> {
        let _changing = self.changing();
        let new = self.held().new.clone();
        // Without what this night found: until its set is in place, the night needs the page from before it.
        let page = new_page(&new, &Tonight::default(), library, now)?;
        let file = self.folders.new_page();
        if read::<NewPage>(&file).unwrap_or_default() == page {
            return Ok(());
        }
        replace(&file, &page)
    }

    // The night.

    /// The folder in which the night keeps its answers. It stays until the night is done, also when the app is killed.
    pub fn night_folder(&self) -> PathBuf {
        self.folders.night()
    }

    /// Whether a night is not done yet. Its set can be in place already.
    pub fn is_night_open(&self) -> bool {
        self.folders.night().is_dir()
    }

    /// The night begins, or goes on. Gives the New page from before it.
    ///
    /// # Errors
    /// [`Trouble::Disk`] when it has no folder.
    pub fn begin_night(&self) -> Result<NewPage, Trouble> {
        make(&self.folders.night())?;
        let mut held = self.held();
        held.deleted.clear();
        Ok(held.new.clone())
    }

    pub fn found_tonight(&self, tonight: Tonight) {
        self.held().tonight = tonight;
    }

    /// The new set takes the place of the old one, in one step.
    ///
    /// # Errors
    /// [`Trouble::Disk`]. Then the old one is still there.
    pub fn place(&self, mut set: DailySet) -> Result<(), Trouble> {
        let _changing = self.changing();
        // The pictures took a while, and the set was made before them.
        let deleted = self.held().deleted.clone();
        for video in &deleted {
            forget(video, &self.folders.night(), Some(&mut set))?;
        }
        replace(&self.folders.today(), &set)?;
        let mut held = self.held();
        if held.shown.is_none() {
            held.shown = Some(set);
        } else {
            held.next = Some(set);
        }
        Ok(())
    }

    /// The set is in place, so the New page follows, and what the night kept goes.
    ///
    /// # Errors
    /// [`Trouble::Disk`]. The same call again goes on.
    pub fn end_night(&self, library: &Library, now: Timestamp) -> Result<(), Trouble> {
        let _changing = self.changing();
        let page = self.new_page(library, now)?;
        replace(&self.folders.new_page(), &page)?;
        let mut held = self.held();
        held.new = page;
        held.tonight = Tonight::default();
        drop(held);
        disk::remove(&self.folders.night())
    }

    // Forgetting.

    /// Call this before `forget` of the library. A video that New does not show, because he watched it, must not come
    /// back to it only because the library knows nothing of it any more.
    ///
    /// # Errors
    /// When the library cannot be read.
    pub fn before_forget(&self, video: &VideoId, library: &Library) -> Result<(), Trouble> {
        let _changing = self.changing();
        if library.is_done_with(video)? {
            let mut held = self.held();
            held.new.cards.retain(|card| card.video.id != *video);
            for asked in &mut held.tonight.asked {
                asked.videos.retain(|card| card.video.id != *video);
            }
        }
        Ok(())
    }

    /// Takes a video out of everything that a night wrote, and out of the reasons of the page (D31). Call it after
    /// `forget` of the library. It may be called again.
    ///
    /// # Errors
    /// [`Trouble::Disk`] when a trace may be left.
    pub fn forget(&self, video: &VideoId) -> Result<(), Trouble> {
        let _changing = self.changing();
        let night = self.folders.night();
        self.held().deleted.push(video.clone());
        forget(video, &night, None)?;
        let mut held = self.held();
        let Held { shown, next, .. } = &mut *held;
        for set in [shown, next].into_iter().flatten() {
            forget(video, &night, Some(set))?;
        }
        let newest = held.newest().cloned();
        drop(held);
        // Always: an earlier try may have cleaned the set and failed to write it.
        newest.map_or(Ok(()), |set| replace(&self.folders.today(), &set))
    }
}
