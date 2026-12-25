//! Media keys on a bus of their own, as a desktop sees them.

use std::{
    fs,
    io::{BufRead, BufReader},
    process::{Child, Command, Stdio},
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};

use trochlea_app::media::{Bus, Media, Press};
use trochlea_core::{Channel, ChannelId, Trouble, Video, VideoId};
use trochlea_screens::messages::{About, Playback, Tell};
use zbus::blocking::{Connection, Proxy, connection};

struct OwnBus {
    daemon: Child,
    address: String,
    _folder: tempfile::TempDir,
}

impl Drop for OwnBus {
    fn drop(&mut self) {
        self.daemon.kill().unwrap();
        self.daemon.wait().unwrap();
    }
}

fn own_bus() -> OwnBus {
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

const NAME: &str = "org.mpris.MediaPlayer2.trochlea";

fn is_there(bus: &Connection) -> bool {
    let all = Proxy::new(bus, "org.freedesktop.DBus", "/", "org.freedesktop.DBus").unwrap();
    all.call("NameHasOwner", &(NAME,)).unwrap()
}

fn until(what: &str, is_so: impl Fn() -> bool) {
    let started = Instant::now();
    while !is_so() {
        assert!(started.elapsed() < Duration::from_secs(20), "never: {what}");
        thread::sleep(Duration::from_millis(5));
    }
}

fn video() -> Video {
    Video {
        id: VideoId::new("inv0001cloc").unwrap(),
        title: "How a harbor clock keeps time in salt air".to_owned(),
        channel: Channel {
            id: ChannelId::new("UCinventedchannel0000001").unwrap(),
            name: "Harbor Clockworks".to_owned(),
        },
        seconds: Some(60),
        published: None,
        was_live: false,
    }
}

#[test]
fn a_headset_pauses_the_video_and_the_keys_are_free_afterwards() {
    let own = own_bus();
    let (tell, pressed) = mpsc::channel();
    let media = Media::new(Bus::At(own.address.clone()), move |press| {
        let _ = tell.send(press);
    });
    let bus = connection::Builder::address(own.address.as_str())
        .unwrap()
        .build()
        .unwrap();
    media.told(&Tell::About(About {
        video: video(),
        follows: false,
        captions: Vec::new(),
        moments: Vec::new(),
        cuts: Vec::new(),
    }));
    assert!(!is_there(&bus), "nothing plays yet");
    media.told(&Tell::Playback(Playback::Opened {
        length_ms: 60_000,
        lines: vec![1080],
        now: Some(1080),
    }));
    media.told(&Tell::Playback(Playback::Playing { at_ms: 12_000 }));
    until("the name on the bus", || is_there(&bus));

    let player = Proxy::new(
        &bus,
        NAME,
        "/org/mpris/MediaPlayer2",
        "org.mpris.MediaPlayer2.Player",
    )
    .unwrap();
    let status = || player.get_property::<String>("PlaybackStatus").unwrap();
    until("it plays", || status() == "Playing");
    let press = |name: &str| {
        let _: () = player.call(name, &()).unwrap();
        pressed.recv_timeout(Duration::from_secs(10)).unwrap()
    };
    assert_eq!(press("PlayPause"), Press::Pause);
    media.told(&Tell::Playback(Playback::Paused { at_ms: 12_500 }));
    until("it stands", || status() == "Paused");
    assert_eq!(press("PlayPause"), Press::Play);
    // Ten seconds on, in millionths.
    let _: () = player.call("Seek", &(10_000_000_i64,)).unwrap();
    assert_eq!(pressed.recv().unwrap(), Press::Jump { to_ms: 22_500 });

    media.told(&Tell::Playback(Playback::Trouble(Trouble::NotAnswering)));
    until("it does not play", || status() == "Paused");
    media.left();
    until("somebody else has the keys", || !is_there(&bus));
}
