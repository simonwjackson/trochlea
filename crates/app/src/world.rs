//! Everything that comes from outside. A test brings its own clock and its own YouTube, and nothing else changes.

use std::{env, fmt, path::PathBuf, sync::Arc, time::Duration};

use jiff::{Timestamp, ZonedDateTime, tz::TimeZone};
use serde::Deserialize;
use trochlea_core::Trouble;
use trochlea_stream::{Releases, Shipped, Tools, Version};
use trochlea_youtube::{Clock, Net, YouTube};

use crate::{disk::refused, folders::Folders, power::Power};

/// What the app asks of the desktop around it.
pub trait Desktop: Send + Sync {
    /// Shows an address in the browser, or a folder in the program for files.
    ///
    /// # Errors
    /// When nothing opened it.
    fn open(&self, what: &str) -> Result<(), Trouble>;

    /// Lets him choose a file, and waits as long as he takes. `None` when he changed his mind.
    ///
    /// # Errors
    /// When the desktop has no way to choose one.
    fn choose_file(&self) -> Result<Option<PathBuf>, Trouble>;
}

/// The programs that find streams, as they come with the app.
#[derive(Clone, Debug)]
pub struct Kit {
    pub tools: Tools,
    pub shipped: Shipped,
}

/// The version of yt-dlp that comes with the app. Nix reads the same file.
const SHIPPED: &str = include_str!("../../stream/yt-dlp.json");

#[derive(Deserialize)]
struct Ships {
    version: Version,
    sha256: String,
}

impl Kit {
    /// The package names its programs in the environment.
    ///
    /// # Errors
    /// [`Trouble::Disk`] when one of them has no name there.
    pub fn from_environment() -> Result<Self, Trouble> {
        let path = |name: &str| {
            env::var_os(name).map(PathBuf::from).ok_or_else(|| {
                refused(&format!(
                    "{name} is not set. The package of the app sets it"
                ))
            })
        };
        let ships: Ships = serde_json::from_str(SHIPPED).map_err(|why| refused(&why))?;
        Ok(Self {
            tools: Tools {
                python: path("TROCHLEA_PYTHON")?,
                quickjs: path("TROCHLEA_QUICKJS")?,
                certificates: env::var_os("SSL_CERT_FILE").map(PathBuf::from),
            },
            shipped: Shipped {
                file: path("TROCHLEA_YT_DLP")?,
                version: ships.version,
                sha256: ships.sha256,
            },
        })
    }
}

/// How long the screen waits for a part before it says that nothing came. The part goes on, and a late answer counts.
#[derive(Clone, Copy, Debug)]
pub struct Patience {
    /// A page may have to wait for its turn behind a lookup.
    pub youtube: Duration,
    pub library: Duration,
}

impl Default for Patience {
    fn default() -> Self {
        Self {
            youtube: Duration::from_secs(45),
            library: Duration::from_secs(15),
        }
    }
}

/// A clone is the same world.
#[derive(Clone)]
pub struct World {
    pub folders: Folders,
    pub clock: Arc<dyn Clock>,
    /// Asked for each time, because he travels.
    pub zone: Arc<dyn Fn() -> TimeZone + Send + Sync>,
    pub net: Arc<dyn Net>,
    pub releases: Arc<dyn Releases>,
    pub power: Arc<dyn Power>,
    pub desktop: Arc<dyn Desktop>,
    /// As the system names it, such as `de_DE.UTF-8`.
    pub language: String,
    pub kit: Kit,
    pub player: trochlea_player::Setup,
    pub patience: Patience,
}

impl fmt::Debug for World {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("World")
            .field("folders", &self.folders)
            .finish_non_exhaustive()
    }
}

impl World {
    #[must_use]
    pub fn now(&self) -> ZonedDateTime {
        self.moment().to_zoned_datetime((self.zone)())
    }

    pub(crate) fn moment(&self) -> Timestamp {
        self.clock.now()
    }

    /// The one queue for every request. The app makes it once.
    #[must_use]
    pub fn youtube(&self) -> YouTube {
        YouTube::new(
            self.net.clone(),
            self.clock.clone(),
            &self.folders.visitor(),
        )
    }
}

/// Without a desktop nobody opens anything. The night's work needs none.
#[derive(Clone, Copy, Debug)]
pub struct NoDesktop;

impl Desktop for NoDesktop {
    fn open(&self, _: &str) -> Result<(), Trouble> {
        Err(refused(&"there is no desktop"))
    }

    fn choose_file(&self) -> Result<Option<PathBuf>, Trouble> {
        Err(refused(&"there is no desktop"))
    }
}
