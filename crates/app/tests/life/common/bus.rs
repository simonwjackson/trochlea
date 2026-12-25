//! A bus of its own for a test, and never that of whoever runs it.

use std::{
    fs,
    io::{BufRead, BufReader},
    process::{Child, Command, Stdio},
};

pub struct OwnBus {
    daemon: Child,
    pub address: String,
    _folder: tempfile::TempDir,
}

impl Drop for OwnBus {
    fn drop(&mut self) {
        self.daemon.kill().unwrap();
        self.daemon.wait().unwrap();
    }
}

pub fn own_bus() -> OwnBus {
    let folder = tempfile::tempdir().unwrap();
    let settings = folder.path().join("bus.conf");
    let place = folder.path().display();
    fs::write(
        &settings,
        format!(
            "<busconfig><type>session</type><listen>unix:dir={place}</listen><policy context=\"default\">\
             <allow send_destination=\"*\"/><allow eavesdrop=\"true\"/><allow own=\"*\"/></policy></busconfig>"
        ),
    )
    .unwrap();
    let mut daemon = Command::new("dbus-daemon")
        .arg(format!("--config-file={}", settings.display()))
        .args(["--nofork", "--print-address"])
        .stdout(Stdio::piped())
        .spawn()
        .expect("dbus-daemon: run the tests with `nix develop` or `nix build`");
    let mut address = String::new();
    BufReader::new(daemon.stdout.take().unwrap())
        .read_line(&mut address)
        .unwrap();
    OwnBus {
        daemon,
        address: address.trim().to_owned(),
        _folder: folder,
    }
}
