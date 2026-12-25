//! The middle: it takes what he asks for, gives it to the part that answers, and tells the screen what came.
//!
//! It has one thread, which waits for nothing but the next word. Everything that takes time runs beside it, see [`jobs`].
//! So the screen never waits, and a part that hangs or breaks off becomes a trouble on one page.

mod deeds;
mod first;
mod jobs;
mod links;
mod lists;
mod painters;
mod watching;

use std::{
    collections::BTreeMap,
    fmt,
    panic::{AssertUnwindSafe, catch_unwind},
    sync::{
        Arc, Mutex,
        mpsc::{self, Receiver, RecvTimeoutError, Sender},
    },
    thread,
    time::{Duration, Instant},
};

use jiff::Timestamp;
use trochlea_core::Trouble;
use trochlea_frame::Frames;
use trochlea_library::Library;
use trochlea_player::Event;
use trochlea_screens::messages::{Ask, Page, Tell};
use trochlea_youtube::YouTube;

use self::{
    deeds::Undos, first::First, jobs::Jobs, lists::Lists, painters::Painters, watching::Watching,
};
use crate::{
    album::Album,
    disk,
    door::{self, Door, Knock, Who},
    shelf::Shelf,
    streams::LateStreams,
    world::World,
};

/// Another start may be on its way out with the library in its hands. Longer than this, and it hangs.
const FOR_THE_LIBRARY: Duration = Duration::from_secs(10);
/// The first page waits so long for the library, to know what he watched of it. Then it is shown without that.
const FOR_WHAT_HE_WATCHED: Duration = Duration::from_millis(150);
/// A phone that slept does not count the time, so the middle looks at the clock now and then.
const LOOK_AT_THE_CLOCK: Duration = Duration::from_secs(5 * 60);
/// He closed the window. What he did last is saved within this time, or the app ends without it.
const TO_END: Duration = Duration::from_millis(900);

/// What the program around the app has to do.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outer {
    /// He started the app again: the window comes to the front. The token is that of the desktop.
    Front { token: Option<String> },
    /// Another window has the library since just now. This one hands over what it was started with, and ends.
    OtherWindow,
}

pub(crate) enum Word {
    Ask(Ask),
    Link(String),
    /// He is here: he started the app again.
    HeIsHere,
    /// Somebody looked at the clock.
    LookAtTheClock,
    Player(Event),
    Do(Box<dyn FnOnce(&mut Middle) + Send>),
    /// Somebody waits until the library has answered everything.
    Settle(Sender<()>),
    Close(Sender<()>),
}

/// What happens by itself at a time.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Due {
    /// The first page is shown, whether the library is open or not.
    FirstPage,
    /// The parts for watching get ready, so that the first video starts soon.
    WarmUp,
    Night,
    /// The video that did not go on is tried again.
    TryAgain,
}

/// The app without its window. Dropping it does not end it: see [`App::close`].
pub struct App {
    words: Sender<Word>,
}

impl fmt::Debug for App {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("App")
    }
}

impl App {
    /// Starts the parts. It comes back at once, and `tell` hears everything that a screen has to show, from other threads.
    ///
    /// `frames` gets the pictures of the video that plays.
    pub fn start(
        world: World,
        frames: Frames,
        tell: impl Fn(Tell) + Send + Sync + 'static,
        outer: impl Fn(Outer) + Send + Sync + 'static,
    ) -> Self {
        let (words, heard) = mpsc::channel();
        let app = Self {
            words: words.clone(),
        };
        thread::spawn(move || {
            let middle = Middle::new(world, words, frames, Arc::new(tell), Arc::new(outer));
            middle.run(&heard);
        });
        app
    }

    fn say(&self, word: Word) {
        // An error means that the app has ended.
        let _ = self.words.send(word);
    }

    /// He asks for something. This never waits.
    pub fn ask(&self, ask: Ask) {
        self.say(Word::Ask(ask));
    }

    /// He opened a link with the app (D46).
    pub fn open_link(&self, link: String) {
        self.say(Word::Link(link));
    }

    /// Time may have passed that the app did not notice: the device slept, or the clock was changed.
    pub fn look_at_the_clock(&self) {
        self.say(Word::LookAtTheClock);
    }

    /// Comes back when the library has answered everything that he asked for before, and the pages are told. For tests.
    #[doc(hidden)]
    pub fn settle(&self) {
        let (done, wait) = mpsc::channel();
        self.say(Word::Settle(done));
        let _ = wait.recv();
    }

    /// He closed the window. Comes back when what he did is saved, and within a second in any case. The program ends then.
    pub fn close(&self) {
        let (done, wait) = mpsc::channel();
        self.say(Word::Close(done));
        if wait.recv_timeout(TO_END).is_err() {
            tracing::warn!("the app ends without waiting for its parts");
        }
    }
}

type Told = Arc<dyn Fn(Tell) + Send + Sync>;

