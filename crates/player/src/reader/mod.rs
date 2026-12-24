//! Reads a stream in pieces.
//!
//! YouTube slows down one long request to 7 Mbit/s and answers short ones at line speed. So two threads fetch pieces:
//! first the one under the reader, then those in front of it. A lost connection is tried again until it comes back. An
//! address that the server refuses is replaced by a fresh one of the same file, while what is in hand is still read.

mod fetch;
mod index;
mod source;

use std::{
    collections::BTreeMap,
    fmt,
    sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError},
    thread,
    time::{Duration, Instant},
};

use trochlea_core::Trouble;
use trochlea_stream::Address;
use ureq::Agent;

use fetch::{Lost, agent, fetch};
pub(crate) use source::Source;

/// Asks for a fresh address of the same format. It may take ten seconds.
pub(crate) type Renew = Arc<dyn Fn() -> Result<Address, Trouble> + Send + Sync>;

/// The front of a file with its index fits into this, also for a video of some hours.
const HEAD: u64 = 64 << 10;
/// So often the first bytes are asked for before the video counts as unreachable.
const OPENINGS: u32 = 4;
/// Between two tries of a lost piece.
const FIRST_PAUSE: Duration = Duration::from_millis(250);
const LONGEST_PAUSE: Duration = Duration::from_secs(3);

/// How a stream is read. The tests use small pieces.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Reading {
    pub piece: u64,
    /// Seconds of the video that are kept in front of the reader.
    pub lead: u32,
    /// And at most so many pieces.
    pub ahead: u64,
    /// Pieces that stay behind it, for a short jump back.
    pub behind: u64,
    /// Nothing for so long, and the connection counts as lost.
    pub patience: Duration,
}

impl Default for Reading {
    fn default() -> Self {
        Self {
            piece: 2 << 20,
            // Measured: this much bridges a connection that is lost for a minute.
            lead: 60,
            ahead: 12,
            behind: 4,
            patience: Duration::from_secs(8),
        }
    }
}

enum Slot {
    /// A thread fetches it.
    Coming,
    Here(Arc<Vec<u8>>),
}

/// How the address is.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Way {
    /// `proven`: a piece came since this address was new. A fresh one that brings nothing is not replaced again: each
    /// replacement costs a lookup.
    Good { proven: bool },
    /// Somebody asks for a fresh one.
    Renewing,
    /// There is none. What is in hand can still be read.
    Gone(Trouble),
}

struct State {
    address: Address,
    way: Way,
    pieces: BTreeMap<u64, Slot>,
    /// Where GStreamer reads.
    at: u64,
    /// Since when it waits for bytes that are not here.
    waits_since: Option<Instant>,
    /// GStreamer jumps, and a read that waits has to give up.
    interrupted: bool,
    closed: bool,
}

/// One stream. The threads end when it is closed.
pub(crate) struct Reader {
    size: u64,
    /// The first bytes. A fresh address must lead to the same file.
    head: Vec<u8>,
    /// What GStreamer sees behind the last byte: see `index`.
    tail: Vec<u8>,
    ahead: u64,
    reading: Reading,
    renew: Renew,
    state: Mutex<State>,
    changed: Condvar,
}

impl fmt::Debug for Reader {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Reader")
            .field("size", &self.size)
            .finish_non_exhaustive()
    }
}

/// What a read brought.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Got {
    Bytes(Vec<u8>),
    /// A jump came in between, or the reader was closed.
    Interrupted,
}

