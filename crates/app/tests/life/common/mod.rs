//! A pretend phone: the real app with the real parts, an invented YouTube and an invented person, and a clock of its own.
//! No network and no screen. What a screen would show is written down.
#![allow(
    dead_code,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::missing_panics_doc
)] // Not every test needs all of it.

pub mod bus;
#[path = "../../../../picks/tests/common/mod.rs"]
pub mod invented;
pub mod outside;
#[path = "../../../../stream/tests/common/server.rs"]
pub mod server;

use std::{
    collections::BTreeSet,
    fs,
    path::{Path, PathBuf},
    sync::{Arc, Condvar, Mutex},
    thread,
    time::{Duration, Instant},
};

use jiff::{SignedDuration, Timestamp, ZonedDateTime, tz};
use serde_json::json;
use tempfile::TempDir;
use trochlea_app::{
    App, Desktop, Folders, Kit, Outer, Patience, Power, World,
    timer::{Nightly, Wakes},
};
use trochlea_core::{Trouble, Video, VideoId};
use trochlea_frame::Frames;
use trochlea_library::Library;
use trochlea_player::{Decode, Setup, SoundTo};
use trochlea_screens::messages::{Ask, Control, Listing, Offer, Page, Playback, Row, Tell, Today};
use trochlea_stream::{Folder, Shipped, Tools, Version};
use trochlea_youtube::{Clock, HandClock};

use invented::{channel, parts, video};
use outside::Outside;
use server::Server;

/// Long, because the computers that run the tests may be busy. Nothing waits longer than it has to.
const DEADLINE: Duration = Duration::from_secs(120);

pub fn from_nix(name: &str) -> PathBuf {
    std::env::var_os(name)
        .unwrap_or_else(|| {
            panic!("{name} is not set: run the tests with `nix develop` or `nix build`")
        })
        .into()
}

/// Whether the phone is at its cable.
#[derive(Debug)]
pub struct Cable(pub Mutex<bool>);

impl Power for Cable {
    fn is_charging(&self) -> bool {
        *self.0.lock().unwrap()
    }
}

/// The timer of a system. Somebody can switch it off without the app.
#[derive(Debug)]
pub struct Alarm(pub Mutex<Wakes>);

impl Nightly for Alarm {
    fn wakes(&self) -> Result<Wakes, Trouble> {
        Ok(*self.0.lock().unwrap())
    }

    fn switch(&self, on: bool) -> Result<(), Trouble> {
        *self.0.lock().unwrap() = if on { Wakes::On } else { Wakes::Off };
        Ok(())
    }
}

/// What the desktop was asked to do.
#[derive(Debug, Default)]
pub struct Around {
    pub opened: Mutex<Vec<String>>,
    pub file: Mutex<Option<PathBuf>>,
    /// This desktop opens no window to choose a file.
    pub has_no_chooser: Mutex<bool>,
}

impl Desktop for Around {
    fn open(&self, what: &str) -> Result<(), Trouble> {
        self.opened.lock().unwrap().push(what.to_owned());
        Ok(())
    }

    fn choose_file(&self) -> Result<Option<PathBuf>, Trouble> {
        if *self.has_no_chooser.lock().unwrap() {
            let why = "nobody has the name".to_owned();
            return Err(Trouble::Disk { why });
        }
        Ok(self.file.lock().unwrap().clone())
    }
}

/// Where the files of a phone are.
enum Place {
    Own(TempDir),
    /// Another program looks after it.
    Given(PathBuf),
}

/// A phone with its files. The app on it can be started, closed and killed.
pub struct Phone {
    folder: Place,
    pub clock: Arc<HandClock>,
    pub outside: Arc<Outside>,
    pub cable: Arc<Cable>,
    pub around: Arc<Around>,
    pub alarm: Arc<Alarm>,
    /// Where the streams of all videos come from. They are all the same minute.
    pub server: Server,
    pub patience: Patience,
}

/// Seven hours behind UTC. A clean system may have no time zone data.
pub fn zone() -> tz::TimeZone {
    tz::TimeZone::fixed(tz::offset(-7))
}

/// A moment in December 2026.
pub fn at(day: i8, hour: i8) -> Timestamp {
    invented::at(day, hour).timestamp()
}

impl Phone {
    pub fn new(now: Timestamp) -> Self {
        Self::with(Place::Own(tempfile::tempdir().unwrap()), now)
    }

