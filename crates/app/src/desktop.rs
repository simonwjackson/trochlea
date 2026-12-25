//! The desktop around the app: the browser, the file chooser, the size of its text.
//!
//! The portals do this on every desktop, also from inside of a Flatpak. Some desktops have none, and some take long to
//! start one. So the app first asks whether it is awake, and only then for something. When it is not, a program opens the
//! address: `xdg-open`, which every distribution has.

use std::{
    collections::HashMap,
    env,
    os::unix::process::CommandExt,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::atomic::{AtomicU32, Ordering::Relaxed},
    thread,
    time::{Duration, Instant},
};

use percent_encoding::{AsciiSet, CONTROLS, percent_decode_str, utf8_percent_encode};
use trochlea_core::Trouble;
use trochlea_screens::messages::Around;
use zbus::{
    blocking::{Connection, Proxy},
    zvariant::{OwnedObjectPath, OwnedValue, Value},
};

use crate::{bus::Bus, disk::refused, world::Desktop};

const PORTAL: &str = "org.freedesktop.portal.Desktop";
const PLACE: &str = "/org/freedesktop/portal/desktop";
/// What an address of a file writes in another way.
const NOT_IN_A_PATH: &AsciiSet = &CONTROLS.add(b' ').add(b'%').add(b'?').add(b'#');

type Options<'a> = HashMap<&'a str, Value<'a>>;

/// The desktop that runs this app.
#[derive(Clone, Debug)]
pub struct Portals {
    pub bus: Bus,
    /// What opens an address when no portal does.
    pub opener: PathBuf,
    /// He pressed something, and nothing happens for so long. Then the other way is tried.
    pub patience: Duration,
}

impl Default for Portals {
    fn default() -> Self {
        Self {
            bus: Bus::His,
            opener: "xdg-open".into(),
            patience: Duration::from_secs(3),
        }
    }
}

impl Desktop for Portals {
    fn open(&self, what: &str) -> Result<(), Trouble> {
        let by_the_desktop = if what.starts_with('/') {
            self.show_folder(what)
        } else {
            self.show_address(what)
        };
        let Err(why) = by_the_desktop else {
            return Ok(());
        };
        tracing::info!(%why, "the desktop did not open it, trying a program");
        self.start_a_program(what)
    }

    fn choose_file(&self) -> Result<Option<PathBuf>, Trouble> {
        let chosen = self.wake().and_then(|()| self.choose());
        chosen.map_err(|why| {
            tracing::warn!(%why, "no file chooser");
            refused(&"this desktop has no way to choose a file")
        })
    }
}

impl Portals {
    /// Starts the portal when it is not there yet. Nothing was asked of it when this fails, so nothing happens twice.
    fn wake(&self) -> zbus::Result<()> {
        let bus = self.bus.connect_within(self.patience)?;
        Proxy::new(&bus, PORTAL, PLACE, "org.freedesktop.DBus.Peer")?.call("Ping", &())
    }

    fn show_address(&self, address: &str) -> zbus::Result<()> {
        self.wake()?;
        // It is awake and has the address. To wait longer is better than a second window.
        let bus = self.bus.connect_within(self.patience * 3)?;
        let portal = Proxy::new(&bus, PORTAL, PLACE, "org.freedesktop.portal.OpenURI")?;
        let _: OwnedObjectPath = portal.call("OpenURI", &("", address, Options::new()))?;
        Ok(())
    }

    fn show_folder(&self, folder: &str) -> zbus::Result<()> {
        let bus = self.bus.connect_within(self.patience)?;
        let files = Proxy::new(
            &bus,
            "org.freedesktop.FileManager1",
            "/org/freedesktop/FileManager1",
            "org.freedesktop.FileManager1",
        )?;
        let address = format!("file://{}", utf8_percent_encode(folder, NOT_IN_A_PATH));
        files.call("ShowFolders", &([address.as_str()].as_slice(), ""))
    }

