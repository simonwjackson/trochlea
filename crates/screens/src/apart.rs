//! Work that takes too long for the thread of the window: it is done apart, one thing after the other.

use std::{
    collections::VecDeque,
    fmt,
    sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError},
    thread,
};

struct State<Job, Done> {
    jobs: VecDeque<Job>,
    done: Vec<Done>,
    works: bool,
    closed: bool,
}

struct Shared<Job, Done> {
    state: Mutex<State<Job, Done>>,
    changed: Condvar,
}

impl<Job, Done> Shared<Job, Done> {
    fn state(&self) -> MutexGuard<'_, State<Job, Done>> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn wait<'a>(
        &self,
        state: MutexGuard<'a, State<Job, Done>>,
    ) -> MutexGuard<'a, State<Job, Done>> {
        self.changed
            .wait(state)
            .unwrap_or_else(PoisonError::into_inner)
    }

    /// The next thing to do. Nothing when the window is gone.
    fn next(&self) -> Option<Job> {
        let mut state = self.state();
        loop {
            if state.closed {
                return None;
            }
            if let Some(job) = state.jobs.pop_front() {
                state.works = true;
                return Some(job);
            }
            state.works = false;
            self.changed.notify_all();
            state = self.wait(state);
        }
    }
}

/// A thread of its own, and what waits for it.
pub(crate) struct Apart<Job, Done>(Arc<Shared<Job, Done>>);

impl<Job, Done> fmt::Debug for Apart<Job, Done> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Apart")
    }
}

impl<Job: Send + 'static, Done: Send + 'static> Apart<Job, Done> {
    /// `wake` is called on that thread, each time something is done.
    pub fn new(
        name: &str,
        mut work: impl FnMut(Job) -> Done + Send + 'static,
        wake: impl Fn() + Send + 'static,
    ) -> Self {
        let shared = Arc::new(Shared {
            state: Mutex::new(State {
                jobs: VecDeque::new(),
                done: Vec::new(),
                works: false,
                closed: false,
            }),
            changed: Condvar::new(),
        });
        let mine = shared.clone();
        let run = move || {
            while let Some(job) = mine.next() {
                let done = work(job);
                mine.state().done.push(done);
                wake();
            }
        };
        if let Err(error) = thread::Builder::new().name(name.to_owned()).spawn(run) {
            // Nothing takes a job then, so nobody may wait for one.
            tracing::error!(%error, name, "a thread does not start");
            shared.state().closed = true;
        }
        Self(shared)
    }

    /// Takes the place of everything that has not begun yet.
    pub fn ask(&self, jobs: impl IntoIterator<Item = Job>) {
        self.0.state().jobs = jobs.into_iter().collect();
        self.0.changed.notify_all();
    }

    pub fn take(&self) -> Vec<Done> {
        std::mem::take(&mut self.0.state().done)
    }

    /// Waits until nothing is left to do. For tests: the window never waits.
    pub fn rest(&self) {
        let mut state = self.0.state();
        while !state.closed && (state.works || !state.jobs.is_empty()) {
            state = self.0.wait(state);
        }
    }
}

impl<Job, Done> Drop for Apart<Job, Done> {
    fn drop(&mut self) {
        self.0.state().closed = true;
        self.0.changed.notify_all();
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[test]
    fn everything_is_done_in_its_order_and_each_wakes_the_window() {
        let woken = Arc::new(AtomicUsize::new(0));
        let count = woken.clone();
        let apart = Apart::new(
            "test",
            |job: u32| job * 2,
            move || {
                count.fetch_add(1, Ordering::SeqCst);
            },
        );
        apart.ask([1, 2, 3]);
        apart.rest();
        assert_eq!(apart.take(), [2, 4, 6]);
        assert_eq!(woken.load(Ordering::SeqCst), 3);
        assert!(apart.take().is_empty());
    }

    #[test]
    fn what_has_not_begun_gives_way_to_what_he_needs_now() {
        let (go, gate) = std::sync::mpsc::channel::<()>();
        let (began, begins) = std::sync::mpsc::channel::<()>();
        let work = move |job: u32| {
            if job == 1 {
                began.send(()).unwrap();
                gate.recv().unwrap();
            }
            job
        };
        let apart = Apart::new("test", work, || {});
        apart.ask([1, 2, 3]);
        begins.recv().unwrap();
        apart.ask([7]);
        go.send(()).unwrap();
        apart.rest();
        assert_eq!(apart.take(), [1, 7]);
    }
}
