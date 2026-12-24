//! The pause after YouTube refused a lookup. It is on the disk: otherwise a new start of the app would end it.
//!
//! The file says when, and never for which video.

use std::{
    fs, io,
    path::{Path, PathBuf},
    sync::{Mutex, MutexGuard, PoisonError},
};

use jiff::{SignedDuration, Timestamp};
use serde::{Deserialize, Serialize};

/// The pause after the first refusal. Each further one in a row doubles it.
const FIRST: SignedDuration = SignedDuration::from_mins(15);
const LONGEST: SignedDuration = SignedDuration::from_mins(60);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Pause {
    until: Timestamp,
    /// Refusals without a lookup that got through between them.
    in_a_row: u32,
    /// He pressed play once more during this pause. That is allowed once.
    tried_by_hand: bool,
}

/// Who wants the lookup.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Asker {
    App,
    /// He pressed "try once more".
    Hand,
}

#[derive(Debug)]
pub(crate) struct Refusals {
    file: PathBuf,
    pause: Mutex<Option<Pause>>,
}

fn length(in_a_row: u32) -> SignedDuration {
    let doubled = FIRST * 2_i32.pow(in_a_row.saturating_sub(1).min(8));
    doubled.min(LONGEST)
}

impl Refusals {
    pub fn open(folder: &Path) -> Self {
        let file = folder.join("refused.json");
        let pause = fs::read(&file)
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok());
        Self {
            file,
            pause: Mutex::new(pause),
        }
    }

    fn pause(&self) -> MutexGuard<'_, Option<Pause>> {
        self.pause.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Whether nobody may ask now, and until when. A try by hand uses up the one that this pause allows.
    pub fn check(&self, asker: Asker, now: Timestamp) -> Result<(), Timestamp> {
        let mut held = self.pause();
        let Some(pause) = held.as_mut() else {
            return Ok(());
        };
        // A pause that seems longer than it can be was written under a wrong clock.
        let left = pause.until.duration_since(now);
        if left <= SignedDuration::ZERO || left > length(pause.in_a_row) {
            return Ok(());
        }
        if asker == Asker::Hand && !pause.tried_by_hand {
            pause.tried_by_hand = true;
            self.save(*held);
            return Ok(());
        }
        Err(pause.until)
    }

    /// YouTube refused. Says until when nobody asks.
    pub fn refused(&self, asker: Asker, now: Timestamp) -> Timestamp {
        let mut held = self.pause();
        let in_a_row = held.map_or(1, |pause| pause.in_a_row.saturating_add(1));
        let until = now.checked_add(length(in_a_row)).unwrap_or(Timestamp::MAX);
        *held = Some(Pause {
            until,
            in_a_row,
            // Otherwise every refused try would allow the next one.
            tried_by_hand: asker == Asker::Hand,
        });
        self.save(*held);
        tracing::warn!(%until, in_a_row, "YouTube refuses to give streams");
        until
    }

    /// A lookup got through.
    pub fn over(&self) {
        let mut held = self.pause();
        if held.take().is_some() {
            self.save(None);
        }
    }

    fn save(&self, pause: Option<Pause>) {
        let saved = pause.map_or_else(
            || match fs::remove_file(&self.file) {
                Err(why) if why.kind() != io::ErrorKind::NotFound => Err(why),
                _ => Ok(()),
            },
            |pause| {
                let beside = self.file.with_extension("new");
                fs::write(&beside, serde_json::to_vec(&pause)?)?;
                fs::rename(beside, &self.file)
            },
        );
        if let Err(why) = saved {
            // The pause still holds until the app ends.
            tracing::warn!(%why, "the pause after a refusal was not saved");
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn at(minute: i64) -> Timestamp {
        Timestamp::from_second(1_798_000_000 + minute * 60).unwrap()
    }

    #[test]
    fn a_pause_survives_a_new_start_of_the_app() {
        let folder = tempfile::tempdir().unwrap();
        let until = Refusals::open(folder.path()).refused(Asker::App, at(0));
        assert_eq!(until, at(15));
        let again = Refusals::open(folder.path());
        assert_eq!(again.check(Asker::App, at(14)), Err(at(15)));
        assert_eq!(again.check(Asker::App, at(15)), Ok(()));
    }

    #[test]
    fn pauses_grow_until_a_lookup_gets_through() {
        let folder = tempfile::tempdir().unwrap();
        let refusals = Refusals::open(folder.path());
        let lengths: Vec<_> = [0, 100, 200, 300]
            .map(|minute| {
                let until = refusals.refused(Asker::App, at(minute));
                until.duration_since(at(minute)).as_mins()
            })
            .into();
        assert_eq!(lengths, [15, 30, 60, 60]);
        refusals.over();
        assert_eq!(refusals.check(Asker::App, at(301)), Ok(()));
        assert_eq!(refusals.refused(Asker::App, at(400)), at(415));
    }

    #[test]
    fn one_try_by_hand_for_each_pause_and_no_more() {
        let folder = tempfile::tempdir().unwrap();
        let refusals = Refusals::open(folder.path());
        refusals.refused(Asker::App, at(0));
        assert_eq!(refusals.check(Asker::Hand, at(1)), Ok(()));
        assert_eq!(refusals.check(Asker::Hand, at(2)), Err(at(15)));
        // Refused again: the new pause is longer, and the try is still used up, also after a new start.
        let until = refusals.refused(Asker::Hand, at(1));
        assert_eq!(until, at(31));
        let again = Refusals::open(folder.path());
        assert_eq!(again.check(Asker::Hand, at(3)), Err(at(31)));
    }

    #[test]
    fn a_clock_that_was_wrong_does_not_lock_him_out() {
        let folder = tempfile::tempdir().unwrap();
        let refusals = Refusals::open(folder.path());
        refusals.refused(Asker::App, at(1_000_000));
        assert_eq!(refusals.check(Asker::App, at(0)), Ok(()));
    }
}
