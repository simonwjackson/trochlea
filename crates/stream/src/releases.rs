//! Where new versions of yt-dlp come from. One trait, so that every failure can be tried without a network.

use std::{fmt, fs, io::Read, path::PathBuf, sync::Arc, time::Duration};

use trochlea_core::Trouble;
use ureq::{Agent, tls::TlsConfig};

/// The file has 3 MB. More than this is something else.
const LARGEST: u64 = 64 << 20;

pub trait Releases: fmt::Debug + Send + Sync {
    /// The name of the newest version, as the server gives it. It may be anything.
    ///
    /// # Errors
    /// [`Trouble::Offline`] and [`Trouble::NotAnswering`].
    fn latest(&self) -> Result<String, Trouble>;

    /// One file of a version.
    ///
    /// # Errors
    /// [`Trouble::NotFound`], [`Trouble::Offline`] and [`Trouble::NotAnswering`].
    fn file(&self, version: &str, name: &str) -> Result<Vec<u8>, Trouble>;
}

/// The releases of yt-dlp on GitHub. Three small requests for a new version, one when there is none.
#[derive(Debug)]
pub struct GitHub {
    agent: Agent,
    address: String,
}

impl GitHub {
    #[must_use]
    pub fn new() -> Self {
        Self::at("https://github.com/yt-dlp/yt-dlp/releases")
    }

    /// The same at another address.
    #[must_use]
    pub fn at(address: &str) -> Self {
        Self {
            agent: agent(Duration::from_secs(180)),
            address: address.to_owned(),
        }
    }
}

impl Default for GitHub {
    fn default() -> Self {
        Self::new()
    }
}

/// The way out for everything in this crate that is not yt-dlp itself.
pub(crate) fn agent(at_most: Duration) -> Agent {
    // Deprecated only because ring has no post-quantum keys. The other one needs CMake, and minutes on ARM.
    #[allow(deprecated)]
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    Agent::config_builder()
        .tls_config(
            TlsConfig::builder()
                .unversioned_rustls_crypto_provider(provider)
                .build(),
        )
        .timeout_global(Some(at_most))
        .timeout_connect(Some(Duration::from_secs(10)))
        .http_status_as_error(false)
        .build()
        .into()
}

/// Names neither the address nor the server, because both may be private.
pub(crate) fn no_answer(why: &ureq::Error) -> Trouble {
    match why {
        ureq::Error::HostNotFound | ureq::Error::ConnectionFailed => Trouble::Offline,
        ureq::Error::Io(io) if io.to_string().contains("failed to lookup address") => {
            Trouble::Offline
        }
        _ => Trouble::NotAnswering,
    }
}

impl Releases for GitHub {
    fn latest(&self) -> Result<String, Trouble> {
        // Where does "latest" point? That needs no interface with limits.
        let answer = self
            .agent
            .get(format!("{}/latest", self.address))
            .config()
            .max_redirects(0)
            .max_redirects_will_error(false)
            .build()
            .call()
            .map_err(|why| no_answer(&why))?;
        answer
            .headers()
            .get("location")
            .and_then(|place| place.to_str().ok()?.rsplit_once("/tag/"))
            .map(|(_, version)| version.to_owned())
            .ok_or(Trouble::NotAnswering)
    }

    fn file(&self, version: &str, name: &str) -> Result<Vec<u8>, Trouble> {
        let address = format!("{}/download/{version}/{name}", self.address);
        let mut answer = self
            .agent
            .get(address)
            .call()
            .map_err(|why| no_answer(&why))?;
        match answer.status().as_u16() {
            200 => answer
                .body_mut()
                .with_config()
                .limit(LARGEST)
                .read_to_vec()
                .map_err(|why| no_answer(&why)),
            404 => Err(Trouble::NotFound),
            _ => Err(Trouble::NotAnswering),
        }
    }
}

/// Releases in a folder: `latest` holds a name, and each version is a folder.
#[derive(Clone, Debug)]
pub struct Folder(pub PathBuf);

impl Releases for Folder {
    fn latest(&self) -> Result<String, Trouble> {
        fs::read_to_string(self.0.join("latest"))
            .map(|name| name.trim().to_owned())
            .map_err(|_| Trouble::NotAnswering)
    }

    fn file(&self, version: &str, name: &str) -> Result<Vec<u8>, Trouble> {
        let mut bytes = Vec::new();
        fs::File::open(self.0.join(version).join(name))
            .and_then(|file| file.take(LARGEST).read_to_end(&mut bytes))
            .map_err(|_| Trouble::NotFound)?;
        Ok(bytes)
    }
}