    /// `xdg-open` ends when somebody has the address, or stays as long as the browser that it started.
    fn start_a_program(&self, what: &str) -> Result<(), Trouble> {
        let none = |why: std::io::Error| {
            tracing::warn!(%why, "no program opens an address");
            refused(&"no program opens it")
        };
        let mut opener = Command::new(&self.opener);
        opener
            .arg(what)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            // It goes on when this app ends.
            .process_group(0);
        for (name, _) in env::vars_os() {
            // The package tells this app where its own plugins are. A browser has others.
            let name_ = name.to_string_lossy();
            if name_.starts_with("GST_") || name_.starts_with("TROCHLEA_") {
                opener.env_remove(&name);
            }
        }
        let mut opener = opener.spawn().map_err(none)?;
        let started = Instant::now();
        loop {
            match opener.try_wait().map_err(none)? {
                Some(status) if status.success() => return Ok(()),
                Some(_) => return Err(refused(&"no program opens it")),
                None if started.elapsed() < self.patience => {
                    thread::sleep(Duration::from_millis(20));
                }
                None => {
                    thread::spawn(move || opener.wait());
                    return Ok(());
                }
            }
        }
    }

    /// Opens the chooser and waits until he is done. It has no words of ours: the desktop writes its own.
    fn choose(&self) -> zbus::Result<Option<PathBuf>> {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let bus = self.bus.connect()?;
        let own = bus
            .unique_name()
            .map(|name| name.trim_start_matches(':').replace('.', "_"))
            .unwrap_or_default();
        let token = format!("trochlea{}", NEXT.fetch_add(1, Relaxed));
        // The answer comes as a signal at this place, and it may come before the call is over. So listen first.
        let place = format!("{PLACE}/request/{own}/{token}");
        let request = Proxy::new(&bus, PORTAL, place, "org.freedesktop.portal.Request")?;
        let mut answers = request.receive_signal("Response")?;
        let chooser = Proxy::new(&bus, PORTAL, PLACE, "org.freedesktop.portal.FileChooser")?;
        let options = Options::from([("handle_token", Value::from(token.as_str()))]);
        let _: OwnedObjectPath = chooser.call("OpenFile", &("", "", options))?;
        let Some(answer) = answers.next() else {
            return Ok(None);
        };
        let body = answer.body();
        let (code, mut results): (u32, HashMap<String, OwnedValue>) = body.deserialize()?;
        if code != 0 {
            return Ok(None); // He changed his mind.
        }
        let files = results.remove("uris").map(Vec::<String>::try_from);
        let files = files.transpose()?.unwrap_or_default();
        Ok(files.first().and_then(|address| file_at(address)))
    }
}

fn file_at(address: &str) -> Option<PathBuf> {
    use std::os::unix::ffi::OsStringExt;
    let path = address.strip_prefix("file://")?;
    let bytes: Vec<u8> = percent_decode_str(path).collect();
    let path = PathBuf::from(std::ffi::OsString::from_vec(bytes));
    Path::is_absolute(&path).then_some(path)
}

/// What the desktop says about text and movement, now and whenever it changes. Without a portal nothing comes.
pub fn listen_around(tell: impl Fn(Around) + Send + 'static) {
    thread::spawn(move || {
        if let Err(why) = around(&tell) {
            tracing::info!(%why, "this desktop does not say how large its text is");
        }
    });
}

fn around(tell: &impl Fn(Around)) -> zbus::Result<()> {
    const SETTINGS: &str = "org.freedesktop.portal.Settings";
    const LOOK: &str = "org.gnome.desktop.interface";
    let bus = Connection::session()?;
    let settings = Proxy::new(&bus, PORTAL, PLACE, SETTINGS)?;
    let changes = settings.receive_signal("SettingChanged")?;
    let ask = |space: &str, name: &str| -> Option<OwnedValue> {
        settings.call("ReadOne", &(space, name)).ok()
    };
    let now = || {
        let size = ask(LOOK, "text-scaling-factor").and_then(|size| f64::try_from(size).ok());
        let moves = ask(LOOK, "enable-animations").and_then(|moves| bool::try_from(moves).ok());
        let still = ask("org.freedesktop.appearance", "reduced-motion")
            .and_then(|still| u32::try_from(still).ok());
        Around {
            large: size.unwrap_or(1.0).clamp(1.0, 1.6),
            still: moves == Some(false) || still == Some(1),
            ..Around::default()
        }
    };
    let mut last = now();
    tell(last);
    for _ in changes {
        let new = now();
        if new != last {
            last = new;
            tell(new);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_has_its_true_name() {
        assert_eq!(
            file_at("file:///home/somebody/takeout%20%C3%BC.zip"),
            Some("/home/somebody/takeout ü.zip".into())
        );
        assert_eq!(file_at("https://example.org/takeout.zip"), None);
    }
}
