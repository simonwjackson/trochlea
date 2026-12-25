//! The night's work (D48): new videos, picks, pictures, and the new page in the place of the old one.
//!
//! It can be killed at any moment and goes on where it stopped: every answer of YouTube is in the folder of the night,
//! every picture in a folder of its own, and the page changes in one step.
//!
//! ```text
//! look for new videos    New can be shown
//! choose                 the set
//! prepare twelve         their pictures
//! today.json             the new page is there
//! new.json               what the next night starts from
//! the folder goes        the night is over
//! more pictures          for New, and for what comes after the twelve
//! yt-dlp                 a new version when there is one, and YouTube's player for the first lookup of the day
//! ```

use std::{
    sync::{
        Arc, Mutex, TryLockError,
        atomic::{AtomicBool, Ordering::SeqCst},
    },
    time::Duration,
};

use serde::{Deserialize, Serialize};
use trochlea_core::{
    Channel, ChannelId, DailySet, Day, Trouble, VideoId, day::FIRST_HOUR, pick::TWELVE,
};
use trochlea_library::{Library, PAGE};
use trochlea_picks::{self as picks, Past, Reads, Watched};
use trochlea_stream::Occasion;
use trochlea_youtube::{Answer, Net, NetTrouble, Request, YouTube};

use crate::{
    album::Album,
    disk,
    door::{self, Door, Knock, Who},
    power::Power,
    shelf::Shelf,
    streams::LateStreams,
    world::World,
};

/// What a night tells while it works.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum News {
    /// The New page has what came out since the last night.
    New,
    /// The new set is in place.
    Placed,
}

/// What is still to do for a day.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Due {
    Page,
    /// The page is there, but nobody looked after yt-dlp yet.
    Tending,
    Nothing,
}

#[derive(Serialize, Deserialize)]
struct Tended {
    day: Day,
}

pub(crate) fn due(world: &World, shelf: &Shelf, day: Day) -> Due {
    if shelf.day() != Some(day) || shelf.is_night_open() {
        Due::Page
    } else if disk::read::<Tended>(&world.folders.tended()).is_none_or(|tended| tended.day != day) {
        Due::Tending
    } else {
        Due::Nothing
    }
}

/// Whether there is anything that the picks can start from: a channel he follows, or a video he watched (D44).
pub(crate) fn has_a_start(library: &Library) -> Result<bool, Trouble> {
    Ok(!library.followed()?.is_empty() || !library.seeds(1)?.is_empty())
}

/// The library, and a day that always goes on after the twelve. What endless mode shows costs no request, and when he
/// switches it on at noon, the rest of the day is there (D13).
struct WholeDay<'a>(&'a Library);

impl Past for WholeDay<'_> {
    fn followed(&self) -> Result<Vec<Channel>, Trouble> {
        Past::followed(self.0)
    }

    fn watched(&self, at_most: u32) -> Result<Vec<Watched>, Trouble> {
        self.0.watched(at_most)
    }

    fn is_done_with(&self, video: &VideoId) -> Result<bool, Trouble> {
        self.0.is_done_with(video)
    }

    fn is_refused(&self, video: &VideoId, channel: &ChannelId) -> Result<bool, Trouble> {
        Past::is_refused(self.0, video, channel)
    }

    fn is_endless(&self) -> Result<bool, Trouble> {
        Ok(true)
    }
}

/// Everything that a night works with.
#[derive(Clone, Debug)]
pub(crate) struct Night {
    pub world: World,
    pub library: Arc<Library>,
    pub youtube: YouTube,
    pub album: Arc<Album>,
    pub shelf: Arc<Shelf>,
    pub streams: Arc<LateStreams>,
    /// Two nights at once would write into one folder. An earlier one that hangs keeps this.
    pub one: Arc<Mutex<()>>,
    /// Nobody needs what is left to do now. It is done another time.
    pub ends: Arc<AtomicBool>,
}

