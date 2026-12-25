//! An address opens in the browser on every desktop: with a portal, with one that hangs, and without one.

use std::{
    collections::HashMap,
    fs,
    os::unix::fs::PermissionsExt,
    path::Path,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use crate::common::bus::{OwnBus, own_bus};
use trochlea_app::{Desktop, bus::Bus, desktop::Portals};
use zbus::{
    blocking::{Connection, connection::Builder},
    zvariant::{ObjectPath, OwnedObjectPath, OwnedValue},
};

const PORTAL: &str = "org.freedesktop.portal.Desktop";
const PLACE: &str = "/org/freedesktop/portal/desktop";
const ADDRESS: &str = "https://www.youtube.com/watch?v=inv0001cloc";
const PATIENCE: Duration = Duration::from_millis(400);

/// A portal that opens what it is told, and writes it down.
struct Opens(Arc<Mutex<Vec<String>>>);

#[zbus::interface(name = "org.freedesktop.portal.OpenURI")]
impl Opens {
    #[zbus(name = "OpenURI")]
    fn open_uri(
        &self,
        _parent: &str,
        address: &str,
        _options: HashMap<String, OwnedValue>,
    ) -> OwnedObjectPath {
        self.0.lock().unwrap().push(address.to_owned());
        ObjectPath::try_from("/org/freedesktop/portal/desktop/request/invented")
            .unwrap()
            .into()
    }
}

fn on(bus: &OwnBus) -> Connection {
    let address = Builder::address(bus.address.as_str()).unwrap();
    address.build().unwrap()
}

/// A program in place of `xdg-open`. It writes down the address and its environment, and then does this.
fn program(folder: &Path, then: &str) -> Portals {
    let opener = folder.join("opener");
    let place = folder.display();
    fs::write(
        &opener,
        format!("#!/bin/sh\necho \"$1\" >>{place}/opened\nenv >{place}/environment\n{then}\n"),
    )
    .unwrap();
    fs::set_permissions(&opener, fs::Permissions::from_mode(0o755)).unwrap();
    Portals {
        bus: Bus::default(),
        opener,
        patience: PATIENCE,
    }
}

fn opened(folder: &Path) -> String {
    fs::read_to_string(folder.join("opened")).unwrap_or_default()
}

#[test]
fn d25_a_portal_that_is_awake_opens_the_browser() {
    let (own, folder) = (own_bus(), tempfile::tempdir().unwrap());
    let (portal, asked) = (on(&own), Arc::default());
    portal
        .object_server()
        .at(PLACE, Opens(Arc::clone(&asked)))
        .unwrap();
    portal.request_name(PORTAL).unwrap();
    let desktop = Portals {
        bus: Bus::At(own.address.clone()),
        patience: Duration::from_secs(10),
        ..program(folder.path(), "")
    };
    desktop.open(ADDRESS).unwrap();
    assert_eq!(*asked.lock().unwrap(), [ADDRESS]);
    assert_eq!(opened(folder.path()), "", "once is enough");
}

#[test]
fn d25_without_a_portal_and_with_one_that_hangs_a_program_opens_it() {
    let own = own_bus();
    let nowhere = Bus::At("unix:path=/nowhere/at/all".to_owned());
    for (what, bus, hangs) in [
        ("no bus", nowhere, false),
        ("no portal", Bus::At(own.address.clone()), false),
        ("a portal that hangs", Bus::At(own.address.clone()), true),
    ] {
        let folder = tempfile::tempdir().unwrap();
        // It has the name, and answers nothing.
        let hanging = hangs.then(|| {
            let portal = on(&own);
            portal.request_name(PORTAL).unwrap();
            portal
        });
        let desktop = Portals {
            bus,
            ..program(folder.path(), "")
        };
        let started = Instant::now();
        desktop.open(ADDRESS).unwrap();
        assert_eq!(opened(folder.path()).trim(), ADDRESS, "{what}");
        assert_eq!(hangs, started.elapsed() >= PATIENCE, "{what}");
        // The browser must not get the plugins and the programs of this app.
        let environment = fs::read_to_string(folder.path().join("environment")).unwrap();
        assert!(std::env::var_os("TROCHLEA_PYTHON").is_some());
        assert!(!environment.contains("TROCHLEA_") && !environment.contains("GST_"));
        assert!(desktop.choose_file().is_err(), "{what}: it says so soon");
        drop(hanging);
    }
}

#[test]
fn a_program_that_fails_is_said_and_one_that_stays_is_not_waited_for() {
    let nowhere = Bus::At("unix:path=/nowhere/at/all".to_owned());
    let folder = tempfile::tempdir().unwrap();
    let with = |then: &str| Portals {
        bus: nowhere.clone(),
        ..program(folder.path(), then)
    };
    assert!(with("exit 3").open(ADDRESS).is_err());
    let missing = Portals {
        opener: folder.path().join("nothing"),
        ..with("")
    };
    assert!(missing.open(ADDRESS).is_err());
    // A browser that was not open yet stays in the hands of `xdg-open`.
    let started = Instant::now();
    with("sleep 20").open(ADDRESS).unwrap();
    assert!(started.elapsed() < Duration::from_secs(10));
}