pub(crate) struct Middle {
    world: World,
    words: Sender<Word>,
    tell: Told,
    outer: Arc<dyn Fn(Outer) + Send + Sync>,
    frames: Frames,
    jobs: Jobs,
    due: BTreeMap<Due, Timestamp>,
    youtube: YouTube,
    album: Arc<Album>,
    shelf: Arc<Shelf>,
    streams: Arc<LateStreams>,
    painters: Painters,
    /// Missing until it is open, or for good when it does not open.
    library: Option<Arc<Library>>,
    door: Option<Door>,
    /// What he asked for before the library was open.
    waiting: Vec<Word>,
    /// Those who wait until nothing is on its way.
    settling: Vec<Sender<()>>,
    undos: Arc<Mutex<Undos>>,
    first: First,
    lists: Lists,
    watching: Watching,
}

impl Middle {
    fn new(
        world: World,
        words: Sender<Word>,
        frames: Frames,
        tell: Told,
        outer: Arc<dyn Fn(Outer) + Send + Sync>,
    ) -> Self {
        if let Err(why) = world.folders.make() {
            // The library says the same when it is opened, and then he reads it.
            tracing::error!(%why, "the folders of the app are not there");
        }
        let youtube = world.youtube();
        let album = Arc::new(Album::open(&world.folders.pictures()));
        Self {
            jobs: Jobs::new(words.clone()),
            due: BTreeMap::new(),
            painters: Painters::new(album.clone(), youtube.clone(), words.clone()),
            shelf: Arc::new(Shelf::open(&world.folders)),
            streams: Arc::new(LateStreams::new(world.clone(), youtube.clone())),
            library: None,
            door: None,
            waiting: Vec::new(),
            settling: Vec::new(),
            undos: Arc::default(),
            first: First::default(),
            lists: Lists::default(),
            watching: Watching::default(),
            album,
            youtube,
            world,
            words,
            tell,
            outer,
            frames,
        }
    }

    fn run(mut self, words: &Receiver<Word>) {
        self.begin();
        loop {
            match words.recv_timeout(self.nap()) {
                Ok(Word::Close(done)) => return self.close(done),
                Ok(word) => self.guarded(|middle| middle.hear(word)),
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return,
            }
            self.guarded(Self::on_time);
            if self.library.is_some() && !self.jobs.is_library_busy() {
                for done in self.settling.drain(..) {
                    let _ = done.send(());
                }
            }
        }
    }

    /// A fault in here must not end the app either. What it was about is lost, and everything else goes on.
    fn guarded(&mut self, act: impl FnOnce(&mut Self)) {
        if catch_unwind(AssertUnwindSafe(|| act(self))).is_err() {
            tracing::error!("the middle broke off, and goes on");
        }
    }

    pub(crate) fn tell(&self, tell: Tell) {
        (self.tell)(tell);
    }

    // Time.

    /// Until when nothing happens by itself.
    fn nap(&self) -> Duration {
        let job = self
            .jobs
            .next()
            .map(|until| until.saturating_duration_since(Instant::now()));
        let now = self.world.moment();
        let due = self.due.values().min();
        let due = due.map(|due| Duration::try_from(due.duration_since(now)).unwrap_or_default());
        job.into_iter()
            .chain(due)
            .fold(LOOK_AT_THE_CLOCK, Duration::min)
    }

    pub(crate) fn after(&mut self, what: Due, time: Duration) {
        let now = self.world.moment();
        self.due
            .insert(what, now.checked_add(time).unwrap_or(Timestamp::MAX));
    }

    fn on_time(&mut self) {
        self.give_up();
        let now = self.world.moment();
        while let Some((what, _)) = self.due.iter().find(|(_, due)| **due <= now) {
            let what = *what;
            self.due.remove(&what);
            match what {
                Due::FirstPage => self.tell_today(),
                Due::WarmUp => self.warm_up(),
                Due::Night => self.think(),
                Due::TryAgain => self.try_again(),
            }
        }
    }

    // The start and the end.

    fn begin(&mut self) {
        if self.shelf.shown().is_some() {
            self.after(Due::FirstPage, FOR_WHAT_HE_WATCHED);
        }
        self.after(Due::WarmUp, Duration::from_secs(2));
        self.open_library();
    }

    /// Waits for the library when another start still has it: the night's work ends as soon as somebody knocks.
    fn open_library(&mut self) {
        let (world, words, outer) = (self.world.clone(), self.words.clone(), self.outer.clone());
        thread::spawn(move || {
            let started = Instant::now();
            let mut knocked: Option<Instant> = None;
            let opened = loop {
                match Library::open(&world.folders.data, world.moment()) {
                    Err(Trouble::LibraryInUse) if started.elapsed() < FOR_THE_LIBRARY => {}
                    opened => break opened,
                }
                if knocked.is_none_or(|at| at.elapsed() > Duration::from_millis(300)) {
                    knocked = Some(Instant::now());
                    let front = Knock::Front {
                        link: None,
                        token: None,
                    };
                    if door::knock(&world.folders, &front) == Some(Who::Window) {
                        return outer(Outer::OtherWindow);
                    }
                }
                thread::sleep(Duration::from_millis(5));
            };
            let _ = words.send(Word::Do(Box::new(move |middle| middle.opened(opened))));
        });
    }