impl Night {
    /// Does what is due. `may_tend`: nobody waits for a stream now.
    ///
    /// # Errors
    /// What stopped the page: see [`picks::choose`]. The next call goes on from there.
    pub fn run(&self, may_tend: bool, news: &dyn Fn(News)) -> Result<(), Trouble> {
        let _one = match self.one.try_lock() {
            Err(TryLockError::WouldBlock) => return Err(Trouble::NotAnswering),
            Ok(one) => one,
            Err(TryLockError::Poisoned(one)) => one.into_inner(),
        };
        let now = self.world.now();
        let day = Day::at(&now);
        if due(&self.world, &self.shelf, day) == Due::Page {
            self.page(day, news)?;
            self.more_pictures();
        }
        if may_tend && !self.ends.load(SeqCst) && due(&self.world, &self.shelf, day) == Due::Tending
        {
            self.tend(day);
        }
        self.album.rest();
        Ok(())
    }

    fn page(&self, day: Day, news: &dyn Fn(News)) -> Result<(), Trouble> {
        let night = picks::Night {
            day,
            now: self.world.now(),
            reads: Reads::of_language(&self.world.language),
            before: self.shelf.begin_night()?,
        };
        let is_first = self.shelf.day().is_none();
        let set = loop {
            let followed = self.library.followed()?;
            let set = self.choose(&night, news)?;
            // Somebody new goes on following while his first twelve are chosen, and they stay all day. So the later ones
            // count too. What was asked before is known, and all rounds together keep the limit of one night.
            if !is_first || self.ends.load(SeqCst) || self.library.followed()? == followed {
                break set;
            }
        };
        if let Some(set) = set {
            self.pictures(set.twelve.iter().map(|pick| &pick.video.id));
            // A page without its pictures would be the page of the whole day. The next start makes them first.
            if self.ends.load(SeqCst) {
                return Err(Trouble::Offline);
            }
            self.shelf.place(set)?;
        }
        self.shelf.end_night(&self.library, self.world.moment())?;
        news(News::Placed);
        Ok(())
    }

    /// The set of the day. `None` when it is there: the app was killed right after it was placed.
    fn choose(
        &self,
        night: &picks::Night,
        news: &dyn Fn(News),
    ) -> Result<Option<DailySet>, Trouble> {
        let (past, folder) = (WholeDay(&self.library), self.shelf.night_folder());
        let tonight = picks::look_for_new(night, &past, &self.youtube, &folder)?;
        self.shelf.found_tonight(tonight);
        news(News::New);
        if self.shelf.day() == Some(night.day) {
            return Ok(None);
        }
        picks::choose(night, &past, &self.youtube, &folder).map(Some)
    }

    /// A video without a picture is still a video. The window asks for it again.
    fn pictures<'a>(&self, videos: impl Iterator<Item = &'a VideoId>) {
        for video in videos {
            if self.ends.load(SeqCst) {
                return;
            }
            match self.album.make(video, &self.youtube) {
                Ok(_) => {}
                Err(why @ (Trouble::Offline | Trouble::Disk { .. })) => {
                    tracing::warn!(%why, "the other pictures have to wait");
                    return;
                }
                Err(why) => tracing::info!(%why, "a video has no picture"),
            }
        }
    }

    /// The first page of New, and what stands after the twelve.
    fn more_pictures(&self) {
        let new = self.shelf.new_page(&self.library, self.world.moment());
        let new = new.map(|page| page.cards).unwrap_or_default();
        let new = new.iter().take(PAGE as usize).map(|card| &card.video.id);
        let endless = self.library.settings().is_ok_and(|now| now.endless);
        let newest: Option<DailySet> = disk::read(&self.world.folders.today());
        let more = newest.filter(|_| endless).map(|set| set.more);
        let more = more.unwrap_or_default();
        self.pictures(new.chain(more.iter().take(TWELVE).map(|pick| &pick.video.id)));
    }

    /// Looks after yt-dlp once a day, and lets it read YouTube's player, so that the first video of the day starts soon.
    fn tend(&self, day: Day) {
        let streams = match self.streams.get() {
            Ok(streams) => streams,
            Err(why) => return tracing::warn!(%why, "yt-dlp does not open"),
        };
        if let Some(trial) = self.shelf.one_that_plays() {
            match streams.update(&*self.world.releases, Occasion::Daily, &trial) {
                Ok(updated) => tracing::info!(?updated, "yt-dlp was looked after"),
                // Without a network there is nothing to say about today.
                Err(Trouble::Offline) => return,
                Err(why) => tracing::warn!(%why, "yt-dlp was not looked after"),
            }
        }
        match streams.prepare() {
            Ok(()) => {}
            Err(Trouble::Offline) => return,
            Err(why) => tracing::warn!(%why, "YouTube's player was not read"),
        }
        if let Err(why) = disk::replace(&self.world.folders.tended(), &Tended { day }) {
            tracing::warn!(%why, "yt-dlp will be looked after once more");
        }
    }
}

