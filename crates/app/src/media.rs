//! Media keys, the buttons of a headset and the controls on a locked screen, by the MPRIS rules, and no sleep while a
//! video plays with a dark screen.
//!
//! The app has its name on the bus only while a video is open, so that the keys belong to whoever plays.

use std::{
    collections::HashMap,
    fmt,
    sync::{Arc, Mutex, MutexGuard, PoisonError, mpsc},
    thread,
};

use trochlea_screens::messages::{Playback, Tell};
use zbus::{
    blocking::{Connection, Proxy},
    zvariant::{ObjectPath, OwnedFd, Value},
};

const NAME: &str = "org.mpris.MediaPlayer2.trochlea";
const PLACE: &str = "/org/mpris/MediaPlayer2";
const PLAYER: &str = "org.mpris.MediaPlayer2.Player";
const TRACK: &str = "/io/github/simonwjackson/trochlea/video";

/// What he pressed outside of the window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Press {
    Play,
    Pause,
    Stop,
    /// To this place.
    Jump {
        to_ms: u32,
    },
    /// He wants to see the window.
    Front,
}

type Pressed = Arc<dyn Fn(Press) + Send + Sync>;

/// What the video does, as the bus tells it to others.
#[derive(Clone, Debug, Default, PartialEq)]
struct Now {
    title: String,
    channel: String,
    length_ms: u32,
    at_ms: u32,
    plays: bool,
}

type Shared = Arc<Mutex<Now>>;

fn held(now: &Shared) -> MutexGuard<'_, Now> {
    now.lock().unwrap_or_else(PoisonError::into_inner)
}

const fn micro(ms: u32) -> i64 {
    ms as i64 * 1000
}

fn milli(micro: i64) -> u32 {
    u32::try_from(micro.max(0) / 1000).unwrap_or(u32::MAX)
}

impl Now {
    const fn status(&self) -> &'static str {
        if self.plays { "Playing" } else { "Paused" }
    }

    fn about(&self) -> HashMap<&'static str, Value<'static>> {
        HashMap::from([
            (
                "mpris:trackid",
                Value::from(ObjectPath::from_static_str_unchecked(TRACK)),
            ),
            ("mpris:length", Value::from(micro(self.length_ms))),
            ("xesam:title", Value::from(self.title.clone())),
            ("xesam:artist", Value::from(vec![self.channel.clone()])),
        ])
    }
}

struct Root(Pressed);

#[zbus::interface(name = "org.mpris.MediaPlayer2")]
impl Root {
    fn raise(&self) {
        (self.0)(Press::Front);
    }

    fn quit(&self) {}

    #[zbus(property)]
    fn can_quit(&self) -> bool {
        false
    }

    #[zbus(property)]
    fn can_raise(&self) -> bool {
        true
    }

    #[zbus(property)]
    fn has_track_list(&self) -> bool {
        false
    }

    #[zbus(property)]
    fn identity(&self) -> &str {
        "Trochlea"
    }

    #[zbus(property)]
    fn desktop_entry(&self) -> &str {
        "trochlea"
    }

    #[zbus(property)]
    fn supported_uri_schemes(&self) -> Vec<String> {
        Vec::new()
    }

    #[zbus(property)]
    fn supported_mime_types(&self) -> Vec<String> {
        Vec::new()
    }
}

struct Controls {
    now: Shared,
    press: Pressed,
}

#[zbus::interface(name = "org.mpris.MediaPlayer2.Player")]
impl Controls {
    /// Nothing comes after a video (D17).
    fn next(&self) {}

    fn previous(&self) {}

    fn play(&self) {
        (self.press)(Press::Play);
    }

    fn pause(&self) {
        (self.press)(Press::Pause);
    }

    fn play_pause(&self) {
        let plays = held(&self.now).plays;
        (self.press)(if plays { Press::Pause } else { Press::Play });
    }

    fn stop(&self) {
        (self.press)(Press::Stop);
    }

    fn seek(&self, by: i64) {
        let at = micro(held(&self.now).at_ms);
        let to_ms = milli(at.saturating_add(by));
        (self.press)(Press::Jump { to_ms });
    }

    fn set_position(&self, track: ObjectPath<'_>, to: i64) {
        // The rules say so: a place in another video, or behind the end of this one, does nothing.
        let inside = (0..=micro(held(&self.now).length_ms)).contains(&to);
        if track.as_str() == TRACK && inside {
            (self.press)(Press::Jump { to_ms: milli(to) });
        }
    }

    fn open_uri(&self, _address: &str) {}

    #[zbus(property)]
    fn playback_status(&self) -> String {
        held(&self.now).status().to_owned()
    }

    #[zbus(property)]
    fn metadata(&self) -> HashMap<&'static str, Value<'static>> {
        held(&self.now).about()
    }

    #[zbus(property(emits_changed_signal = "false"))]
    fn position(&self) -> i64 {
        micro(held(&self.now).at_ms)
    }

    #[zbus(property)]
    fn rate(&self) -> f64 {
        1.0
    }

    #[zbus(property)]
    fn minimum_rate(&self) -> f64 {
        1.0
    }

    #[zbus(property)]
    fn maximum_rate(&self) -> f64 {
        1.0
    }

    /// The volume belongs to the system.
    #[zbus(property)]
    fn volume(&self) -> f64 {
        1.0
    }

    #[zbus(property)]
    fn can_go_next(&self) -> bool {
        false
    }

    #[zbus(property)]
    fn can_go_previous(&self) -> bool {
        false
    }

    #[zbus(property)]
    fn can_play(&self) -> bool {
        true
    }

