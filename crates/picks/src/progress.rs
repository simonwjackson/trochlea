//! What a night has so far, so that a killed night goes on where it stopped.
//!
//! One line for each answer, in a file that belongs to one day. It names videos he watched, so it must go when the
//! page is ready: the caller owns the folder, and deletes it (D31).

use std::{
    collections::BTreeMap,
    fs::{File, OpenOptions},
    io::{self, BufRead, BufReader, Write},
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::Value;
use trochlea_core::Day;

/// Another number when the lines change their form. An old file is then no use, and the night starts again.
const FORM: u32 = 1;

#[derive(PartialEq, Serialize, Deserialize)]
struct Head {
    form: u32,
    day: Day,
}

#[derive(Serialize, Deserialize)]
struct Line {
    step: String,
    /// How many requests it took.
    asked: u32,
    got: Value,
}

#[derive(Debug)]
pub(crate) struct Progress {
    file: PathBuf,
    /// Missing when the disk refuses. The night goes on then, and only a killed one has to start again.
    out: Option<File>,
    got: BTreeMap<String, Value>,
    pub asked: u32,
}

impl Progress {
    /// Goes on with the file of this day, or begins a new one.
    pub fn open(folder: &Path, day: Day) -> Self {
        let file = folder.join("picks.jsonl");
        let head = Head { form: FORM, day };
        let (mut got, mut asked) = (BTreeMap::new(), 0);
        let mut good = 0;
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
                    asked += line.asked;
                    got.insert(line.step, line.got);
                }
            }
        }
        let out = start(&file, good, &head)
            .inspect_err(|error| tracing::warn!(%error, "the night keeps no progress"))
            .ok();
        Self {
            file,
            out,
            got,
            asked,
        }
    }

    pub fn get<T: DeserializeOwned>(&self, step: &str) -> Option<T> {
        serde_json::from_value(self.got.get(step)?.clone()).ok()
    }

    pub fn keep<T: Serialize>(&mut self, step: &str, asked: u32, got: &T) {
        self.asked += asked;
        let Ok(got) = serde_json::to_value(got) else {
            return;
        };
        let line = Line {
            step: step.to_owned(),
            asked,
            got,
        };
        if let Some(out) = &mut self.out
            && let Err(error) = write(out, &line)
        {
            tracing::warn!(%error, file = %self.file.display(), "the night keeps no more progress");
            self.out = None;
        }
        self.got.insert(line.step, line.got);
    }
}

fn start(file: &Path, good: u64, head: &Head) -> io::Result<File> {
    let mut out = OpenOptions::new().create(true).append(true).open(file)?;
    out.set_len(good)?;
    if good == 0 {
        write(&mut out, head)?;
    }
    Ok(out)
}

/// One write for the whole line. It does not wait for the disk: when the power goes, the last few steps are asked
/// again, and that is all.
fn write(out: &mut File, what: &impl Serialize) -> io::Result<()> {
    let mut line = serde_json::to_vec(what)?;
    line.push(b'\n');
    out.write_all(&line)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use jiff::civil::date;
    use std::fs;

    const fn day(day: i8) -> Day {
        Day::from_date(date(2026, 12, day))
    }

    #[test]
    fn a_killed_night_keeps_its_whole_lines() {
        let folder = tempfile::tempdir().unwrap();
        let mut night = Progress::open(folder.path(), day(24));
        night.keep("one", 2, &[1, 2]);
        night.keep("two", 1, &[3]);
        drop(night);
        let file = folder.path().join("picks.jsonl");
        let whole = fs::read(&file).unwrap();
        for cut in 0..=whole.len() {
            fs::write(&file, &whole[..cut]).unwrap();
            let mut again = Progress::open(folder.path(), day(24));
            let one: Option<Vec<u32>> = again.get("one");
            assert!(one.is_none_or(|one| one == [1, 2]));
            again.keep("three", 1, &[4]);
            let asked = again.asked;
            let last = Progress::open(folder.path(), day(24));
            assert_eq!(
                (last.get::<Vec<u32>>("three"), last.asked),
                (Some(vec![4]), asked),
                "cut at {cut}"
            );
        }
    }

    #[test]
    fn another_day_starts_empty() {
        let folder = tempfile::tempdir().unwrap();
        Progress::open(folder.path(), day(23)).keep("one", 1, &1);
        let next = Progress::open(folder.path(), day(24));
        assert_eq!((next.get::<u32>("one"), next.asked), (None, 0));
    }

    #[test]
    fn without_a_disk_the_night_goes_on() {
        let mut night = Progress::open(Path::new("/nowhere/at/all"), day(24));
        night.keep("one", 1, &1);
        assert_eq!(night.get::<u32>("one"), Some(1));
    }
}
