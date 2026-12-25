//! Where the app keeps its files, by the XDG rules.
//!
//! ```text
//! data    library.db and its copies    what he did
//!         yt-dlp/                      the part that finds streams, and the pause after a refusal
//! state   today.json                   the page of the day
//!         new.json                     the New page of the last night
//!         night/                       a night that is not done yet
//!         tended.json                  the day on which yt-dlp was looked after
//!         timer.json                   whether the app is woken at night, once somebody decided it
//!         restored.json                the night found the library damaged, and he does not know it yet
//!         visitor.json                 the visitor id, and the pauses after a refusal
//! cache   pictures/ID/                 the four copies of a picture, and what was found in it
//!         watching/                    the moments of the video that is open
//! ```

use std::{
    env,
    fs::DirBuilder,
    os::unix::fs::DirBuilderExt,
    path::{Path, PathBuf},
};

use sha2::{Digest, Sha256};
use trochlea_core::Trouble;

use crate::disk::refused;

const NAME: &str = "trochlea";
/// Only he can read what he did, also when others have a login on the same computer (D58).
const HIS: u32 = 0o700;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Folders {
    pub data: PathBuf,
    pub state: PathBuf,
    pub cache: PathBuf,
    /// The system empties it when he logs out. Some systems have none.
    pub run: Option<PathBuf>,
}

impl Folders {
    /// The folders of whoever runs this program.
    ///
    /// # Errors
    /// [`Trouble::Disk`] when he has no home.
    pub fn of_this_user() -> Result<Self, Trouble> {
        Self::from(|name| env::var_os(name).map(PathBuf::from))
    }

    fn from(variable: impl Fn(&str) -> Option<PathBuf>) -> Result<Self, Trouble> {
        // The rules say that a path which is not absolute does not count.
        let whole = |name: &str| variable(name).filter(|path| path.is_absolute());
        let home = whole("HOME");
        let of = |name: &str, usual: &str| {
            let base = whole(name).or_else(|| Some(home.as_ref()?.join(usual)));
            base.map(|base| base.join(NAME))
                .ok_or_else(|| refused(&"there is no home folder"))
        };
        Ok(Self {
            data: of("XDG_DATA_HOME", ".local/share")?,
            state: of("XDG_STATE_HOME", ".local/state")?,
            cache: of("XDG_CACHE_HOME", ".cache")?,
            run: whole("XDG_RUNTIME_DIR"),
        })
    }

    /// All of them in one folder, for a test.
    #[must_use]
    pub fn under(folder: &Path) -> Self {
        Self {
            data: folder.join("data"),
            state: folder.join("state"),
            cache: folder.join("cache"),
            run: Some(folder.to_owned()),
        }
    }

    /// # Errors
    /// [`Trouble::Disk`] when one cannot be made.
    pub fn make(&self) -> Result<(), Trouble> {
        [&self.data, &self.state, &self.cache]
            .into_iter()
            .try_for_each(|folder| make(folder))
    }

    pub(crate) fn streams(&self) -> PathBuf {
        self.data.join("yt-dlp")
    }

    pub(crate) fn today(&self) -> PathBuf {
        self.state.join("today.json")
    }

    pub(crate) fn new_page(&self) -> PathBuf {
        self.state.join("new.json")
    }

    pub(crate) fn night(&self) -> PathBuf {
        self.state.join("night")
    }

    pub(crate) fn tended(&self) -> PathBuf {
        self.state.join("tended.json")
    }

    pub(crate) fn timer(&self) -> PathBuf {
        self.state.join("timer.json")
    }

    pub(crate) fn restored(&self) -> PathBuf {
        self.state.join("restored.json")
    }

    pub(crate) fn visitor(&self) -> PathBuf {
        self.state.join("visitor.json")
    }

    pub(crate) fn pictures(&self) -> PathBuf {
        self.cache.join("pictures")
    }

    pub(crate) fn watching(&self) -> PathBuf {
        self.cache.join("watching")
    }

    /// Where the app that runs can be found. The name says which library it has, so that a test beside the real app does
    /// not disturb it. A path of a socket has room for a hundred characters, and the folder of the library may be longer.
    pub(crate) fn door(&self) -> PathBuf {
        let hash = Sha256::digest(self.data.as_os_str().as_encoded_bytes());
        let run = self.run.as_ref().unwrap_or(&self.state);
        run.join(format!(
            "{NAME}-{:02x}{:02x}{:02x}{:02x}.sock",
            hash[0], hash[1], hash[2], hash[3]
        ))
    }
}

pub(crate) fn make(folder: &Path) -> Result<(), Trouble> {
    DirBuilder::new()
        .recursive(true)
        .mode(HIS)
        .create(folder)
        .map_err(|why| refused(&why))
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn a_path_that_is_not_absolute_does_not_count() {
        let folders = Folders::from(|name| match name {
            "HOME" => Some("/home/somebody".into()),
            "XDG_DATA_HOME" => Some("/elsewhere".into()),
            "XDG_CACHE_HOME" => Some("near".into()),
            _ => None,
        });
        let folders = folders.unwrap();
        assert_eq!(folders.data, Path::new("/elsewhere/trochlea"));
        assert_eq!(
            folders.state,
            Path::new("/home/somebody/.local/state/trochlea")
        );
        assert_eq!(folders.cache, Path::new("/home/somebody/.cache/trochlea"));
        assert_eq!(folders.run, None);
        assert!(Folders::from(|_| None).is_err());
    }

    #[test]
    fn two_libraries_have_two_doors() {
        let door = |name: &str| Folders::under(Path::new(name)).door();
        assert_ne!(
            door("/one").file_name().unwrap(),
            door("/two").file_name().unwrap()
        );
    }
}
