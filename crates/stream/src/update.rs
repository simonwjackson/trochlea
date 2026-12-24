//! A new version of yt-dlp: look, check, try, and keep it or stay.

use trochlea_core::{Trouble, VideoId};

use crate::{
    errors::Fault,
    genuine::{Key, NotGenuine, has_checksum},
    part::{NotPlaced, Version},
    refusals::Asker,
    releases::Releases,
    streams::Streams,
    trial::{Silent, plays},
};

/// Why the app looks for a new version.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Occasion {
    /// Once a day.
    Daily,
    /// [`Streams::find`] said [`Trouble::Changed`]. Then the version before may help too, when there is no newer one.
    LookupsFail,
}

/// What came of it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Updated {
    /// There is nothing newer that works here.
    UpToDate(Version),
    Newer(Version),
    /// A newer one is there, and it fails where the one in use works.
    Stays {
        at: Version,
        refused: Version,
        why: String,
    },
    /// The one in use fails where the one before it works.
    WentBack(Version),
}

/// What a trial says about a version.
enum Trial {
    Plays,
    /// It finds nothing, or what it finds breaks off.
    Fails(String),
}

impl Streams {
    /// Looks for a new version of yt-dlp and uses it when it finds a stream that plays. `trial` is a video that is
    /// surely there. A new version costs one or two lookups, and nothing newer costs none.
    ///
    /// # Errors
    /// [`Trouble::Refused`] when YouTube refuses the trial. That says nothing about the version, so everything stays as
    /// it is, until the next try. [`Trouble::Changed`] when the file is not the one that yt-dlp's makers signed. See
    /// [`Trouble`] for the others. After every error the version in use still works.
    pub fn update(
        &self,
        releases: &dyn Releases,
        occasion: Occasion,
        trial: &VideoId,
    ) -> Result<Updated, Trouble> {
        let key = Key::of_yt_dlp().map_err(|why| not_genuine(&why))?;
        self.update_signed_by(&key, releases, occasion, trial)
    }

    pub(crate) fn update_signed_by(
        &self,
        key: &Key,
        releases: &dyn Releases,
        occasion: Occasion,
        trial: &VideoId,
    ) -> Result<Updated, Trouble> {
        // Nobody looks up a stream with a version that is on its way out.
        let _one = self.asking();
        self.part.sweep();
        let state = self.part.state();
        let current = state.current.ok_or(Trouble::NotFound)?;
        let offered = releases.latest()?;
        let offered = Version::read(&offered).ok_or_else(|| Trouble::Changed {
            what: "streams: the newest version has no usable name".to_owned(),
        })?;
        if !offered.is_newer_than(&current) || state.bad.contains(&offered) {
            let before = state.previous.filter(|_| occasion == Occasion::LookupsFail);
            return self.perhaps_back(current, before, trial);
        }
        self.may_ask()?;
        let bytes = genuine(key, releases, &offered)?;
        match self.part.unpack(&offered, bytes) {
            Err(NotPlaced::DoesNotWork(why)) => return self.stay(current, offered, why),
            Err(NotPlaced::Disk(trouble)) => return Err(trouble),
            Ok(()) => {}
        }
        // On an error the unpacked folder goes away with the next sweep.
        if let Trial::Fails(why) = self.trial(&offered, trial)?
            // Only the comparison tells a bad version from a change at YouTube.
            && matches!(self.trial(&current, trial)?, Trial::Plays)
        {
            return self.stay(current, offered, why);
        }
        self.part.switch_to(&offered)?;
        tracing::info!(%current, %offered, "a new yt-dlp is in use");
        Ok(Updated::Newer(offered))
    }

    fn may_ask(&self) -> Result<(), Trouble> {
        self.refusals
            .check(Asker::App, (self.outside.now)())
            .map_err(|until| Trouble::Refused { until })
    }

    fn stay(&self, at: Version, refused: Version, why: String) -> Result<Updated, Trouble> {
        tracing::warn!(%at, %refused, %why, "the new yt-dlp does not work here");
        self.part.give_up(&refused)?;
        Ok(Updated::Stays { at, refused, why })
    }

    /// Nothing newer is there. When lookups fail, the version before may still work.
    fn perhaps_back(
        &self,
        current: Version,
        before: Option<Version>,
        trial: &VideoId,
    ) -> Result<Updated, Trouble> {
        let Some(before) = before else {
            return Ok(Updated::UpToDate(current));
        };
        self.may_ask()?;
        if matches!(self.trial(&before, trial)?, Trial::Plays) {
            return self.part.go_back().map(Updated::WentBack);
        }
        Ok(Updated::UpToDate(current))
    }

    /// Looks up one video with a version and reads a late piece of each stream.
    fn trial(&self, version: &Version, video: &VideoId) -> Result<Trial, Trouble> {
        let answer = self.look_up(version, video)?;
        // These say nothing about the version.
        if let Err(Fault::Clear(trouble @ (Trouble::Offline | Trouble::Disk { .. }))) = answer {
            return Err(trouble);
        }
        match self.settle(Asker::App, answer) {
            Err(refused @ Trouble::Refused { .. }) => Err(refused),
            Err(other) => Ok(Trial::Fails(other.to_string())),
            Ok(stream) => match plays(&stream) {
                Ok(()) => Ok(Trial::Plays),
                Err(Silent::BreaksOff) => Ok(Trial::Fails("its streams break off".to_owned())),
                Err(Silent::Unknown(trouble)) => Err(trouble),
            },
        }
    }
}

fn genuine(key: &Key, releases: &dyn Releases, version: &Version) -> Result<Vec<u8>, Trouble> {
    let get = |name: &str| releases.file(version.as_str(), name);
    let missing = |trouble| match trouble {
        Trouble::NotFound => not_genuine(&NotGenuine::Signature),
        other => other,
    };
    let list = get("SHA2-256SUMS").map_err(missing)?;
    let signature = get("SHA2-256SUMS.sig").map_err(missing)?;
    let checksum = key
        .checksum(&list, &signature)
        .map_err(|why| not_genuine(&why))?;
    let file = get("yt-dlp")?;
    has_checksum(&file, &checksum).map_err(|why| not_genuine(&why))?;
    Ok(file)
}

fn not_genuine(why: &NotGenuine) -> Trouble {
    tracing::error!(%why, "a new yt-dlp was refused");
    Trouble::Changed {
        what: format!("streams: the new yt-dlp was refused: {why}"),
    }
}

#[cfg(test)]
#[path = "update_tests.rs"]
mod tests;
