//! One queue for every request, so that the parts of the app never ask at the same time.
//!
//! One request at a time and 2 seconds between two of them, 20 between two captions. What somebody waits
//! for goes before the night's work. A refusal stops that kind of request for 15 minutes for everybody.

use std::{
    collections::BTreeMap,
    sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError},
    time::Duration,
};

use jiff::{SignedDuration, Timestamp};
use serde::{Deserialize, Serialize};
use trochlea_core::Trouble;

use crate::{
    clock::Clock,
    memory::{Memory, Pause},
};

/// How long a kind of request stops after a refusal.
pub const REFUSED_FOR: SignedDuration = SignedDuration::from_mins(15);
/// How long it stays slower after that.
const SLOWER_FOR: SignedDuration = SignedDuration::from_hours(24);
const SLOWEST: u32 = 60;

/// The kinds of request. A refusal of one says nothing about the others.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    /// The number of the web page's version.
    Version,
    Search,
    Channel,
    List,
    Feed,
    Related,
    /// The watch page.
    Video,
    /// The endpoint `player`, when the watch page cannot be read.
    Player,
    Captions,
    /// What a link means, and whether a video is a Short.
    Link,
    /// `SponsorBlock`.
    Parts,
    /// A lookup with yt-dlp, which sends its own requests.
    Streams,
}

impl Kind {
    const fn gap(self) -> u32 {
        match self {
            Self::Captions => 20,
            _ => 2,
        }
    }
}

/// Who waits for the answer. The order counts: the first goes first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Urgency {
    /// Somebody looks at the screen and waits.
    Somebody,
    /// The night's work.
    Night,
}

#[derive(Clone, Copy, Debug)]
struct Ticket {
    number: u64,
    kind: Kind,
    urgency: Urgency,
}

#[derive(Debug, Default)]
struct Line {
    tickets: Vec<Ticket>,
    next_number: u64,
    /// Somebody asks right now.
    busy: bool,
    last: Option<Timestamp>,
    last_of: BTreeMap<Kind, Timestamp>,
}

#[derive(Debug)]
pub(crate) struct Queue {
    line: Mutex<Line>,
    moved: Condvar,
    clock: Arc<dyn Clock>,
    memory: Arc<Memory>,
}

/// The right to ask once. The gap to the next request begins when it is dropped.
#[derive(Debug)]
pub(crate) struct Turn<'a> {
    queue: &'a Queue,
    kind: Kind,
}

impl Drop for Turn<'_> {
    fn drop(&mut self) {
        let now = self.queue.clock.now();
        let mut line = self.queue.line();
        line.busy = false;
        line.last = Some(now);
        line.last_of.insert(self.kind, now);
        drop(line);
        self.queue.moved.notify_all();
    }
}

impl Line {
    /// After the clock was set back, the last request lies in the future. It then counts as sent right now:
    /// otherwise the gap would only end when the clock is back where it was, hours or years later.
    fn follow_the_clock(&mut self, now: Timestamp) {
        for since in self.last.iter_mut().chain(self.last_of.values_mut()) {
            *since = (*since).min(now);
        }
    }
}

impl Queue {
    pub fn new(clock: Arc<dyn Clock>, memory: Arc<Memory>) -> Self {
        Self {
            line: Mutex::default(),
            moved: Condvar::new(),
            clock,
            memory,
        }
    }

    fn line(&self) -> MutexGuard<'_, Line> {
        self.line.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Waits until this request may go.
    pub fn turn(&self, kind: Kind, urgency: Urgency) -> Result<Turn<'_>, Trouble> {
        let mut line = self.line();
        let number = line.next_number;
        line.next_number += 1;
        line.tickets.push(Ticket {
            number,
            kind,
            urgency,
        });
        loop {
            let now = self.clock.now();
            line.follow_the_clock(now);
            if let Some(until) = self.refused_until(kind, now) {
                line.tickets.retain(|ticket| ticket.number != number);
                drop(line);
                self.moved.notify_all();
                return Err(Trouble::Refused { until });
            }
            line = match self.first(&line, now) {
                Some((first, wait)) if first == number && !line.busy => {
                    if wait.is_zero() {
                        line.tickets.retain(|ticket| ticket.number != number);
                        line.busy = true;
                        return Ok(Turn { queue: self, kind });
                    }
                    // Wait without the lock: somebody more urgent may come in the meantime, and goes first then.
                    drop(line);
                    self.clock.wait(wait);
                    let line = self.line();
                    // It may be later than asked for: a suspended phone does not count the time it sleeps. Then somebody
                    // else can be first by now, and only this thread is awake to tell them.
                    self.moved.notify_all();
                    line
                }
                _ => self
                    .moved
                    .wait(line)
                    .unwrap_or_else(PoisonError::into_inner),
            };
        }
    }

    /// Whose turn is next, and how long the gap still lasts.
    fn first(&self, line: &Line, now: Timestamp) -> Option<(u64, Duration)> {
        let left = |since: Option<&Timestamp>, gap: u32| {
            let passed = since
                .map(|since| Duration::try_from(now.duration_since(*since)).unwrap_or_default());
            passed.map_or(Duration::ZERO, |passed| {
                Duration::from_secs(gap.into()).saturating_sub(passed)
            })
        };
        line.tickets
            .iter()
            .map(|ticket| {
                let wait = left(line.last.as_ref(), Kind::Version.gap()).max(left(
                    line.last_of.get(&ticket.kind),
                    self.gap(ticket.kind, now),
                ));
                (wait, ticket.urgency, ticket.number)
            })
            .min()
            .map(|(wait, _, number)| (number, wait))
    }

    fn gap(&self, kind: Kind, now: Timestamp) -> u32 {
        self.memory
            .read(|kept| {
                kept.pauses
                    .get(&kind)
                    .filter(|pause| now < pause.slower_until)
                    .map(|pause| pause.gap_seconds)
            })
            .unwrap_or_else(|| kind.gap())
    }

    fn refused_until(&self, kind: Kind, now: Timestamp) -> Option<Timestamp> {
        let until = self
            .memory
            .read(|kept| kept.pauses.get(&kind).map(|pause| pause.until))?;
        // A pause that seems longer than 15 minutes was written under a wrong clock.
        (now < until && until.duration_since(now) <= REFUSED_FOR).then_some(until)
    }

    /// YouTube refused. Everybody who asks for this kind now hears so without a request, and later goes slower.
    pub fn refused(&self, kind: Kind) -> Trouble {
        let now = self.clock.now();
        let slower_until = now.checked_add(SLOWER_FOR).unwrap_or(Timestamp::MAX);
        let trouble = self.pause(kind, slower_until, (self.gap(kind, now) * 2).min(SLOWEST));
        tracing::warn!(?kind, %trouble, "a pause");
        trouble
    }

    /// The server is down. Asking again at once is of no use, but nobody asked too fast.
    pub fn down(&self, kind: Kind) -> Trouble {
        let now = self.clock.now();
        let trouble = self.pause(kind, now, self.gap(kind, now));
        tracing::warn!(?kind, "the server is down");
        trouble
    }

    fn pause(&self, kind: Kind, slower_until: Timestamp, gap_seconds: u32) -> Trouble {
        let until = self.clock.now().checked_add(REFUSED_FOR);
        let until = until.unwrap_or(Timestamp::MAX);
        let pause = Pause {
            until,
            slower_until,
            gap_seconds,
        };
        self.memory.change(|kept| {
            kept.pauses.insert(kind, pause);
        });
        self.moved.notify_all();
        Trouble::Refused { until }
    }
}

#[cfg(test)]
#[path = "queue_tests.rs"]
mod tests;
