//! The timer of the night, as the app asks systemd for it.

use std::{
    sync::{Arc, Mutex},
    time::Duration,
};

use crate::common::bus::{OwnBus, own_bus};
use trochlea_app::{
    bus::Bus,
    timer::{Nightly, Systemd, Wakes},
};
use zbus::{
    blocking::{Connection, connection::Builder},
    fdo,
    zvariant::{ObjectPath, OwnedObjectPath},
};

const NAME: &str = "org.freedesktop.systemd1";
const PLACE: &str = "/org/freedesktop/systemd1";
const TIMER: &str = "trochlea-night.timer";

type Changes = Vec<(String, String, String)>;

/// What systemd knows about the timer, and what it was told.
#[derive(Debug, Default)]
struct Known {
    state: Option<&'static str>,
    told: Vec<String>,
}

/// The part of systemd that the app talks to.
struct Manager(Arc<Mutex<Known>>);

impl Manager {
    fn told(&self, what: &str, of: &str) {
        self.0.lock().unwrap().told.push(format!("{what} {of}"));
    }
}

fn job() -> OwnedObjectPath {
    ObjectPath::try_from("/org/freedesktop/systemd1/job/1")
        .unwrap()
        .into()
}

#[zbus::interface(name = "org.freedesktop.systemd1.Manager")]
impl Manager {
    fn get_unit_file_state(&self, file: &str) -> fdo::Result<String> {
        assert_eq!(file, TIMER);
        let state = self.0.lock().unwrap().state;
        state
            .map(str::to_owned)
            .ok_or_else(|| fdo::Error::FileNotFound("no such unit".to_owned()))
    }

    fn enable_unit_files(&self, files: Vec<String>, runtime: bool, force: bool) -> (bool, Changes) {
        assert!(!runtime && !force, "it stays, and replaces nothing of his");
        self.told("enable", &files.join(" "));
        self.0.lock().unwrap().state = Some("enabled");
        (true, Changes::new())
    }

    fn disable_unit_files(&self, files: Vec<String>, runtime: bool) -> Changes {
        assert!(!runtime);
        self.told("disable", &files.join(" "));
        self.0.lock().unwrap().state = Some("disabled");
        Changes::new()
    }

    fn reload(&self) {
        self.told("reload", "");
    }

    fn start_unit(&self, unit: &str, _mode: &str) -> OwnedObjectPath {
        self.told("start", unit);
        job()
    }

    fn stop_unit(&self, unit: &str, _mode: &str) -> OwnedObjectPath {
        self.told("stop", unit);
        job()
    }
}

fn on(bus: &OwnBus) -> Connection {
    let address = Builder::address(bus.address.as_str()).unwrap();
    address.build().unwrap()
}

fn systemd(bus: Bus) -> Systemd {
    Systemd {
        bus,
        patience: Duration::from_secs(10),
    }
}

#[test]
fn d48_systemd_is_told_to_switch_the_timer() {
    let (own, known) = (own_bus(), Arc::new(Mutex::new(Known::default())));
    let manager = on(&own);
    manager
        .object_server()
        .at(PLACE, Manager(Arc::clone(&known)))
        .unwrap();
    manager.request_name(NAME).unwrap();
    let systemd = systemd(Bus::At(own.address.clone()));

    for (state, wakes) in [
        (None, Wakes::Never),
        (Some("masked"), Wakes::Never),
        (Some("static"), Wakes::On),
        (Some("enabled"), Wakes::On),
        (Some("disabled"), Wakes::Off),
    ] {
        known.lock().unwrap().state = state;
        assert_eq!(systemd.wakes().unwrap(), wakes, "{state:?}");
    }
    let told = || std::mem::take(&mut known.lock().unwrap().told);
    assert!(told().is_empty(), "to ask changes nothing");

    systemd.switch(true).unwrap();
    let on = [
        format!("enable {TIMER}"),
        "reload ".to_owned(),
        format!("start {TIMER}"),
    ];
    assert_eq!(told(), on);
    assert_eq!(systemd.wakes().unwrap(), Wakes::On);

    systemd.switch(false).unwrap();
    let off = [
        format!("stop {TIMER}"),
        format!("disable {TIMER}"),
        "reload ".to_owned(),
    ];
    assert_eq!(told(), off);
    assert_eq!(systemd.wakes().unwrap(), Wakes::Off);
}

#[test]
fn d48_a_system_without_systemd_has_no_timer_and_a_silent_one_is_a_trouble() {
    let nowhere = Bus::At("unix:path=/nowhere/at/all".to_owned());
    assert_eq!(systemd(nowhere).wakes().unwrap(), Wakes::Never);
    let own = own_bus();
    let bus = Bus::At(own.address.clone());
    assert_eq!(systemd(bus.clone()).wakes().unwrap(), Wakes::Never);
    // It has the name, and answers nothing.
    let silent = on(&own);
    silent.request_name(NAME).unwrap();
    let hasty = Systemd {
        bus,
        patience: Duration::from_millis(400),
    };
    assert!(hasty.wakes().is_err());
    assert!(hasty.switch(true).is_err());
}