    /// The phone in this folder, for a program of its own that a test starts and kills.
    pub fn found(folder: &Path, now: Timestamp) -> Self {
        Self::with(Place::Given(folder.to_owned()), now)
    }

    fn with(folder: Place, now: Timestamp) -> Self {
        let clock = Arc::new(HandClock::at(now));
        let videos = from_nix("TROCHLEA_VIDEOS");
        let files = ["h264.mp4", "opus.webm"];
        let phone = Self {
            folder,
            outside: Arc::new(Outside::new(clock.clone())),
            clock,
            cable: Arc::new(Cable(Mutex::new(false))),
            around: Arc::default(),
            alarm: Arc::new(Alarm(Mutex::new(Wakes::Off))),
            server: Server::new(files.map(|name| (name, fs::read(videos.join(name)).unwrap()))),
            patience: Patience::default(),
        };
        phone.yt_dlp_says(&json!({}));
        phone
    }

    pub fn path(&self) -> &Path {
        match &self.folder {
            Place::Own(folder) => folder.path(),
            Place::Given(folder) => folder,
        }
    }

    pub fn folders(&self) -> Folders {
        Folders::under(self.path())
    }

    pub fn now(&self) -> ZonedDateTime {
        self.clock.now().to_zoned_datetime(zone())
    }

    /// Tells the small program in place of yt-dlp what to answer.
    pub fn yt_dlp_says(&self, more: &serde_json::Value) {
        let end = at(31, 4).as_second();
        let address = |name: &str| format!("{}?expire={end}", self.server.address(name));
        let mut say = json!({
            "server": self.server.address(""), "expires": end,
            "formats": [
                { "format_id": "137", "protocol": "https", "vcodec": "avc1.4D401E", "acodec": "none", "width": 1920,
                  "height": 1080, "fps": 30, "dynamic_range": "SDR", "url": address("h264.mp4") },
                { "format_id": "251", "protocol": "https", "vcodec": "none", "acodec": "opus", "language": "en",
                  "language_preference": 10, "url": address("opus.webm") },
            ],
        });
        for (name, value) in more.as_object().unwrap() {
            say[name] = value.clone();
        }
        let cache = self.folders().data.join("yt-dlp/cache");
        fs::create_dir_all(&cache).unwrap();
        fs::write(cache.join("say.json"), say.to_string()).unwrap();
    }

    /// How often yt-dlp was asked for a stream.
    pub fn lookups(&self) -> usize {
        let asked = self.folders().data.join("yt-dlp/cache/asked");
        let asked = fs::read_to_string(asked).unwrap_or_default();
        asked
            .lines()
            .filter(|line| line.contains("watch?v="))
            .count()
    }

    pub fn world(&self) -> World {
        let releases = from_nix("TROCHLEA_RELEASES").join("start");
        let start = releases.join("2026.1.1");
        let sums = fs::read_to_string(start.join("SHA2-256SUMS")).unwrap();
        World {
            folders: self.folders(),
            clock: self.clock.clone(),
            zone: Arc::new(zone),
            net: self.outside.clone(),
            releases: Arc::new(Folder(releases)),
            power: self.cable.clone(),
            desktop: self.around.clone(),
            nightly: self.alarm.clone(),
            language: "en_US.UTF-8".to_owned(),
            kit: Kit {
                tools: Tools {
                    python: from_nix("TROCHLEA_PYTHON"),
                    quickjs: from_nix("TROCHLEA_QUICKJS"),
                    certificates: None,
                },
                shipped: Shipped {
                    file: start.join("yt-dlp"),
                    version: Version::read("2026.1.1").unwrap(),
                    sha256: sums.split(' ').next().unwrap().to_owned(),
                },
            },
            player: Setup {
                sound_to: SoundTo::Nowhere,
                volume: 0.0,
                decode: Decode::OnlyProcessor,
            },
            patience: self.patience,
        }
    }

    /// He starts the app.
    pub fn open(&self) -> Window {
        let told: Arc<(Mutex<Vec<Tell>>, Condvar)> = Arc::default();
        let outer: Arc<Mutex<Vec<Outer>>> = Arc::default();
        let (writes, second) = (told.clone(), outer.clone());
        let app = App::start(
            self.world(),
            Frames::new(|| {}),
            move |tell| {
                writes.0.lock().unwrap().push(tell);
                writes.1.notify_all();
            },
            move |what| second.lock().unwrap().push(what),
        );
        Window { app, told, outer }
    }

