//! One library, one app. Whoever has the library opens a door, and every other start knocks first.
//!
//! - A window that finds a window hands over its link and ends (D46).
//! - A window that finds the night's work sends it away, and goes on with that work itself. So nobody ever reads that the
//!   library is in use.
//! - The night's work that finds a window tells it the time, and ends.
//!
//! The door is a socket in the folder of the session. It says nothing about him, and it is never the proof that the
//! library is free: only the lock of the library is.

use std::{
    io::{BufRead, BufReader, Write},
    os::unix::net::{UnixListener, UnixStream},
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering::SeqCst},
    },
    thread,
    time::Duration,
};

use serde::{Deserialize, Serialize};
use trochlea_core::Trouble;

use crate::{
    disk::{self, refused},
    folders::Folders,
};

/// Whoever is there answers at once, or hangs.
const ANSWER: Duration = Duration::from_secs(1);

/// Who has the library.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Who {
    Window,
    Night,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Knock {
    /// He started the app, or opened a link with it.
    Front {
        link: Option<String>,
        /// The desktop gives it to a program that he starts. With it the window that is open may come to the front.
        token: Option<String>,
    },
    /// The night's work is due.
    ItIsTime,
}

/// Knocks once. `None`: nobody is there, or nobody who answers.
#[must_use]
pub fn knock(folders: &Folders, knock: &Knock) -> Option<Who> {
    let mut there = UnixStream::connect(folders.door()).ok()?;
    there.set_read_timeout(Some(ANSWER)).ok()?;
    there.set_write_timeout(Some(ANSWER)).ok()?;
    let mut line = serde_json::to_vec(knock).ok()?;
    line.push(b'\n');
    there.write_all(&line).ok()?;
    read_line(there)
}

fn read_line<T: serde::de::DeserializeOwned>(from: UnixStream) -> Option<T> {
    let mut line = String::new();
    BufReader::new(from).read_line(&mut line).ok()?;
    serde_json::from_str(&line).ok()
}

/// It is open until this is dropped.
#[derive(Debug)]
pub struct Door {
    path: PathBuf,
    closed: Arc<AtomicBool>,
}

impl Door {
    /// Only for whoever has the library: what stands at this place is left from an app that was killed.
    ///
    /// # Errors
    /// [`Trouble::Disk`] when there is no place for it. The app works without a door, and a second start then does not
    /// find it.
    pub fn open(
        folders: &Folders,
        who: Who,
        heard: impl Fn(Knock) + Send + 'static,
    ) -> Result<Self, Trouble> {
        let path = folders.door();
        disk::remove(&path)?;
        let listener = UnixListener::bind(&path).map_err(|why| refused(&why))?;
        let closed = Arc::new(AtomicBool::new(false));
        let ended = closed.clone();
        thread::spawn(move || {
            for there in listener.incoming().flatten() {
                if ended.load(SeqCst) {
                    return;
                }
                if let Some(knock) = answer(there, who) {
                    heard(knock);
                }
            }
        });
        Ok(Self { path, closed })
    }

    fn wake(path: &Path) {
        let _ = UnixStream::connect(path);
    }
}

impl Drop for Door {
    fn drop(&mut self) {
        self.closed.store(true, SeqCst);
        Self::wake(&self.path);
        let _ = disk::remove(&self.path);
    }
}

/// Says who is here. Somebody who says nothing sensible is no reason to stop.
fn answer(mut there: UnixStream, who: Who) -> Option<Knock> {
    there.set_read_timeout(Some(ANSWER)).ok()?;
    let knock = read_line(there.try_clone().ok()?)?;
    let mut line = serde_json::to_vec(&who).ok()?;
    line.push(b'\n');
    // The other side may be gone already. What it wanted still counts.
    let _ = there.write_all(&line);
    Some(knock)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use std::sync::mpsc;

    #[test]
    fn d46_a_second_start_hands_over_its_link() {
        let folder = tempfile::tempdir().unwrap();
        let folders = Folders::under(folder.path());
        let front = Knock::Front {
            link: Some("https://youtu.be/inv0001cloc".to_owned()),
            token: None,
        };
        assert_eq!(knock(&folders, &front), None, "nobody is there");
        let (tell, heard) = mpsc::channel();
        let open = |tell: mpsc::Sender<Knock>| {
            Door::open(&folders, Who::Window, move |knock| {
                let _ = tell.send(knock);
            })
            .unwrap()
        };
        let door = open(tell.clone());
        assert_eq!(knock(&folders, &front), Some(Who::Window));
        assert_eq!(heard.recv().unwrap(), front);
        // Somebody who breaks off, and somebody who talks nonsense, stop nothing.
        drop(UnixStream::connect(folders.door()).unwrap());
        let mut other = UnixStream::connect(folders.door()).unwrap();
        other.write_all(b"hello\n").unwrap();
        assert_eq!(knock(&folders, &Knock::ItIsTime), Some(Who::Window));
        assert_eq!(heard.recv().unwrap(), Knock::ItIsTime);
        drop(door);
        assert_eq!(knock(&folders, &front), None);
        // One that a killed app left behind.
        std::mem::forget(open(tell.clone()));
        let door = open(tell);
        assert_eq!(knock(&folders, &front), Some(Who::Window));
        drop(door);
    }
}
