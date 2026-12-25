//! Work that takes its time. It runs beside the middle, and what comes back is an answer or a trouble, whatever happens:
//! a part that breaks off has a trouble, and so has one that says nothing.

use std::{
    collections::BTreeMap,
    panic::{AssertUnwindSafe, catch_unwind},
    sync::{
        Arc,
        mpsc::{self, Sender},
    },
    thread,
    time::{Duration, Instant},
};

use trochlea_core::Trouble;

use super::{Middle, Word};
use crate::disk::refused;

type Work = Box<dyn FnOnce() + Send>;

/// Whose work it is, and what he hears when nothing comes of it.
#[derive(Clone, Debug)]
pub(crate) struct Job {
    name: &'static str,
    limit: Duration,
    /// It broke off.
    broken: Trouble,
    /// It says nothing.
    silent: Trouble,
}

impl Job {
    /// Work that may take long for a good reason.
    pub fn at_most(self, limit: Duration) -> Self {
        Self { limit, ..self }
    }
}

struct Running {
    until: Instant,
    /// It stands in the line for the library.
    in_turn: bool,
    give_up: Box<dyn FnOnce(&mut Middle) + Send>,
}

pub(crate) struct Jobs {
    words: Sender<Word>,
    running: BTreeMap<u64, Running>,
    last: u64,
    /// One after another, in the order in which he asked. So a page that is read after a deed knows of it.
    library: Sender<Work>,
}

impl Jobs {
    pub fn new(words: Sender<Word>) -> Self {
        let (library, work) = mpsc::channel::<Work>();
        thread::spawn(move || {
            for work in work {
                work();
            }
        });
        Self {
            words,
            running: BTreeMap::new(),
            last: 0,
            library,
        }
    }

    pub fn is_library_busy(&self) -> bool {
        self.running.values().any(|running| running.in_turn)
    }

    /// When the next job has had its time.
    pub fn next(&self) -> Option<Instant> {
        self.running.values().map(|running| running.until).min()
    }
}

impl Middle {
    /// A request to YouTube. A part that breaks off there most likely met an answer that nobody knows.
    pub(crate) fn asks_youtube(&self, name: &'static str) -> Job {
        Job {
            name,
            limit: self.world.patience.youtube,
            broken: Trouble::Changed {
                what: format!("{name}: a part of the app broke off"),
            },
            silent: Trouble::NotAnswering,
        }
    }

    pub(crate) fn asks_library(&self, name: &'static str) -> Job {
        Job {
            name,
            limit: self.world.patience.library,
            broken: refused(&format!("{name}: a part of the app broke off")),
            silent: refused(&"it does not answer"),
        }
    }

    /// Runs `work` on a thread of its own, and then `done` here. When the time is over, `done` hears a trouble, and hears
    /// the answer as well when it comes after all.
    pub(crate) fn beside<T: Send + 'static>(
        &mut self,
        job: Job,
        work: impl FnOnce() -> Result<T, Trouble> + Send + 'static,
        done: impl Fn(&mut Self, Result<T, Trouble>) + Send + Sync + 'static,
    ) {
        let name = job.name;
        let work = self.packed(job, false, work, done);
        // A system that gives no more threads has no answer either. The job runs into its limit then.
        if let Err(why) = thread::Builder::new().name(name.to_owned()).spawn(work) {
            tracing::error!(%why, name, "no thread");
        }
    }

    /// The same, one after another with everything else that asks the library.
    pub(crate) fn in_turn<T: Send + 'static>(
        &mut self,
        job: Job,
        work: impl FnOnce() -> Result<T, Trouble> + Send + 'static,
        done: impl Fn(&mut Self, Result<T, Trouble>) + Send + Sync + 'static,
    ) {
        let work = self.packed(job, true, work, done);
        let _ = self.jobs.library.send(work);
    }

    fn packed<T: Send + 'static>(
        &mut self,
        job: Job,
        in_turn: bool,
        work: impl FnOnce() -> Result<T, Trouble> + Send + 'static,
        done: impl Fn(&mut Self, Result<T, Trouble>) + Send + Sync + 'static,
    ) -> Work {
        self.jobs.last += 1;
        let (number, words) = (self.jobs.last, self.jobs.words.clone());
        let done = Arc::new(done);
        let late = done.clone();
        let Job {
            name,
            limit,
            broken,
            silent,
        } = job;
        self.jobs.running.insert(
            number,
            Running {
                until: Instant::now() + limit,
                in_turn,
                give_up: Box::new(move |middle| {
                    tracing::warn!(name, "no answer in time");
                    late(middle, Err(silent));
                }),
            },
        );
        Box::new(move || {
            let answer = catch_unwind(AssertUnwindSafe(work)).unwrap_or_else(|_| {
                tracing::error!(name, "a part broke off");
                Err(broken)
            });
            // An error means that the app ends.
            let _ = words.send(Word::Do(Box::new(move |middle| {
                middle.jobs.running.remove(&number);
                done(middle, answer);
            })));
        })
    }

    /// Gives up on what has had its time.
    pub(crate) fn give_up(&mut self) {
        let now = Instant::now();
        let over = |running: &Running| running.until <= now;
        while let Some(number) = (self.jobs.running.iter())
            .find(|(_, running)| over(running))
            .map(|(number, _)| *number)
        {
            if let Some(running) = self.jobs.running.remove(&number) {
                (running.give_up)(self);
            }
        }
    }
}