    /// He closes the window. A real app is gone then. Here its threads finish what they do, and this waits for them.
    pub fn close(&self, window: Window) {
        window.app.close();
        drop(window);
        let started = Instant::now();
        while Library::open(&self.folders().data, self.clock.now()).is_err() {
            assert!(started.elapsed() < DEADLINE, "somebody keeps the library");
            thread::sleep(Duration::from_millis(20));
        }
    }

    /// The invented person on the evening after the import, with the first page.
    pub fn with_a_first_day(&self) -> Window {
        *self.around.file.lock().unwrap() = Some(export(self));
        let window = self.open();
        window.app.ask(Ask::ChooseExport);
        let day = trochlea_core::Day::at(&self.now()).date().day();
        window.day(day);
        // The night goes on with other pictures for a moment.
        window.settled();
        fs::remove_dir_all(self.path().join("Takeout")).unwrap();
        window
    }

    /// Every file of the app that holds one of these words, with the word.
    pub fn traces(&self, words: &[&str]) -> Vec<String> {
        let mut found = Vec::new();
        for file in files(self.path()) {
            // The small program in place of yt-dlp writes down what it was asked. The real one does not.
            if file.ends_with("yt-dlp/cache/asked") {
                continue;
            }
            let bytes = fs::read(&file).unwrap_or_default();
            for word in words {
                let named = file.to_string_lossy().contains(word);
                if named
                    || bytes
                        .windows(word.len())
                        .any(|part| part == word.as_bytes())
                {
                    found.push(format!("{word} in {}", file.display()));
                }
            }
        }
        found
    }
}

pub fn files(folder: &Path) -> Vec<PathBuf> {
    let mut all = Vec::new();
    for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
        let kind = entry.file_type().unwrap();
        if kind.is_dir() {
            all.extend(files(&entry.path()));
        } else if kind.is_file() {
            all.push(entry.path());
        }
    }
    all
}

/// The app while it runs, and everything that it told.
pub struct Window {
    pub app: App,
    told: Arc<(Mutex<Vec<Tell>>, Condvar)>,
    pub outer: Arc<Mutex<Vec<Outer>>>,
}

/// A place in what was told. Only what comes after it counts.
#[derive(Clone, Copy, Debug, Default)]
pub struct Since(pub usize);

impl Window {
    pub fn now(&self) -> Since {
        Since(self.told.0.lock().unwrap().len())
    }

    /// Waits for the first word that fits, told after this place.
    pub fn wait<T>(&self, what: &str, since: Since, fits: impl Fn(&Tell) -> Option<T>) -> T {
        let started = Instant::now();
        let mut told = self.told.0.lock().unwrap();
        loop {
            if let Some(found) = told[since.0..].iter().find_map(&fits) {
                return found;
            }
            let left = DEADLINE.checked_sub(started.elapsed());
            let Some(left) = left else {
                let last: Vec<String> = told.iter().rev().take(12).map(short).collect();
                panic!("never: {what}. The last words, the newest first: {last:#?}");
            };
            told = self.told.1.wait_timeout(told, left).unwrap().0;
        }
    }

    /// The place of the first word that fits.
    pub fn place_of(&self, fits: impl Fn(&Tell) -> bool) -> usize {
        let told = self.told.0.lock().unwrap();
        told.iter().position(fits).expect("it was told")
    }

    /// He plays a video, jumps to this place, looks for a second, and leaves.
    pub fn watch_to(&self, video: &Video, to_ms: u32) {
        let since = self.now();
        self.app.ask(Ask::Watch(video.clone()));
        let plays = |from: u32| {
            move |tell: &Tell| match tell {
                Tell::Playback(Playback::Playing { at_ms }) if *at_ms >= from => Some(()),
                _ => None,
            }
        };
        self.wait("it plays", since, plays(0));
        self.app.ask(Ask::Control(Control::Jump { to_ms }));
        self.wait("the place", since, plays(to_ms));
        self.app.ask(Ask::Control(Control::Stop));
        self.settled();
    }

