#![allow(clippy::unwrap_used, clippy::panic)]

use std::{path::Path, sync::mpsc, thread};

use super::*;
use crate::clock::HandClock;

/// Runs a test on a thread of its own, so that a queue that hangs fails by name instead of holding everything up.
fn in_time(test: impl FnOnce() + Send + 'static) {
    let (tell, done) = mpsc::channel();
    let running = thread::spawn(move || {
        test();
        let _ = tell.send(());
    });
    match done.recv_timeout(DEADLINE) {
        Err(mpsc::RecvTimeoutError::Timeout) => panic!("the queue hangs"),
        // Without a word it broke off, and then its own message counts.
        _ => running.join().unwrap(),
    }
}

/// Every clock in these tests is moved by hand, so real time only passes when something hangs.
const DEADLINE: Duration = Duration::from_secs(10);

fn start() -> Timestamp {
    "2026-12-24T11:00:00Z".parse().unwrap()
}

fn queue(file: &Path) -> (Arc<HandClock>, Queue) {
    let clock = Arc::new(HandClock::at(start()));
    (
        clock.clone(),
        Queue::new(clock, Arc::new(Memory::open(file))),
    )
}

fn seconds_since_start(clock: &HandClock) -> i64 {
    clock.now().duration_since(start()).as_secs()
}

#[test]
fn two_seconds_lie_between_two_requests_and_twenty_between_two_captions() {
    in_time(|| {
        let folder = tempfile::tempdir().unwrap();
        let (clock, queue) = queue(&folder.path().join("v"));
        let mut times = Vec::new();
        for kind in [
            Kind::Search,
            Kind::Related,
            Kind::Captions,
            Kind::Search,
            Kind::Captions,
        ] {
            let turn = queue.turn(kind, Urgency::Night).unwrap();
            times.push(seconds_since_start(&clock));
            drop(turn);
        }
        assert_eq!(times, [0, 2, 4, 6, 24]);
    });
}

#[test]
fn the_gap_begins_when_the_answer_is_there() {
    in_time(|| {
        let folder = tempfile::tempdir().unwrap();
        let (clock, queue) = queue(&folder.path().join("v"));
        let turn = queue.turn(Kind::Video, Urgency::Night).unwrap();
        clock.wait(Duration::from_secs(9));
        drop(turn);
        drop(queue.turn(Kind::Video, Urgency::Night).unwrap());
        assert_eq!(seconds_since_start(&clock), 11);
    });
}

#[test]
fn what_somebody_waits_for_goes_before_the_night() {
    in_time(|| {
        let folder = tempfile::tempdir().unwrap();
        let (_, queue) = queue(&folder.path().join("v"));
        let (tell, order) = mpsc::channel();
        thread::scope(|scope| {
            let running = queue.turn(Kind::Related, Urgency::Night).unwrap();
            for (n, urgency) in [Urgency::Night, Urgency::Night, Urgency::Somebody]
                .into_iter()
                .enumerate()
            {
                let (tell, queue) = (tell.clone(), &queue);
                scope.spawn(move || {
                    let turn = queue.turn(Kind::Search, urgency).unwrap();
                    tell.send(urgency).unwrap();
                    drop(turn);
                });
                while queue.line().tickets.len() <= n {
                    thread::yield_now();
                }
            }
            drop(running);
        });
        assert_eq!(
            order.try_iter().collect::<Vec<_>>(),
            [Urgency::Somebody, Urgency::Night, Urgency::Night]
        );
    });
}

#[test]
fn a_waiting_caption_holds_nobody_up() {
    in_time(|| {
        let folder = tempfile::tempdir().unwrap();
        let (clock, queue) = queue(&folder.path().join("v"));
        drop(queue.turn(Kind::Captions, Urgency::Somebody).unwrap());
        let ticket = |number, kind, urgency| Ticket {
            number,
            kind,
            urgency,
        };
        let mut line = queue.line();
        line.tickets = vec![
            ticket(1, Kind::Captions, Urgency::Somebody),
            ticket(2, Kind::Search, Urgency::Night),
        ];
        assert_eq!(
            queue.first(&line, clock.now()),
            Some((2, Duration::from_secs(2)))
        );
    });
}