impl Reader {
    /// Asks for the first bytes, and begins to fetch. `seconds` is the length of the video.
    pub fn open(
        address: &Address,
        seconds: Option<u32>,
        reading: Reading,
        renew: Renew,
    ) -> Result<Arc<Self>, Trouble> {
        let agent = agent(reading.patience);
        let first = first_bytes(&agent, address, &renew)?;
        let lead = seconds.filter(|seconds| *seconds > 0).map(|seconds| {
            let in_a_second = first.total / u64::from(seconds);
            in_a_second.saturating_mul(reading.lead.into()) / reading.piece + 1
        });
        let reader = Arc::new(Self {
            size: first.total,
            tail: index::tail(&first.bytes).unwrap_or_default(),
            head: first.bytes,
            ahead: lead.unwrap_or(reading.ahead).clamp(2, reading.ahead.max(2)),
            reading,
            renew,
            state: Mutex::new(State {
                address: first.address,
                way: Way::Good { proven: false },
                pieces: BTreeMap::new(),
                at: 0,
                waits_since: None,
                interrupted: false,
                closed: false,
            }),
            changed: Condvar::new(),
        });
        // Two: the piece under the reader never waits behind one that is only for later.
        for _ in 0..2 {
            let (reader, agent) = (reader.clone(), agent.clone());
            thread::spawn(move || reader.work(&agent));
        }
        Ok(reader)
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn wait<'a>(&self, state: MutexGuard<'a, State>) -> MutexGuard<'a, State> {
        self.changed
            .wait(state)
            .unwrap_or_else(PoisonError::into_inner)
    }

    /// The length that GStreamer sees.
    pub fn length(&self) -> u64 {
        self.size + self.tail.len() as u64
    }

    fn last(&self) -> u64 {
        (self.size - 1) / self.reading.piece
    }

    /// Fetches pieces until the reader is closed.
    fn work(&self, agent: &Agent) {
        let mut pause = FIRST_PAUSE;
        while let Some((number, address)) = self.next() {
            let from = number * self.reading.piece;
            let to = (from + self.reading.piece).min(self.size) - 1;
            let piece = fetch(agent, &address, from, to).and_then(|piece| {
                // Another length is another file.
                if piece.total == self.size {
                    Ok(piece)
                } else {
                    Err(Lost::Refused(404))
                }
            });
            match piece {
                Ok(piece) => {
                    pause = FIRST_PAUSE;
                    let mut state = self.state();
                    state
                        .pieces
                        .insert(number, Slot::Here(Arc::new(piece.bytes)));
                    if state.address == address && matches!(state.way, Way::Good { .. }) {
                        state.address = piece.address;
                        state.way = Way::Good { proven: true };
                    }
                    drop(state);
                    self.changed.notify_all();
                }
                Err(why) => {
                    self.state().pieces.remove(&number);
                    self.changed.notify_all();
                    let wait = match why {
                        Lost::Refused(status) => {
                            self.fresh_address(agent, &address, status);
                            Duration::ZERO
                        }
                        Lost::Passing { wait } => {
                            tracing::debug!(number, "a piece was lost");
                            wait
                        }
                    };
                    self.rest(pause.max(wait));
                    pause = (pause * 2).min(LONGEST_PAUSE);
                }
            }
        }
    }

    /// Sleeps, but not when the reader is closed in the meantime.
    fn rest(&self, time: Duration) {
        let until = Instant::now() + time;
        let mut state = self.state();
        while !state.closed {
            let left = until.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return;
            }
            state = self
                .changed
                .wait_timeout(state, left)
                .unwrap_or_else(PoisonError::into_inner)
                .0;
        }
    }

    /// Waits until a piece is missing, and takes it. `None` when the reader is closed.
    fn next(&self) -> Option<(u64, Address)> {
        let mut state = self.state();
        loop {
            if state.closed {
                return None;
            }
            let (here, last) = (state.at / self.reading.piece, self.last());
            let (behind, ahead) = (self.reading.behind, self.ahead);
            // The first and the last piece stay: GStreamer looks at both again after each jump.
            state.pieces.retain(|number, slot| {
                matches!(slot, Slot::Coming)
                    || (*number + behind >= here && *number <= here + ahead)
                    || *number == 0
                    || *number == last
            });
            if matches!(state.way, Way::Good { .. }) {
                let missing = (here..=(here + ahead).min(last))
                    .find(|number| !state.pieces.contains_key(number));
                if let Some(number) = missing {
                    state.pieces.insert(number, Slot::Coming);
                    return Some((number, state.address.clone()));
                }
            }
            state = self.wait(state);
        }
    }

    /// The server refused `old`. Whoever of the two threads comes first asks for a fresh address.
    fn fresh_address(&self, agent: &Agent, old: &Address, status: u16) {
        {
            let mut state = self.state();
            match state.way {
                _ if state.address != *old => return,
                Way::Renewing | Way::Gone(_) => return,
                Way::Good { proven: false } => {
                    // The address was new, and brought nothing but its first bytes. Another lookup would bring the same.
                    tracing::warn!(status, "a fresh address breaks off");
                    state.way = Way::Gone(Trouble::Changed {
                        what: "streams: they break off".to_owned(),
                    });
                    drop(state);
                    self.changed.notify_all();
                    return;
                }
                Way::Good { proven: true } => state.way = Way::Renewing,
            }
        }
        tracing::info!(
            status,
            "the stream server refuses, asking for a fresh address"
        );
        let fresh = (self.renew)().and_then(|address| {
            // Here a lost connection says nothing about the address. The pieces try again by themselves.
            match fetch(agent, &address, 0, HEAD.min(self.size) - 1) {
                Ok(piece) if piece.total == self.size && piece.bytes == self.head => {
                    Ok(piece.address)
                }
                Err(Lost::Passing { .. }) => Ok(address),
                Ok(_) | Err(Lost::Refused(_)) => Err(Trouble::Changed {
                    what: "streams: a fresh address leads to another file".to_owned(),
                }),
            }
        });
        let mut state = self.state();
        match fresh {
            Ok(address) => {
                state.address = address;
                state.way = Way::Good { proven: false };
            }
            Err(why) => {
                tracing::warn!(%why, "no fresh address");
                state.way = Way::Gone(why);
            }
        }
        drop(state);
        self.changed.notify_all();
    }

    /// Up to `length` bytes, at least one before the end. It waits until they are here.
    pub fn read(&self, from: u64, length: usize) -> Got {
        if from >= self.size {
            let tail = usize::try_from(from - self.size).unwrap_or(usize::MAX);
            let rest = self.tail.get(tail..).unwrap_or_default();
            return Got::Bytes(rest[..length.min(rest.len())].to_vec());
        }
        let end = from.saturating_add(length as u64).min(self.size);
        let mut bytes = Vec::with_capacity(length);
        let mut state = self.state();
        while from + (bytes.len() as u64) < end {
            if state.interrupted || state.closed {
                state.waits_since = None;
                return Got::Interrupted;
            }
            let at = from + bytes.len() as u64;
            if state.at / self.reading.piece != at / self.reading.piece {
                self.changed.notify_all();
            }
            state.at = at;
            if let Some(Slot::Here(piece)) = state.pieces.get(&(at / self.reading.piece)) {
                let skip = usize::try_from(at % self.reading.piece).unwrap_or(usize::MAX);
                let left = usize::try_from(end - at).unwrap_or(usize::MAX);
                let part = piece.get(skip..).unwrap_or_default();
                bytes.extend_from_slice(&part[..left.min(part.len())]);
                state.waits_since = None;
            } else {
                state.waits_since.get_or_insert_with(Instant::now);
                self.changed.notify_all();
                state = self.wait(state);
            }
        }
        Got::Bytes(bytes)
    }

    /// GStreamer jumps or stops: a read that waits comes back with nothing, and so does every new one.
    pub fn interrupt(&self) {
        self.state().interrupted = true;
        self.changed.notify_all();
    }

    pub fn go_on(&self) {
        self.state().interrupted = false;
    }

    /// How long GStreamer has been waiting for bytes.
    pub fn starved(&self) -> Duration {
        let since = self.state().waits_since;
        since.map_or(Duration::ZERO, |since| since.elapsed())
    }

    /// Enough in hand to go on: two pieces from the place of the reader, or the end of the file.
    pub fn is_ready(&self) -> bool {
        let state = self.state();
        let here = state.at / self.reading.piece;
        (here..=(here + 1).min(self.last()))
            .all(|number| matches!(state.pieces.get(&number), Some(Slot::Here(_))))
    }

    /// Why no more pieces come. What is in hand can still be read.
    pub fn trouble(&self) -> Option<Trouble> {
        match &self.state().way {
            Way::Gone(why) => Some(why.clone()),
            Way::Good { .. } | Way::Renewing => None,
        }
    }

    /// Ends the threads. One that waits for the network ends when that answers.
    pub fn close(&self) {
        let mut state = self.state();
        state.closed = true;
        state.pieces.clear();
        drop(state);
        self.changed.notify_all();
    }
}

/// The front of the file. An address may have ended since it was found, and then a fresh one is asked for once.
fn first_bytes(agent: &Agent, address: &Address, renew: &Renew) -> Result<fetch::Piece, Trouble> {
    let mut address = address.clone();
    let mut fresh = false;
    let mut pause = FIRST_PAUSE;
    for _ in 0..OPENINGS {
        match fetch(agent, &address, 0, HEAD - 1) {
            Ok(piece) => return Ok(piece),
            Err(Lost::Refused(_)) if !fresh => {
                address = renew()?;
                fresh = true;
            }
            Err(Lost::Refused(_)) => {
                return Err(Trouble::Changed {
                    what: "streams: a fresh address is refused".to_owned(),
                });
            }
            Err(Lost::Passing { .. }) => {
                thread::sleep(pause);
                pause *= 2;
            }
        }
    }
    Err(Trouble::NotAnswering)
}

#[cfg(test)]
#[path = "reader_tests.rs"]
mod tests;
