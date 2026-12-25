//! The first page, and when the work for the next one begins.
//!
//! The night's work runs once for each day, after four in the morning. In the background it waits for the charger. When he
//! is here it does not: he opens the app and wants to see the new day (D48).

use std::{
    path::PathBuf,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering::SeqCst},
    },
    time::Duration,
};

use jiff::{Timestamp, ToSpan};
use trochlea_core::{DailySet, Day, Trouble, day::FIRST_HOUR};
use trochlea_library::Library;
use trochlea_screens::messages::{Notice, Offer, Tell, Today};

use super::{Due as Timer, Middle, Word};
use crate::{
    night::{self, Due, News, Night, has_a_start, pause},
    rows::{Dresser, waiting},
    timer,
    world::World,
};

/// After his first follow he likely follows more. The first twelve wait until he pauses, because they stay all day.
const UNTIL_HE_PAUSES: Duration = Duration::from_secs(60);
/// A night with 300 channels takes about 20 minutes. One that takes longer than this hangs.
const NIGHT_AT_MOST: Duration = Duration::from_secs(60 * 60);
const TIMER_AT_MOST: Duration = Duration::from_secs(60);
const TEND_AGAIN: Duration = Duration::from_secs(60 * 60);
/// How often the app looks whether the device charges now.
const LOOK_AT_THE_CHARGER: Duration = Duration::from_secs(5 * 60);

#[derive(Debug, Default)]
pub(crate) struct First {
    /// The number of the last look at the library. What an older one says is dropped.
    asked: u64,
    /// The copy that is in use since the library was damaged.
    pub restored: Option<Timestamp>,
    /// Where the damaged files are, when he began again.
    pub aside: Option<PathBuf>,
    /// The last request found no network.
    offline: bool,
    /// The last day on which he did something here.
    here: Option<Day>,
    /// Whether there is anything to start from. Missing until the library said it.
    has_a_start: Option<bool>,
    /// The timer was looked after in this run.
    is_woken: bool,
    /// A night of this run looked for new videos.
    looked: bool,
    /// He is still choosing whom to follow.
    pauses_at: Option<Timestamp>,
    night: NightIs,
    /// yt-dlp was looked after, or there was no network for that. Not again before this.
    tends_again: Option<Timestamp>,
    /// Two nights must never work at once, and one that hangs cannot be stopped.
    one: Arc<Mutex<()>>,
    /// The app ends, and a night has nobody to work for.
    ends: Arc<AtomicBool>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
enum NightIs {
    /// Nothing is due, or nobody looked yet.
    #[default]
    Quiet,
    /// It waits for the charger, and he is not here.
    WaitsForCharger,
    /// `page`: the page of the day is still missing. Otherwise only yt-dlp is looked after.
    Works { page: bool },
    /// It did not work, and is tried again.
    Failed {
        why: Trouble,
        tries: u32,
        again: Timestamp,
    },
}

impl First {
    /// He does something. True when it is the first time today.
    pub fn he_is_here(&mut self, world: &World) -> bool {
        let day = Day::at(&world.now());
        self.here.replace(day) != Some(day)
    }

    /// The night stops at its next step. It goes on with the next start, or when the timer finds nobody here.
    pub fn app_ends(&self) {
        self.ends.store(true, SeqCst);
    }
}

/// Four in the morning, the next one.
fn next_morning(world: &World) -> Option<Timestamp> {
    let now = world.now();
    let next = Day::at(&now).date().checked_add(1.day()).ok()?;
    let four = next.at(FIRST_HOUR, 0, 0, 0);
    let four = four.to_zoned_datetime(now.time_zone().clone()).ok()?;
    Some(four.timestamp())
}

const fn page(day: Day, twelve: Vec<Offer>, more: Vec<Offer>, notice: Option<Notice>) -> Tell {
    Tell::Today(Today::Page {
        day,
        twelve,
        more,
        notice,
    })
}

impl Middle {
    // The night's work.

    /// Asks the library whether there is anything to start from, and goes on from there.
    pub(crate) fn look_for_a_start(&mut self) {
        let Some(library) = self.library.clone() else {
            return;
        };
        self.in_turn(
            self.asks_library("a start"),
            move || has_a_start(&library),
            |middle, has| {
                // A disk that does not read has its own trouble. The page of yesterday is still there.
                if let Ok(has) = has {
                    middle.first.has_a_start = Some(has);
                    if has {
                        middle.let_it_be_woken();
                    }
                }
                middle.think();
                middle.tell_today();
            },
        );
    }