    pub(crate) fn opened(&mut self, opened: Result<(Library, Option<Trouble>), Trouble>) {
        let (library, damage) = match opened {
            Ok(opened) => opened,
            Err(why) => {
                self.due.remove(&Due::FirstPage);
                return self.tell(Tell::Library(why));
            }
        };
        self.library = Some(Arc::new(library));
        // What a killed app left of the video that was open.
        let _ = disk::remove(&self.world.folders.watching());
        let words = self.words.clone();
        let door = Door::open(&self.world.folders, Who::Window, move |knock| {
            let word = match knock {
                Knock::Front { link, token } => {
                    let _ = words.send(Word::Do(Box::new(move |middle| {
                        (middle.outer)(Outer::Front { token });
                    })));
                    link.map_or(Word::HeIsHere, Word::Link)
                }
                Knock::ItIsTime => Word::LookAtTheClock,
            };
            let _ = words.send(word);
        });
        self.door = door
            .inspect_err(|why| tracing::warn!(%why, "a second start will not find this window"))
            .ok();
        let restored = self.world.folders.restored();
        self.first.restored = match damage {
            Some(Trouble::LibraryRestored { copy }) => Some(copy),
            _ => disk::read(&restored),
        };
        let _ = disk::remove(&restored);
        self.start_from_library();
    }

    /// The library is there, for the first time or after he began again.
    pub(crate) fn start_from_library(&mut self) {
        self.due.remove(&Due::FirstPage);
        self.first.he_is_here(&self.world);
        self.sweep();
        self.look_for_a_start();
        self.tell_settings();
        for word in std::mem::take(&mut self.waiting) {
            self.hear(word);
        }
    }

    fn close(mut self, done: Sender<()>) {
        self.painters.close();
        self.first.app_ends();
        let player = self.watching.player.take();
        let watching = self.world.folders.watching();
        // Behind everything that he did before he closed the window.
        self.in_turn(
            self.asks_library("the end"),
            move || {
                if let Some(player) = player {
                    player.send(trochlea_player::Command::Stop);
                    player.finish();
                }
                let _ = disk::remove(&watching);
                let _ = done.send(());
                Ok(())
            },
            |_, _| {},
        );
        // The library stays open until the program ends: a page that is still being read holds it anyway.
        self.door = None;
    }

    // What he asks for.

    fn hear(&mut self, word: Word) {
        let word = match word {
            Word::Do(act) => return act(self),
            Word::Player(event) => return self.player_says(event),
            Word::LookAtTheClock => return self.think(),
            Word::Settle(done) => return self.settling.push(done),
            Word::Close(_) => return,
            other => other,
        };
        if self.library.is_none() && !needs_no_library(&word) {
            return self.waiting.push(word);
        }
        if self.library.is_some() && self.first.he_is_here(&self.world) {
            self.think();
        }
        match word {
            Word::Ask(ask) => self.answer(ask),
            Word::Link(link) => self.follow(link),
            _ => {}
        }
    }

    fn answer(&mut self, ask: Ask) {
        match ask {
            Ask::Show(page) => {
                self.goes_to_a_page();
                if page != Page::Playlist {
                    self.goes_on_from_the_link();
                }
                self.show(page);
            }
            Ask::More(page) => self.more(page),
            Ask::Picture(video) => self.painters.now(video),
            Ask::ShowToday => {
                self.shelf.show_next();
                self.tell_today();
                self.sweep();
            }
            Ask::Watch(video) => {
                self.goes_on_from_the_link();
                self.watch(video);
            }
            Ask::Control(control) => self.control(control),
            Ask::Do(deed) => self.deed(deed),
            Ask::Undo(deed) => self.undo(deed),
            Ask::Forget(video) => self.forget(video),
            Ask::Change(setting) => self.change(setting),
            Ask::ChooseExport => self.choose_export(),
            Ask::BeginAgain => self.begin_again(),
            Ask::Open(what) => self.open_outside(&what),
        }
    }

    /// Every page that he saw is told again, as it is now.
    pub(crate) fn renew(&mut self) {
        self.renew_lists();
        self.tell_today();
        self.tell_settings();
    }

    /// Only pictures of the pages that stay are kept.
    pub(crate) fn sweep(&mut self) {
        let (album, shelf) = (self.album.clone(), self.shelf.clone());
        self.beside(
            self.asks_library("old pictures"),
            move || {
                album.keep_only(&shelf.offered());
                Ok(())
            },
            |_, _| {},
        );
    }
}

/// What works when the library does not open: the browser, the folder of the damaged files, and the way to begin again.
const fn needs_no_library(word: &Word) -> bool {
    matches!(word, Word::Ask(Ask::BeginAgain | Ask::Open(_)))
}
