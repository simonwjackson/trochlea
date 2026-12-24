//! What has to outlive a start of the app: the visitor id, the version of the web page, and the pauses
//! after a refusal. Without the pauses, starting the app again would be a way around them.
//!
//! Nothing here says what somebody watched or searched for.

use std::{
    collections::BTreeMap,
    fs, io,
    path::{Path, PathBuf},
    sync::{Mutex, MutexGuard, PoisonError},
};

use jiff::Timestamp;
use serde::{Deserialize, Serialize};

use crate::queue::Kind;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Remembered {
    /// One per installation, as a browser keeps it. Never replaced to get past a refusal.
    pub visitor: Option<String>,
    pub version: Option<Version>,
    pub pauses: BTreeMap<Kind, Pause>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Version {
    pub name: String,
    pub read_at: Timestamp,
}

/// After a refusal: nothing until `until`, and then larger gaps until `slower_until`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Pause {
    pub until: Timestamp,
    pub slower_until: Timestamp,
    pub gap_seconds: u32,
}

#[derive(Debug)]
pub(crate) struct Memory {
    file: PathBuf,
    now: Mutex<Remembered>,
}

impl Memory {
    /// A file that is missing or damaged is an empty memory: the worst that follows is one more request.
    pub fn open(file: &Path) -> Self {
        let now = fs::read(file)
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default();
        Self {
            file: file.to_owned(),
            now: Mutex::new(now),
        }
    }

    fn held(&self) -> MutexGuard<'_, Remembered> {
        self.now.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn read<T>(&self, look: impl FnOnce(&Remembered) -> T) -> T {
        look(&self.held())
    }

    pub fn change(&self, change: impl FnOnce(&mut Remembered)) {
        let mut held = self.held();
        let before = held.clone();
        change(&mut held);
        if *held != before
            && let Err(error) = save(&self.file, &held)
        {
            // The app goes on (R4). It only forgets this at the next start.
            tracing::warn!(%error, "the visitor file was not saved");
        }
    }
}

fn save(file: &Path, what: &Remembered) -> io::Result<()> {
    let beside = file.with_extension("new");
    fs::write(&beside, serde_json::to_vec(what)?)?;
    fs::rename(beside, file)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn it_survives_a_start_and_a_damaged_file() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("visitor.json");
        Memory::open(&file).change(|now| now.visitor = Some("invented".to_owned()));
        assert_eq!(
            Memory::open(&file)
                .read(|now| now.visitor.clone())
                .as_deref(),
            Some("invented")
        );
        fs::write(&file, b"{\"visitor\": \"inv").unwrap();
        assert_eq!(Memory::open(&file).read(|now| now.visitor.clone()), None);
    }

    #[test]
    fn a_full_disk_does_not_stop_the_app() {
        let memory = Memory::open(Path::new("/nowhere/at/all/visitor.json"));
        memory.change(|now| now.visitor = Some("invented".to_owned()));
        assert_eq!(
            memory.read(|now| now.visitor.clone()).as_deref(),
            Some("invented")
        );
    }
}
