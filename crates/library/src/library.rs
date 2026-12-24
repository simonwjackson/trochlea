//! The one door to the file. Deeds, questions and the import each have a file of their own.

use std::{
    path::{Path, PathBuf},
    sync::{Mutex, MutexGuard, PoisonError},
};

use jiff::Timestamp;
use rusqlite::Connection;
use trochlea_core::Trouble;

use crate::{
    steps::STEPS,
    store::{Store, refused},
};

/// What he did. Several threads may share it, and each call holds it for a moment only.
#[derive(Debug)]
pub struct Library {
    store: Mutex<Store>,
}

impl Library {
    /// Opens the library in the data folder of the app, or begins one.
    ///
    /// The second value is [`Trouble::LibraryRestored`] when the file was damaged and a copy took
    /// its place.
    ///
    /// # Errors
    /// [`Trouble::LibraryInUse`] when the app runs already, [`Trouble::LibraryNewer`] when a later
    /// version wrote the file, [`Trouble::LibraryDamaged`] when the file and every copy are
    /// damaged, and [`Trouble::Disk`] when the folder cannot be used.
    pub fn open(folder: &Path, now: Timestamp) -> Result<(Self, Option<Trouble>), Trouble> {
        let (store, trouble) = Store::open(folder, now, STEPS)?;
        let store = Mutex::new(store);
        Ok((Self { store }, trouble))
    }

    /// Begins an empty library after [`Trouble::LibraryDamaged`].
    ///
    /// The damaged files move into a folder beside it with the date of `now` in UTC, such as
    /// `damaged-2026-12-24`, and the second value is that folder. Nothing in it is ever deleted or
    /// changed by the app, so [`Library::forget`] does not reach what it holds.
    ///
    /// A library that opens is opened and not moved, and then the second value is missing. So it
    /// does no harm to ask twice, or again after the app was killed.
    ///
    /// # Errors
    /// The same as [`Library::open`]. When a file could not be moved, the ones before it already
    /// are, and the same call again goes on.
    pub fn begin_again(folder: &Path, now: Timestamp) -> Result<(Self, Option<PathBuf>), Trouble> {
        let (store, aside) = Store::begin_again(folder, now, STEPS)?;
        let store = Mutex::new(store);
        Ok((Self { store }, aside))
    }

    /// A thread that broke off left the file whole, because every save is all or nothing.
    pub(crate) fn store(&self) -> MutexGuard<'_, Store> {
        self.store.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(crate) fn ask<Answer>(
        &self,
        question: impl FnOnce(&Connection) -> rusqlite::Result<Answer>,
    ) -> Result<Answer, Trouble> {
        question(self.store().truth()).map_err(|why| refused(&why))
    }
}