#[test]
fn a_refusal_stops_that_kind_for_fifteen_minutes_and_makes_it_slower() {
    in_time(|| {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("v");
        let (clock, queue) = queue(&file);
        drop(queue.turn(Kind::Player, Urgency::Somebody).unwrap());
        let until = start().checked_add(REFUSED_FOR).unwrap();
        assert_eq!(queue.refused(Kind::Player), Trouble::Refused { until });

        assert_eq!(
            queue.turn(Kind::Player, Urgency::Somebody).unwrap_err(),
            Trouble::Refused { until }
        );
        drop(queue.turn(Kind::Related, Urgency::Night).unwrap());

        // Starting the app again is no way around it.
        let again = Queue::new(clock.clone(), Arc::new(Memory::open(&file)));
        assert_eq!(
            again.turn(Kind::Player, Urgency::Somebody).unwrap_err(),
            Trouble::Refused { until }
        );

        clock.set(until);
        drop(queue.turn(Kind::Player, Urgency::Somebody).unwrap());
        drop(queue.turn(Kind::Player, Urgency::Somebody).unwrap());
        assert_eq!(
            clock.now().duration_since(until).as_secs(),
            4,
            "twice the usual gap"
        );
    });
}

#[test]
fn a_clock_that_was_set_back_does_not_lock_the_app() {
    in_time(|| {
        let folder = tempfile::tempdir().unwrap();
        let (clock, queue) = queue(&folder.path().join("v"));
        drop(queue.turn(Kind::Search, Urgency::Somebody).unwrap());
        let _ = queue.refused(Kind::Search);
        // A phone starts with a wrong clock and corrects it, or somebody sets it.
        let earlier: Timestamp = "2020-01-01T00:00:00Z".parse().unwrap();
        clock.set(earlier);
        drop(queue.turn(Kind::Search, Urgency::Somebody).unwrap());
        assert!(clock.now().duration_since(earlier).as_secs() <= 4);
    });
}

/// A clock whose waiting takes longer than asked for, as on a phone that was suspended. It says when somebody waits,
/// and lets them go on when the test does.
#[derive(Debug)]
struct LateClock {
    now: HandClock,
    late_by: Duration,
    waits: mpsc::Sender<()>,
    go_on: Mutex<mpsc::Receiver<()>>,
}

impl Clock for LateClock {
    fn now(&self) -> Timestamp {
        self.now.now()
    }

    fn wait(&self, time: Duration) {
        self.waits.send(()).unwrap();
        // The other end is dropped when nobody has to wait any more.
        let _ = self.go_on.lock().unwrap().recv();
        self.now.wait(time + self.late_by);
    }
}

#[test]
fn a_thread_that_wakes_late_tells_whoever_is_first_by_then() {
    in_time(|| {
        let folder = tempfile::tempdir().unwrap();
        let (waits, waiting) = mpsc::channel();
        let (go_on, held) = mpsc::channel();
        let clock = Arc::new(LateClock {
            now: HandClock::at(start()),
            late_by: Duration::from_secs(1),
            waits,
            go_on: Mutex::new(held),
        });
        let queue = Arc::new(Queue::new(
            clock.clone(),
            Arc::new(Memory::open(&folder.path().join("v"))),
        ));
        drop(queue.turn(Kind::Captions, Urgency::Somebody).unwrap());
        clock
            .now
            .set(start().checked_add(SignedDuration::from_secs(17)).unwrap());
        drop(queue.turn(Kind::Search, Urgency::Night).unwrap());

        let (tell, order) = mpsc::channel();
        let ask = |kind, urgency| {
            let (queue, tell) = (queue.clone(), tell.clone());
            thread::spawn(move || {
                let turn = queue.turn(kind, urgency).unwrap();
                tell.send(kind).unwrap();
                drop(turn);
            });
        };
        ask(Kind::Search, Urgency::Night);
        waiting.recv().unwrap(); // It is first, and waits 2 seconds without the lock.
        ask(Kind::Captions, Urgency::Somebody);
        while queue.line().tickets.len() < 2 {
            thread::yield_now(); // The caption needs 3 seconds. It is not first, and waits to be told.
        }
        drop(go_on); // Three seconds pass instead of two: now the caption may go too, and goes first.
        assert_eq!(
            [order.recv().unwrap(), order.recv().unwrap()],
            [Kind::Captions, Kind::Search]
        );
    });
}

#[test]
fn a_server_that_is_down_rests_and_does_not_get_slower() {
    in_time(|| {
        let folder = tempfile::tempdir().unwrap();
        let (clock, queue) = queue(&folder.path().join("v"));
        let until = start().checked_add(REFUSED_FOR).unwrap();
        assert_eq!(queue.down(Kind::Feed), Trouble::Refused { until });
        assert!(queue.turn(Kind::Feed, Urgency::Night).is_err());
        clock.set(until);
        drop(queue.turn(Kind::Feed, Urgency::Night).unwrap());
        drop(queue.turn(Kind::Feed, Urgency::Night).unwrap());
        assert_eq!(
            clock.now().duration_since(until).as_secs(),
            2,
            "the usual gap"
        );
    });
}