    /// From now on there is something to do at night (D48). This decides only once, and then the timer is his.
    fn let_it_be_woken(&mut self) {
        if std::mem::replace(&mut self.first.is_woken, true) {
            return;
        }
        let (folders, nightly) = (self.world.folders.clone(), self.world.nightly.clone());
        self.beside(
            self.asks_library("the timer").at_most(TIMER_AT_MOST),
            move || timer::begin(&folders, &*nightly),
            |_, begun| {
                if let Err(why) = begun {
                    // The night's work waits until he opens the app then. The next start tries again.
                    tracing::warn!(%why, "nothing wakes the app at night");
                }
            },
        );
    }

    /// He follows somebody new.
    pub(crate) fn he_chooses_whom_to_follow(&mut self) {
        if self.shelf.day().is_none() {
            let now = self.world.moment();
            self.first.pauses_at = now.checked_add(UNTIL_HE_PAUSES).ok();
        }
    }

    /// Decides whether the night's work begins now, and when to look again.
    pub(crate) fn think(&mut self) {
        let Some(library) = self.library.clone() else {
            return;
        };
        if matches!(self.first.night, NightIs::Works { .. }) {
            return;
        }
        let now = self.world.now();
        let (day, moment) = (Day::at(&now), now.timestamp());
        let due = night::due(&self.world, &self.shelf, day);
        let nothing_to_do = match due {
            Due::Nothing => true,
            Due::Page => self.first.has_a_start != Some(true),
            // A lookup of his would have to wait for it.
            Due::Tending => {
                self.watching.is_open()
                    || self.first.tends_again.is_some_and(|again| again > moment)
            }
        };
        if nothing_to_do {
            let four = next_morning(&self.world);
            let next = match due {
                Due::Tending => self.first.tends_again.into_iter().chain(four).min(),
                _ => four,
            };
            if let Some(next) = next.filter(|next| *next > moment) {
                self.due.insert(Timer::Night, next);
            }
            return;
        }
        if let NightIs::Failed { again, .. } = &self.first.night
            && *again > moment
        {
            let again = *again;
            self.due.insert(Timer::Night, again);
            return;
        }
        if let Some(pauses) = self.first.pauses_at.filter(|pauses| *pauses > moment) {
            self.due.insert(Timer::Night, pauses);
            return;
        }
        if self.first.here != Some(day) && !self.world.power.is_charging() {
            self.after(Timer::Night, LOOK_AT_THE_CHARGER);
            if self.first.night != NightIs::WaitsForCharger {
                self.first.night = NightIs::WaitsForCharger;
                self.tell_today();
            }
            return;
        }
        self.work(library, due == Due::Page);
    }

    fn work(&mut self, library: Arc<Library>, page: bool) {
        let tries = match self.first.night {
            NightIs::Failed { tries, .. } => tries,
            _ => 0,
        };
        self.first.night = NightIs::Works { page };
        self.first.pauses_at = None;
        self.tell_today();
        let night = Night {
            world: self.world.clone(),
            library,
            youtube: self.youtube.clone(),
            album: self.album.clone(),
            shelf: self.shelf.clone(),
            streams: self.streams.clone(),
            one: self.first.one.clone(),
            ends: self.first.ends.clone(),
        };
        let (words, may_tend) = (self.words.clone(), !self.watching.is_open());
        self.beside(
            self.asks_youtube("the night").at_most(NIGHT_AT_MOST),
            move || {
                night.run(may_tend, &|news| {
                    let _ = words.send(Word::Do(Box::new(move |middle| middle.night_says(news))));
                })
            },
            move |middle, done| middle.night_is_over(tries, done),
        );
    }

    fn night_says(&mut self, news: News) {
        match news {
            News::New => {
                self.first.looked = true;
                self.renew_lists();
            }
            News::Placed => {
                // Only yt-dlp is left, and nobody has to know of that.
                self.first.night = NightIs::Works { page: false };
                self.is_online();
                self.renew();
                self.sweep();
            }
        }
    }