    pub fn ever<T>(&self, since: Since, fits: impl Fn(&Tell) -> Option<T>) -> Option<T> {
        self.told.0.lock().unwrap()[since.0..].iter().find_map(fits)
    }

    /// The last word that fits.
    pub fn last<T>(&self, fits: impl Fn(&Tell) -> Option<T>) -> Option<T> {
        self.told.0.lock().unwrap().iter().rev().find_map(fits)
    }

    /// Asks, and waits for the first word after that.
    pub fn ask<T>(&self, what: &str, ask: Ask, fits: impl Fn(&Tell) -> Option<T>) -> T {
        let since = self.now();
        self.app.ask(ask);
        self.wait(what, since, fits)
    }

    pub fn day(&self, day: i8) -> Vec<Offer> {
        self.wait(&format!("the page of the {day}th"), Since(0), |tell| {
            page_of(tell, day)
        })
    }

    pub fn rows(&self, what: &str, page: Page) -> Vec<Row> {
        self.ask(what, Ask::Show(page), rows_of)
    }

    /// Comes back when everything that he asked for before is done, and told.
    pub fn settled(&self) {
        self.app.settle();
    }
}

fn short(tell: &Tell) -> String {
    format!("{tell:?}").chars().take(300).collect()
}

/// The twelve of a day, when this is the page of that day.
pub fn page_of(tell: &Tell, wanted: i8) -> Option<Vec<Offer>> {
    match tell {
        Tell::Today(Today::Page { day, twelve, .. }) if day.date().day() == wanted => {
            Some(twelve.clone())
        }
        _ => None,
    }
}

/// The rows of any list.
pub fn rows_of(tell: &Tell) -> Option<Vec<Row>> {
    match tell {
        Tell::New(Listing::Rows { rows, .. })
        | Tell::History(Listing::Rows { rows, .. })
        | Tell::Found(_, Listing::Rows { rows, .. })
        | Tell::Channel {
            videos: Listing::Rows { rows, .. },
            ..
        } => Some(rows.clone()),
        _ => None,
    }
}

pub fn ids(offers: &[Offer]) -> BTreeSet<VideoId> {
    offers
        .iter()
        .map(|offer| offer.pick.video.id.clone())
        .collect()
}

/// The invented person: eight channels, and thirty videos of nine channels, as an export of YouTube.
pub const FOLLOWS: [usize; 8] = [12, 24, 37, 49, 61, 74, 86, 95];
pub const WATCHED: [usize; 9] = [12, 24, 37, 110, 122, 133, 145, 157, 170];

pub fn watched_before() -> impl Iterator<Item = VideoId> {
    (0..30).map(|n| video(WATCHED[n % 9], 20 + n))
}

/// As the invented YouTube names it. The id is in it, so no other video has this title.
pub fn title(id: &VideoId) -> String {
    format!("How to repair {}", id.as_str())
}

/// Writes the export of the person, and gives its folder.
pub fn export(phone: &Phone) -> PathBuf {
    let folder = phone.path().join("Takeout");
    fs::create_dir_all(&folder).unwrap();
    let mut channels = "Channel Id,Channel Url,Channel Title\n".to_owned();
    for number in FOLLOWS {
        let one = channel(number);
        let id = one.id.as_str();
        channels += &format!("{id},http://www.youtube.com/channel/{id},{}\n", one.name);
    }
    fs::write(folder.join("subscriptions.csv"), channels).unwrap();
    let last = at(20, 12);
    let entries: Vec<_> = watched_before()
        .enumerate()
        .map(|(n, id)| {
            let of = channel(parts(id.as_str()).0);
            let when = last - SignedDuration::from_hours(i64::try_from(n).unwrap());
            json!({
                "header": "YouTube", "title": format!("Watched {}", title(&id)),
                "titleUrl": format!("https://www.youtube.com/watch?v={}", id.as_str()),
                "subtitles": [{ "name": of.name, "url": format!("https://www.youtube.com/channel/{}", of.id.as_str()) }],
                "time": when.to_string(), "products": ["YouTube"],
            })
        })
        .collect();
    fs::write(
        folder.join("watch-history.json"),
        serde_json::to_vec(&entries).unwrap(),
    )
    .unwrap();
    folder
}

/// The invented streams have one minute, whatever the page of a video says.
pub fn a_minute(video: &Video) -> Video {
    Video {
        seconds: Some(60),
        ..video.clone()
    }
}