/// The network as long as the device is charging. When he takes it off the cable, the night stops as if there was no
/// network, and goes on another time (D48).
struct WhileCharging {
    net: Arc<dyn Net>,
    power: Arc<dyn Power>,
}

impl Net for WhileCharging {
    fn send(&self, request: Request) -> Result<Answer, NetTrouble> {
        if self.power.is_charging() {
            self.net.send(request)
        } else {
            Err(NetTrouble::Offline)
        }
    }
}

/// What came of the night's work without a window.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Alone {
    Done,
    /// It is before four in the morning, everything is done, or the device is not charging.
    NotNow,
    /// The app is open. It does the work itself.
    AppIsOpen,
    /// He never used the app, or follows nobody and watched nothing.
    NobodyToWorkFor,
    Stopped(Trouble),
}

/// The night's work in a program of its own, while no window is open. When a window opens, this program ends at once:
/// `give_way` is called, and must not come back.
#[must_use]
pub fn alone(world: &World, give_way: impl Fn() + Send + 'static) -> Alone {
    let folders = &world.folders;
    if door::knock(folders, &Knock::ItIsTime).is_some() {
        return Alone::AppIsOpen;
    }
    let now = world.now();
    let shelf = Shelf::open(folders);
    if now.hour() < FIRST_HOUR
        || due(world, &shelf, Day::at(&now)) == Due::Nothing
        || !world.power.is_charging()
    {
        return Alone::NotNow;
    }
    if !folders.data.is_dir() {
        return Alone::NobodyToWorkFor;
    }
    match folders
        .make()
        .and_then(|()| at_work(world, shelf, give_way))
    {
        Ok(done) => done,
        // A window is just opening.
        Err(Trouble::LibraryInUse) => Alone::AppIsOpen,
        Err(why) => Alone::Stopped(why),
    }
}

fn at_work(
    world: &World,
    shelf: Shelf,
    give_way: impl Fn() + Send + 'static,
) -> Result<Alone, Trouble> {
    let (library, damage) = Library::open(&world.folders.data, world.moment())?;
    if let Some(Trouble::LibraryRestored { copy }) = damage {
        // The next window finds a whole library, and has to say it all the same.
        disk::replace(&world.folders.restored(), &copy)?;
    }
    let _door = Door::open(&world.folders, Who::Night, move |knock| {
        // The app may open at any time, and it must not wait for a night. Nothing is lost by this.
        if matches!(knock, Knock::Front { .. }) {
            give_way();
        }
    })?;
    if !has_a_start(&library)? {
        return Ok(Alone::NobodyToWorkFor);
    }
    let world = World {
        net: Arc::new(WhileCharging {
            net: world.net.clone(),
            power: world.power.clone(),
        }),
        ..world.clone()
    };
    let youtube = world.youtube();
    let night = Night {
        album: Arc::new(Album::open(&world.folders.pictures())),
        streams: Arc::new(LateStreams::new(world.clone(), youtube.clone())),
        library: Arc::new(library),
        shelf: Arc::new(shelf),
        one: Arc::default(),
        ends: Arc::default(),
        youtube,
        world,
    };
    night.run(true, &|news| tracing::info!(?news, "the night"))?;
    night.album.keep_only(&night.shelf.offered());
    Ok(Alone::Done)
}

/// How long the app waits before it tries again: a minute, then twice as long each time, up to a quarter of an hour.
pub(crate) fn pause(tries: u32) -> Duration {
    Duration::from_secs(60 * 2_u64.pow(tries.min(4))).min(Duration::from_secs(15 * 60))
}