    #[zbus(property)]
    fn can_pause(&self) -> bool {
        true
    }

    #[zbus(property)]
    fn can_seek(&self) -> bool {
        true
    }

    #[zbus(property)]
    fn can_control(&self) -> bool {
        true
    }
}

enum News {
    /// What to say from now on.
    Now(Now),
    /// He left the video.
    Left,
}

/// Knows what the screen is told, and says it to the bus. No call waits.
pub struct Media {
    news: mpsc::Sender<News>,
    now: Mutex<Now>,
}

impl fmt::Debug for Media {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Media")
    }
}

/// Where the bus is, for a test that has its own.
#[derive(Clone, Debug, Default)]
pub enum Bus {
    /// That of his session, and that of the system.
    #[default]
    His,
    At(String),
}

impl Bus {
    fn session(&self) -> zbus::Result<Connection> {
        match self {
            Self::His => Connection::session(),
            Self::At(address) => {
                zbus::blocking::connection::Builder::address(address.as_str())?.build()
            }
        }
    }
}

impl Media {
    #[must_use]
    pub fn new(bus: Bus, press: impl Fn(Press) + Send + Sync + 'static) -> Self {
        let (news, heard) = mpsc::channel();
        let press: Pressed = Arc::new(press);
        thread::spawn(move || {
            let mut stage = None;
            for news in heard {
                match news {
                    News::Now(now) => {
                        if stage.is_none() {
                            stage = Stage::set(&bus, &press)
                                .inspect_err(|why| tracing::info!(%why, "no media keys"))
                                .ok();
                        }
                        if let Some(stage) = &mut stage {
                            stage.say(now);
                        }
                    }
                    News::Left => stage = None,
                }
            }
        });
        Self {
            news,
            now: Mutex::default(),
        }
    }

    /// The screen is told this.
    pub fn told(&self, tell: &Tell) {
        let mut now = self.now.lock().unwrap_or_else(PoisonError::into_inner);
        match tell {
            Tell::About(about) => {
                about.video.title.clone_into(&mut now.title);
                about.video.channel.name.clone_into(&mut now.channel);
                // Nothing plays yet. The keys are his when it does.
                return;
            }
            Tell::Playback(Playback::Opened { length_ms, .. }) => now.length_ms = *length_ms,
            Tell::Playback(Playback::Playing { at_ms }) => {
                now.at_ms = *at_ms;
                now.plays = true;
            }
            Tell::Playback(Playback::Paused { at_ms }) => {
                now.at_ms = *at_ms;
                now.plays = false;
            }
            Tell::Playback(Playback::Ended | Playback::Trouble(_)) => now.plays = false,
            _ => return,
        }
        let _ = self.news.send(News::Now(now.clone()));
    }

    /// He left the video.
    pub fn left(&self) {
        *self.now.lock().unwrap_or_else(PoisonError::into_inner) = Now::default();
        let _ = self.news.send(News::Left);
    }
}

/// The name on the bus. It goes when this is dropped, because its connection does.
struct Stage {
    bus: Connection,
    now: Shared,
    /// As long as it is held the device does not fall asleep, and the sound goes on with a dark screen.
    awake: Option<OwnedFd>,
}

impl Stage {
    fn set(bus: &Bus, press: &Pressed) -> zbus::Result<Self> {
        let (bus, now) = (bus.session()?, Shared::default());
        let controls = Controls {
            now: now.clone(),
            press: press.clone(),
        };
        bus.object_server().at(PLACE, Root(press.clone()))?;
        bus.object_server().at(PLACE, controls)?;
        bus.request_name(NAME)?;
        Ok(Self {
            bus,
            now,
            awake: None,
        })
    }

    fn say(&mut self, now: Now) {
        let before = std::mem::replace(&mut *held(&self.now), now.clone());
        let mut changed: HashMap<&str, Value<'_>> = HashMap::new();
        if before.plays != now.plays || before.title.is_empty() {
            changed.insert("PlaybackStatus", Value::from(now.status()));
        }
        if before.about() != now.about() {
            changed.insert("Metadata", Value::from(now.about()));
        }
        // Others count the seconds themselves. They only have to hear of a jump.
        let jumped = before.at_ms.abs_diff(now.at_ms) > 2500;
        let said = || -> zbus::Result<()> {
            if !changed.is_empty() {
                let nothing: &[&str] = &[];
                self.bus.emit_signal(
                    None::<&str>,
                    PLACE,
                    "org.freedesktop.DBus.Properties",
                    "PropertiesChanged",
                    &(PLAYER, &changed, nothing),
                )?;
            }
            if jumped {
                let place = micro(now.at_ms);
                self.bus
                    .emit_signal(None::<&str>, PLACE, PLAYER, "Seeked", &(place,))?;
            }
            Ok(())
        };
        if let Err(why) = said() {
            tracing::info!(%why, "the media keys do not know what plays");
        }
        if !now.plays {
            self.awake = None;
        } else if self.awake.is_none() && !before.plays {
            self.awake = stay_awake()
                .inspect_err(|why| tracing::info!(%why, "the device may fall asleep"))
                .ok();
        }
    }
}

fn stay_awake() -> zbus::Result<OwnedFd> {
    let system = Connection::system()?;
    let logind = Proxy::new(
        &system,
        "org.freedesktop.login1",
        "/org/freedesktop/login1",
        "org.freedesktop.login1.Manager",
    )?;
    // The last two words are for `systemd-inhibit --list`, which only a curious one reads.
    logind.call("Inhibit", &("sleep", "Trochlea", "a video plays", "block"))
}
