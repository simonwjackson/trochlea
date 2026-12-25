//! The desktop around the app, over D-Bus: the browser, the file chooser, the size of its text.
//!
//! The portals do this on every desktop, also from inside of a Flatpak. Where there are none, `xdg-open` opens things, and
//! nobody can choose a file.

use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::atomic::{AtomicU32, Ordering::Relaxed},
    thread,
};

use percent_encoding::{AsciiSet, CONTROLS, percent_decode_str, utf8_percent_encode};
use trochlea_core::Trouble;
use trochlea_screens::messages::Around;
use zbus::{
    blocking::{Connection, Proxy},
    zvariant::{OwnedObjectPath, OwnedValue, Value},
};

use crate::{disk::refused, world::Desktop};

const PORTAL: &str = "org.freedesktop.portal.Desktop";
const PLACE: &str = "/org/freedesktop/portal/desktop";
/// What an address of a file writes in another way.
const NOT_IN_A_PATH: &AsciiSet = &CONTROLS.add(b' ').add(b'%').add(b'?').add(b'#');

type Options<'a> = HashMap<&'a str, Value<'a>>;

/// The desktop that runs this app.
#[derive(Clone, Copy, Debug, Default)]
pub struct Portals;

impl Desktop for Portals {
    fn open(&self, what: &str) -> Result<(), Trouble> {
        let by_the_desktop = if what.starts_with('/') {
            show_folder(what)
        } else {
            show_address(what)
        };
        let Err(why) = by_the_desktop else {
            return Ok(());
        };
        tracing::info!(%why, "the desktop did not open it, trying xdg-open");
        let started = Command::new("xdg-open")
            .arg(what)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
        match started {
            Ok(status) if status.success() => Ok(()),
            _ => Err(refused(&"no program opens it")),
        }
    }

    fn choose_file(&self) -> Result<Option<PathBuf>, Trouble> {
        choose().map_err(|why| {
            tracing::warn!(%why, "no file chooser");
            refused(&"this desktop has no way to choose a file")
        })
    }
}

fn show_address(address: &str) -> zbus::Result<()> {
    let bus = Connection::session()?;
    let portal = Proxy::new(&bus, PORTAL, PLACE, "org.freedesktop.portal.OpenURI")?;
    let _: OwnedObjectPath = portal.call("OpenURI", &("", address, Options::new()))?;
    Ok(())
}

fn show_folder(folder: &str) -> zbus::Result<()> {
    let bus = Connection::session()?;
    let files = Proxy::new(
        &bus,
        "org.freedesktop.FileManager1",
        "/org/freedesktop/FileManager1",
        "org.freedesktop.FileManager1",
    )?;
    let address = format!("file://{}", utf8_percent_encode(folder, NOT_IN_A_PATH));
    files.call("ShowFolders", &([address.as_str()].as_slice(), ""))
}

/// Opens the chooser and waits until he is done. It has no words of ours: the desktop writes its own.
fn choose() -> zbus::Result<Option<PathBuf>> {
    static NEXT: AtomicU32 = AtomicU32::new(0);
    let bus = Connection::session()?;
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
