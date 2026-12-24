//! When the place in a video is saved. Pure.

use std::time::{Duration, Instant};

/// Each save goes to the disk twice, so not every second. A killed app loses this much at most.
const EVERY: Duration = Duration::from_secs(10);

#[derive(Clone, Copy, Debug)]
pub(crate) struct PlaceKeeper {
    saved_ms: Option<u32>,
    since: Instant,
}

impl PlaceKeeper {
    pub const fn new(now: Instant) -> Self {
        Self {
            saved_ms: None,
            since: now,
        }
    }

    /// The video plays. Says whether it is time to save.
    pub fn plays(&mut self, at_ms: u32, now: Instant) -> bool {
        now.duration_since(self.since) >= EVERY && self.stops(at_ms, now)
    }

    /// The video stands: a pause, the end, or he leaves. Says whether the place is a new one.
    pub fn stops(&mut self, at_ms: u32, now: Instant) -> bool {
        self.since = now;
        let is_new = self.saved_ms != Some(at_ms);
        self.saved_ms = Some(at_ms);
        is_new
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn d47_the_place_is_saved_every_ten_seconds_and_at_every_stop() {
        let start = Instant::now();
        let at = |second| start + Duration::from_secs(second);
        let mut keeper = PlaceKeeper::new(start);
        assert!(!keeper.plays(9000, at(9)));
        assert!(keeper.plays(10_000, at(10)));
        assert!(!keeper.plays(11_000, at(11)));
        assert!(keeper.stops(12_000, at(12)));
        assert!(!keeper.stops(12_000, at(60)), "the same place once");
        assert!(
            !keeper.plays(20_000, at(69)),
            "a pause begins the ten seconds again"
        );
        assert!(keeper.plays(21_000, at(70)));
    }
}