    fn night_is_over(&mut self, tries: u32, done: Result<(), Trouble>) {
        let now = self.world.moment();
        self.first.night = match done {
            Ok(()) => {
                self.first.tends_again = now.checked_add(TEND_AGAIN).ok();
                NightIs::Quiet
            }
            Err(why) => {
                let later = now.checked_add(pause(tries)).unwrap_or(Timestamp::MAX);
                let again = match &why {
                    Trouble::Refused { until } => (*until).max(later),
                    // YouTube does not change back in a quarter of an hour, and each try costs requests.
                    Trouble::Changed { .. } => {
                        now.checked_add(Duration::from_secs(3600)).unwrap_or(later)
                    }
                    _ => later,
                };
                if why == Trouble::NotFound {
                    self.first.has_a_start = Some(false);
                }
                self.first.offline = why == Trouble::Offline;
                NightIs::Failed {
                    why,
                    tries: tries.saturating_add(1),
                    again,
                }
            }
        };
        // The pictures may be there also when the rest is not.
        self.renew_lists();
        self.tell_today();
        self.think();
    }

    /// The first night did not look for new videos yet, so nobody knows whether there are any.
    pub(crate) fn looks_for_the_first_time(&self) -> bool {
        !self.first.looked
            && self.shelf.day().is_none()
            && self.first.has_a_start != Some(false)
            && matches!(self.first.night, NightIs::Works { .. } | NightIs::Quiet)
    }

    // The network.

    /// What the last request says about the network.
    pub(crate) fn heard_from_the_network<T>(&mut self, answer: &Result<T, Trouble>) {
        match answer {
            Ok(_) => self.is_online(),
            Err(Trouble::Offline) if !self.first.offline => {
                self.first.offline = true;
                self.tell_today();
            }
            Err(_) => {}
        }
    }

    fn is_online(&mut self) {
        if !std::mem::take(&mut self.first.offline) {
            return;
        }
        if let NightIs::Failed {
            why: Trouble::Offline,
            again,
            ..
        } = &mut self.first.night
        {
            *again = Timestamp::MIN;
        }
        self.tell_today();
        self.think();
    }

    // What he sees.

    fn notice(&self) -> Option<Notice> {
        if self.shelf.has_next() {
            return Some(Notice::NextIsReady);
        }
        if let Some(copy) = self.first.restored {
            return Some(Notice::Restored { copy });
        }
        if self.first.offline {
            return Some(Notice::Offline);
        }
        match &self.first.night {
            NightIs::Works { page: true } => Some(Notice::NextIsBeingChosen),
            NightIs::WaitsForCharger => Some(Notice::NextWaitsForCharger),
            NightIs::Failed { why, .. } if *why != Trouble::NotFound => {
                Some(Notice::Trouble(why.clone()))
            }
            _ => None,
        }
    }

    /// The first page as it is now.
    pub(crate) fn tell_today(&mut self) {
        let Some(DailySet { day, twelve, more }) = self.shelf.shown() else {
            if let Some(today) = self.without_a_page() {
                self.first.asked += 1;
                self.tell(Tell::Today(today));
            }
            return;
        };
        self.first.asked += 1;
        let (asked, notice) = (self.first.asked, self.notice());
        let album = self.album.clone();
        let Some(library) = self.library.clone() else {
            let (twelve, more) = (waiting(&album, twelve), waiting(&album, more));
            return self.tell(page(day, twelve, more, notice));
        };
        self.in_turn(
            self.asks_library("the first page"),
            move || {
                let dresser = Dresser::new(&library, &album)?;
                // When he switches endless mode off, the rest of the day stays where it is, and is not shown.
                let more = if library.settings()?.endless {
                    more
                } else {
                    Vec::new()
                };
                Ok((dresser.offers(twelve)?, dresser.offers(more)?))
            },
            move |middle, offers| {
                if middle.first.asked != asked {
                    return;
                }
                match offers {
                    Ok((twelve, more)) => {
                        let missing = twelve.iter().filter(|offer| offer.picture.is_none());
                        let missing = missing.map(|offer| offer.pick.video.id.clone());
                        middle.painters.want(missing.collect());
                        middle.tell(page(day, twelve, more, notice.clone()));
                    }
                    Err(why) => tracing::error!(%why, "the first page stays as it was"),
                }
            },
        );
    }

    /// There was no night yet.
    fn without_a_page(&self) -> Option<Today> {
        Some(match (&self.first.night, self.first.has_a_start) {
            (_, None) => return None,
            (_, Some(false)) => Today::NothingToStartFrom,
            (NightIs::Failed { why, .. }, _) => Today::Trouble(why.clone()),
            (NightIs::WaitsForCharger, _) => Today::WaitsForCharger,
            _ => Today::BeingChosen,
        })
    }
}
