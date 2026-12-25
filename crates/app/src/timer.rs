//! What wakes the app at night while it is closed (D48).
//!
//! The package brings a timer for systemd, which does nothing until somebody switches it on. The app does that by itself,
//! once: on the day on which there is something to choose from. After that it is his. When he switches it off, here or with
//! `systemctl`, it stays off.

use std::{io::ErrorKind, time::Duration};

use serde::{Deserialize, Serialize};
use trochlea_core::Trouble;
use zbus::{blocking::Proxy, zvariant::OwnedObjectPath};

use crate::{
    bus::Bus,
    disk::{self, refused},
    folders::Folders,
};

const TIMER: &str = "trochlea-night.timer";

/// Whether something wakes the app.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wakes {
    On,
    Off,
    /// There is no such thing here, or somebody forbade it. The night's work waits until he opens the app.
    Never,
}

pub trait Nightly: Send + Sync {
    /// # Errors
    /// When the system does not say it.
    fn wakes(&self) -> Result<Wakes, Trouble>;

    /// # Errors
    /// When the system refuses.
    fn switch(&self, on: bool) -> Result<(), Trouble>;
}

/// The timer of the package, in the systemd of his session.
#[derive(Clone, Debug)]
pub struct Systemd {
    pub bus: Bus,
    pub patience: Duration,
}

impl Default for Systemd {
    fn default() -> Self {
        Self {
            bus: Bus::His,
            patience: Duration::from_secs(10),
        }
    }
}

/// What `EnableUnitFiles` and `DisableUnitFiles` changed: the kind, the file, and where it leads.
type Changes = Vec<(String, String, String)>;

impl Systemd {
    fn ask<T>(&self, ask: impl FnOnce(&Proxy<'_>) -> zbus::Result<T>) -> zbus::Result<T> {
        let bus = self.bus.connect_within(self.patience)?;
        let manager = Proxy::new(
            &bus,
            "org.freedesktop.systemd1",
            "/org/freedesktop/systemd1",
            "org.freedesktop.systemd1.Manager",
        )?;
        ask(&manager)
    }
}

impl Nightly for Systemd {
    fn wakes(&self) -> Result<Wakes, Trouble> {
        let state = self.ask(|systemd| systemd.call::<_, _, String>("GetUnitFileState", &(TIMER,)));
        match state {
            Ok(state) => Ok(match state.as_str() {
                "disabled" | "linked" | "linked-runtime" | "indirect" => Wakes::Off,
                "masked" | "masked-runtime" | "bad" | "not-found" => Wakes::Never,
                // Also when the system itself declares it.
                _ => Wakes::On,
            }),
            // It is there and does not answer. That says nothing about the timer.
            Err(zbus::Error::InputOutput(why)) if why.kind() == ErrorKind::TimedOut => {
                Err(refused(&why))
            }
            // No such timer: the app does not come from its package. No such service or no bus: another kind of system.
            Err(
                zbus::Error::MethodError(..)
                | zbus::Error::Address(_)
                | zbus::Error::Connection(..)
                | zbus::Error::InputOutput(_),
            ) => Ok(Wakes::Never),
            Err(why) => Err(refused(&why)),
        }
    }

    fn switch(&self, on: bool) -> Result<(), Trouble> {
        let switch = |systemd: &Proxy<'_>| -> zbus::Result<()> {
            if on {
                let _: (bool, Changes) =
                    systemd.call("EnableUnitFiles", &([TIMER].as_slice(), false, false))?;
                let () = systemd.call("Reload", &())?;
                let _: OwnedObjectPath = systemd.call("StartUnit", &(TIMER, "replace"))?;
            } else {
                // It may not run. Then only its file is left to switch.
                let _: zbus::Result<OwnedObjectPath> =
                    systemd.call("StopUnit", &(TIMER, "replace"));
                let _: Changes = systemd.call("DisableUnitFiles", &([TIMER].as_slice(), false))?;
                let () = systemd.call("Reload", &())?;
            }
            Ok(())
        };
        self.ask(switch).map_err(|why| refused(&why))
    }
}

/// What was decided, by the app or by him. As long as this is there, the app decides nothing.
#[derive(Debug, Serialize, Deserialize)]
struct Decided {
    on: bool,
}

/// There is something to choose from now. Switches the timer on, when nobody decided about it yet.
///
/// # Errors
/// When the system refuses. The next start of the app tries again.
pub(crate) fn begin(folders: &Folders, nightly: &dyn Nightly) -> Result<(), Trouble> {
    if disk::read::<Decided>(&folders.timer()).is_some() {
        return Ok(());
    }
    match nightly.wakes()? {
        Wakes::Never => return Ok(()),
        Wakes::On => {}
        Wakes::Off => nightly.switch(true)?,
    }
    tracing::info!("the app will be woken at night");
    disk::replace(&folders.timer(), &Decided { on: true })
}

/// He decides it.
///
/// # Errors
/// When the system refuses, or has no timer for this app.
pub fn decide(folders: &Folders, nightly: &dyn Nightly, on: bool) -> Result<(), Trouble> {
    if nightly.wakes()? == Wakes::Never {
        return Err(refused(&"this system has no timer for the app"));
    }
    nightly.switch(on)?;
    folders.make()?;
    disk::replace(&folders.timer(), &Decided { on })
}
