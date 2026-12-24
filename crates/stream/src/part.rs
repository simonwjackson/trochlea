//! The versions of yt-dlp on the disk, and which one is in use.
//!
//! ```text
//! state.json          which version is in use, and which one was before it
//! versions/2026.12.12 one version, unpacked and compiled
//! cache               what yt-dlp learned from YouTube's player
//! ```
//!
//! A version is unpacked beside the others and proves that it starts. The switch is one rename. So the app can be
//! killed at any moment, and a version that works is there afterwards.

use std::{
    fmt, fs, io,
    io::Write,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{Mutex, MutexGuard, PoisonError},
};

use serde::{Deserialize, Serialize};
use trochlea_core::Trouble;

use crate::{
    ask::{Program, Tools},
    errors::Fault,
    genuine::has_checksum,
};

/// `2026.12.12`, or `2026.12.22.232701`. Anything else is refused, because the name becomes the name of a folder.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Version {
    name: String,
    numbers: Vec<u32>,
}

impl Version {
    /// `None` when this is no version.
    #[must_use]
    pub fn read(name: &str) -> Option<Self> {
        let only_numbers = name
            .bytes()
            .all(|byte| byte.is_ascii_digit() || byte == b'.');
        let numbers: Option<Vec<u32>> = name.split('.').map(|part| part.parse().ok()).collect();
        let numbers = numbers.filter(|numbers| only_numbers && (3..=4).contains(&numbers.len()))?;
        Some(Self {
            name: name.to_owned(),
            numbers,
        })
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.name
    }

    #[must_use]
    pub fn is_newer_than(&self, other: &Self) -> bool {
        self.numbers > other.numbers
    }
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.name)
    }
}

impl TryFrom<String> for Version {
    type Error = String;
    fn try_from(name: String) -> Result<Self, String> {
        Self::read(&name).ok_or(name)
    }
}

impl From<Version> for String {
    fn from(version: Version) -> Self {
        version.name
    }
}

/// The version of yt-dlp that comes with the app: the file of its release, untouched.
#[derive(Clone, Debug)]
pub struct Shipped {
    pub file: PathBuf,
    pub version: Version,
    /// Of the file. A damaged package must not become a yt-dlp that fails later.
    pub sha256: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct State {
    pub current: Option<Version>,
    pub previous: Option<Version>,
    /// Versions that did not work here. They are not tried again.
    pub bad: Vec<Version>,
}

/// Why a version was not put in place.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum NotPlaced {
    /// It does not start here, or it is another one than it should be.
    DoesNotWork(String),
    Disk(Trouble),
}

impl NotPlaced {
    pub fn trouble(self) -> Trouble {
        match self {
            Self::DoesNotWork(why) => Trouble::Changed {
                what: format!("streams: {why}"),
            },
            Self::Disk(trouble) => trouble,
        }
    }
}

#[derive(Debug)]
pub(crate) struct Part {
    folder: PathBuf,
    tools: Tools,
    shipped: Shipped,
    state: Mutex<State>,
}

fn disk(why: &io::Error) -> Trouble {
    Trouble::Disk {
        why: why.to_string(),
    }
}

impl Part {
    /// Puts the shipped version in place when there is none, or when it is newer than the one in use.
    pub fn open(folder: &Path, tools: Tools, shipped: Shipped) -> Result<Self, Trouble> {
        fs::create_dir_all(folder.join("versions")).map_err(|why| disk(&why))?;
        let state: State = fs::read(folder.join("state.json"))
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default();
        let part = Self {
            folder: folder.to_owned(),
            tools,
            shipped,
            state: Mutex::new(state),
        };
        part.forget_missing();
        let current = part.state().current;
        let newer = |current: &Version| part.shipped.version.is_newer_than(current);
        if current.as_ref().is_none_or(newer)
            && let Err(why) = part.place_shipped()
        {
            match current {
                Some(current) => {
                    tracing::warn!(?why, %current, "the shipped yt-dlp does not work here, staying")
                }
                None => return Err(why.trouble()),
            }
        }
        part.sweep();
        Ok(part)
    }

    pub fn state(&self) -> State {
        self.held().clone()
    }

