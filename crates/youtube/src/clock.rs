//! Time comes from outside, so that a test of fifteen minutes takes no time.

use std::{fmt::Debug, sync::Mutex, time::Duration};

use jiff::Timestamp;

pub trait Clock: Debug + Send + Sync {
    fn now(&self) -> Timestamp;
    /// Blocks the calling thread.
    fn wait(&self, time: Duration);
}

#[derive(Clone, Copy, Debug, Default)]
pub struct SystemClock;

impl Clock for SystemClock {
    fn now(&self) -> Timestamp {
        Timestamp::now()
    }

    fn wait(&self, time: Duration) {
        std::thread::sleep(time);
    }
}

/// A clock that only moves when somebody waits for it or sets it.
#[derive(Debug)]
pub struct HandClock(Mutex<Timestamp>);

impl HandClock {
    #[must_use]
    pub const fn at(now: Timestamp) -> Self {
        Self(Mutex::new(now))
    }

    pub fn set(&self, now: Timestamp) {
        *self
            .0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = now;
    }
}

impl Clock for HandClock {
    fn now(&self) -> Timestamp {
        *self
            .0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    fn wait(&self, time: Duration) {
        let later = self.now().checked_add(time).unwrap_or(Timestamp::MAX);
        self.set(later);
    }
}
