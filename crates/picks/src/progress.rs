//! What a night has so far, so that a killed night goes on where it stopped.
//!
//! One line for each answer, in a file that belongs to one day. It names videos he watched, so it must go when the
//! page is ready: the caller owns the folder, and deletes it (D31). Until then, [`forget`] takes out a video he deletes.

use std::{
    collections::BTreeMap,
    fs::{self, File, OpenOptions},
    io::{self, BufRead, BufReader, Write},
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::Value;
use trochlea_core::{Day, Trouble, VideoId};

/// Another number when the lines change their form. An old file is then no use, and the night starts again.
const FORM: u32 = 2;
const FILE: &str = "picks.jsonl";

#[derive(PartialEq, Serialize, Deserialize)]
struct Head {
    form: u32,
    day: Day,
}

/// How many requests something took. The feeds come from another server and have a limit of their own.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Spent {
    pub feeds: u32,
    pub others: u32,
}

impl Spent {
    pub const fn add(&mut self, more: Self) {
        self.feeds += more.feeds;
        self.others += more.others;
    }
}

#[derive(Serialize, Deserialize)]
struct Line {
    /// Missing for requests that brought nothing, or nothing that may stay. They count all the same.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    step: Option<String>,
    spent: Spent,
    #[serde(default, skip_serializing_if = "Value::is_null")]
    got: Value,
}

#[derive(Debug)]
pub(crate) struct Progress {
    /// Missing when the disk refuses. The night goes on then, and only a killed one has to start again.
    file: Option<PathBuf>,
    got: BTreeMap<String, Value>,
    pub spent: Spent,
}

impl Progress {
    /// Goes on with the file of this day, or begins a new one.
    pub fn open(folder: &Path, day: Day) -> Self {
        let file = folder.join(FILE);
        let head = Head { form: FORM, day };
        let (mut got, mut spent, mut good) = (BTreeMap::new(), Spent::default(), 0);
        if let Ok(old) = File::open(&file) {
            let mut lines = BufReader::new(old);
            // The last line of a killed night can be half a line. It is not read, and cut off below.
            let mut whole_line = || {
                let mut text = String::new();
                lines
                    .read_line(&mut text)
                    .is_ok_and(|_| text.ends_with('\n'))
                    .then_some(text)
            };
            let first = whole_line();
            let same_day = first.as_deref().is_some_and(|text| {
                serde_json::from_str::<Head>(text).is_ok_and(|old| old == head)
            });
            if same_day {
                good = first.map_or(0, |text| text.len() as u64);
                while let Some(text) = whole_line()
                    && let Ok(line) = serde_json::from_str::<Line>(&text)
                {
                    good += text.len() as u64;
                    spent.add(line.spent);
                    if let Some(step) = line.step {
                        got.insert(step, line.got);
                    }
                }
            }
        }
        let started = start(&file, good, &head);
        if let Err(error) = &started {
            tracing::warn!(%error, "the night keeps no progress");
        }
        Self {
            file: started.is_ok().then_some(file),
            got,
            spent,
        }
    }

    pub fn get<T: DeserializeOwned>(&self, step: &str) -> Option<T> {
        serde_json::from_value(self.got.get(step)?.clone()).ok()
    }

    pub fn keep<T: Serialize>(&mut self, step: &str, spent: Spent, got: &T) {
        self.spent.add(spent);
        let Ok(got) = serde_json::to_value(got) else {
            return;
        };
        let line = Line {
            step: Some(step.to_owned()),
            spent,
            got,
        };
        self.write(&line);
        self.got.insert(step.to_owned(), line.got);
    }

    /// Requests that brought nothing. A night that is killed again and again must not send more for it.
    pub fn count(&mut self, spent: Spent) {
        self.spent.add(spent);
        self.write(&Line {
            step: None,
            spent,
            got: Value::Null,
        });
    }

    fn write(&mut self, line: &Line) {
        if let Some(file) = &self.file
            // Opened anew for each line, because [`forget`] puts another file in its place.
            && let Err(error) = OpenOptions::new()
                .append(true)
                .open(file)
                .and_then(|mut out| write(&mut out, line))
        {
            tracing::warn!(%error, "the night keeps no more progress");
            self.file = None;
        }
    }
}

fn start(file: &Path, good: u64, head: &Head) -> io::Result<()> {
    let mut out = OpenOptions::new().create(true).append(true).open(file)?;
    out.set_len(good)?;
    if good == 0 {
        write(&mut out, head)?;
    }
    Ok(())
}

/// One write for the whole line. It does not wait for the disk: when the power goes, the last few steps are asked
/// again, and that is all.
fn write(out: &mut File, what: &impl Serialize) -> io::Result<()> {
    let mut line = serde_json::to_vec(what)?;
    line.push(b'\n');
    out.write_all(&line)
}

/// Takes a video out of the file of a night, wherever it stands: as a question, and in the answers of others.
///
/// What it cannot take out goes as a whole. To ask again is better than to leave a trace.
pub(crate) fn forget(folder: &Path, video: &VideoId) -> Result<(), Trouble> {
    let (file, beside) = (folder.join(FILE), folder.join("picks.new"));
    let there = match fs::read(&file) {
        Ok(there) => there,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(_) => Vec::new(),
    };
    let left = without(&there, video.as_str());
    if left.as_ref() == Some(&there) {
        return Ok(());
    }
    let written = left.is_some_and(|left| {
        let written = fs::write(&beside, left).and_then(|()| fs::rename(&beside, &file));
        written.is_ok()
    });
    if !written {
        let gone = fs::remove_file(&file);
        // Half of the new file holds nothing of the video. It only takes up room.
        fs::remove_file(&beside).ok();
        if let Err(error) = gone
            && error.kind() != io::ErrorKind::NotFound
        {
            return Err(Trouble::Disk {
                why: error.to_string(),
            });
        }
    }
    Ok(())
}

/// The lines of a file without this id. Nothing when the file has another form.
fn without(there: &[u8], id: &str) -> Option<Vec<u8>> {
    let there = std::str::from_utf8(there).ok()?;
    if there.is_empty() {
        return None;
    }
    let (mut left, mut spent) = (String::with_capacity(there.len()), Spent::default());
    for text in there.split_inclusive('\n') {
        if !text.contains(id) {
            left.push_str(text);
            continue;
        }
        // Half a line at the end is no use to anybody.
        let Ok(mut line) = serde_json::from_str::<Line>(text) else {
            continue;
        };
        if let Value::Array(items) = &mut line.got {
            items.retain(|item| !item.to_string().contains(id));
        }
        let text = serde_json::to_string(&line).ok()?;
        if text.contains(id) {
            spent.add(line.spent);
        } else {
            left = left + &text + "\n";
        }
    }
    if spent != Spent::default() {
        let line = Line {
            step: None,
            spent,
            got: Value::Null,
        };
        left = left + &serde_json::to_string(&line).ok()? + "\n";
    }
    Some(left.into_bytes())
}

#[cfg(test)]
#[path = "progress_tests.rs"]
mod tests;