    fn held(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn tree(&self, version: &Version) -> PathBuf {
        self.folder.join("versions").join(version.as_str())
    }

    pub fn cache(&self) -> PathBuf {
        self.folder.join("cache")
    }

    /// Runs something with one version.
    pub fn with<T>(&self, version: &Version, run: impl FnOnce(Program<'_>) -> T) -> T {
        run(Program {
            tools: &self.tools,
            tree: &self.tree(version),
            cache: &self.cache(),
        })
    }

    /// Somebody may have emptied the folder.
    fn forget_missing(&self) {
        let mut state = self.held();
        let is_there = |version: &Version| self.tree(version).is_dir();
        state.previous = state.previous.take().filter(is_there);
        state.current = state.current.take().filter(is_there);
        if state.current.is_none() {
            state.current = state.previous.take();
        }
    }

    fn place_shipped(&self) -> Result<(), NotPlaced> {
        let bytes = fs::read(&self.shipped.file).map_err(|why| NotPlaced::Disk(disk(&why)))?;
        has_checksum(&bytes, &self.shipped.sha256)
            .map_err(|why| NotPlaced::DoesNotWork(format!("the shipped yt-dlp: {why}")))?;
        self.unpack(&self.shipped.version, bytes)?;
        self.switch_to(&self.shipped.version)
            .map_err(NotPlaced::Disk)
    }

    /// Unpacks a version beside the one in use. It has to start and to name itself as expected: the signature does not
    /// cover the name, so otherwise an old release could be handed out as the newest one.
    pub fn unpack(&self, version: &Version, bytes: Vec<u8>) -> Result<(), NotPlaced> {
        let failed = |why: &io::Error| NotPlaced::Disk(disk(why));
        let (ready, next) = (
            self.tree(version),
            self.folder.join("versions").join(format!("{version}.next")),
        );
        remove(&next).map_err(|why| failed(&why))?;
        fs::create_dir_all(&next).map_err(|why| failed(&why))?;
        let placed = self.unpack_into(&next, version, bytes);
        if placed.is_err() {
            let _ = remove(&next);
            return placed;
        }
        remove(&ready)
            .and_then(|()| fs::rename(&next, &ready))
            .map_err(|why| failed(&why))
    }

    fn unpack_into(&self, tree: &Path, version: &Version, bytes: Vec<u8>) -> Result<(), NotPlaced> {
        use zip::result::ZipError;
        zip::ZipArchive::new(io::Cursor::new(bytes))
            .and_then(|mut file| file.extract(tree))
            .map_err(|why| match why {
                ZipError::Io(why) => NotPlaced::Disk(disk(&why)),
                other => NotPlaced::DoesNotWork(format!("it cannot be unpacked: {other}")),
            })?;
        // Once, so that no later start pays for it. Without it everything works, and slower.
        let _ = Command::new(&self.tools.python)
            .args(["-I", "-m", "compileall", "-q"])
            .arg(tree)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
        let program = Program {
            tools: &self.tools,
            tree,
            cache: &self.cache(),
        };
        match program.version() {
            Ok(name) if name == version.as_str() => Ok(()),
            Ok(name) => Err(NotPlaced::DoesNotWork(format!("it calls itself {name}"))),
            Err(why) => Err(NotPlaced::DoesNotWork(format!(
                "it does not start: {}",
                why.trouble().unwrap_or(Trouble::NotAnswering)
            ))),
        }
    }

    /// Uses this version from now on, and keeps the one before it.
    pub fn switch_to(&self, version: &Version) -> Result<(), Trouble> {
        self.change(|state| {
            let before = state.current.replace(version.clone());
            if before.as_ref() != Some(version) {
                state.previous = before;
            }
            state.bad.retain(|bad| bad.is_newer_than(version));
        })?;
        self.sweep();
        Ok(())
    }

    /// Remembers that a version does not work here, and removes it.
    pub fn give_up(&self, version: &Version) -> Result<(), Trouble> {
        self.change(|state| {
            if !state.bad.contains(version) {
                state.bad.push(version.clone());
            }
        })?;
        self.sweep();
        Ok(())
    }

    /// The version before this one, at once. The one in use is not taken again.
    pub fn go_back(&self) -> Result<Version, Trouble> {
        let state = self.state();
        let (Some(from), Some(to)) = (state.current, state.previous) else {
            return Err(Trouble::NotFound);
        };
        self.change(|state| {
            state.current = Some(to.clone());
            state.previous = None;
            state.bad.push(from);
        })?;
        self.sweep();
        Ok(to)
    }

    /// Puts a version in place that starts, after the one in use turned out to be damaged on the disk.
    pub fn repair(&self) -> Result<(), Trouble> {
        if let Some(current) = self.state().current {
            tracing::warn!(%current, "yt-dlp is damaged on the disk");
            let _ = remove(&self.tree(&current));
            self.forget_missing();
        }
        let starts = |version: &Version| self.with(version, |program| program.version()).is_ok();
        if self.state().current.as_ref().is_some_and(starts) {
            return self.change(|_| ());
        }
        self.place_shipped().map_err(NotPlaced::trouble)
    }

    /// The switch. A crash leaves the old state or the new one, and nothing between them.
    fn change(&self, change: impl FnOnce(&mut State)) -> Result<(), Trouble> {
        let mut held = self.held();
        let mut state = held.clone();
        change(&mut state);
        let next = self.folder.join("state.json.next");
        let save = || {
            let mut file = fs::File::create(&next)?;
            file.write_all(&serde_json::to_vec_pretty(&state)?)?;
            file.sync_all()?;
            fs::rename(&next, self.folder.join("state.json"))
        };
        save().map_err(|why| disk(&why))?;
        *held = state;
        Ok(())
    }

    /// Removes every version that nobody uses, also halves that a killed update left.
    pub fn sweep(&self) {
        let state = self.state();
        let kept = |name: &str| {
            [&state.current, &state.previous]
                .into_iter()
                .flatten()
                .any(|version| version.as_str() == name)
        };
        let versions = fs::read_dir(self.folder.join("versions"));
        for entry in versions.into_iter().flatten().flatten() {
            if !kept(&entry.file_name().to_string_lossy()) {
                let _ = remove(&entry.path());
            }
        }
    }

    /// Each new player of YouTube leaves 4 MB in the cache, and yt-dlp never removes them. Two stay: during a change
    /// YouTube hands out both.
    pub fn sweep_players(&self) {
        let players = fs::read_dir(self.cache().join("challenge-solver"));
        let mut players: Vec<_> = players
            .into_iter()
            .flatten()
            .flatten()
            .filter(|entry| entry.file_name().to_string_lossy().starts_with("player"))
            .filter_map(|entry| Some((entry.metadata().ok()?.modified().ok()?, entry.path())))
            .collect();
        players.sort_unstable_by(|a, b| b.cmp(a));
        for (_, old) in players.into_iter().skip(2) {
            let _ = fs::remove_file(old);
        }
    }

    /// Whether this version starts at all. If not, a failed lookup says nothing about YouTube.
    pub fn starts(&self, version: &Version) -> bool {
        !matches!(
            self.with(version, |program| program.version()),
            Err(Fault::Unclear(_) | Fault::Clear(Trouble::Disk { .. }))
        )
    }
}

fn remove(folder: &Path) -> io::Result<()> {
    match fs::remove_dir_all(folder) {
        Err(why) if why.kind() != io::ErrorKind::NotFound => Err(why),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_version_becomes_a_folder() {
        for name in ["2026.12.12", "2026.12.22.232701"] {
            assert_eq!(
                Version::read(name).map(|version| version.name),
                Some(name.into())
            );
        }
        for name in [
            "../../evil",
            "2026.12",
            "2026.12.12.1.1",
            "2026.12.+1",
            "",
            "nightly",
            "2026..12",
        ] {
            assert_eq!(Version::read(name), None, "{name}");
        }
    }

    #[test]
    fn versions_are_compared_by_their_numbers() {
        let newer = |a: &str, b: &str| {
            Version::read(a)
                .zip(Version::read(b))
                .is_some_and(|(a, b)| a.is_newer_than(&b))
        };
        assert!(newer("2026.12.12", "2026.9.30"));
        assert!(newer("2026.12.12.1", "2026.12.12"));
        assert!(!newer("2026.12.12", "2026.12.12"));
    }
}
