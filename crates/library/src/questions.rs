//! What the other parts ask. A question never changes the file.

use jiff::Timestamp;
use rusqlite::Connection;
use trochlea_core::{Channel, ChannelId, Trouble, VideoId};

use crate::{
    Library, Settings,
    played::{Record, Watched},
    rows::{self, Table, read_record},
};

/// How many videos the history shows at a time (D33).
pub const PAGE: u32 = 20;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Followed {
    pub channel: Channel,
    pub since: Timestamp,
}

/// Why a video is in his history, or among the seeds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum How {
    /// He stopped at this second, before 80 %. That also holds when he had watched it before.
    Halfway { place: u32 },
    /// He watched at least 80 % here.
    Watched,
    /// An export of YouTube says that he watched it.
    InExport,
}

/// A video in his history. What an export does not say is missing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Seen {
    pub id: VideoId,
    pub title: String,
    pub channel: Option<Channel>,
    pub seconds: Option<u32>,
    /// The last time he played it.
    pub at: Option<Timestamp>,
    pub how: How,
}

impl From<Record> for Seen {
    fn from(record: Record) -> Self {
        let how = match (record.place, record.watched) {
            (Some(place), _) if record.is_halfway() => How::Halfway { place },
            (_, Watched::InExport) => How::InExport,
            _ => How::Watched,
        };
        Self {
            id: record.id,
            title: record.title,
            channel: record.channel,
            seconds: record.seconds,
            at: record.at,
            how,
        }
    }
}

/// What he said "Not for me" to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refusal {
    Channel(Channel),
    Video {
        id: VideoId,
        title: String,
        channel: Channel,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refused {
    pub refusal: Refusal,
    /// Missing for what he refused before the library kept the time.
    pub at: Option<Timestamp>,
}

/// One page of a list, and whether there is another one behind it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Page<Item> {
    pub items: Vec<Item>,
    pub more: bool,
}

impl<Item> Page<Item> {
    /// Asks for one more than a page has, to know whether another one follows.
    const ASK: i64 = PAGE as i64 + 1;

    fn skip(page: u32) -> i64 {
        i64::from(page) * i64::from(PAGE)
    }

    fn of(mut items: Vec<Item>) -> Self {
        let more = items.len() > PAGE as usize;
        items.truncate(PAGE as usize);
        Self { items, more }
    }
}

impl Library {
    /// The channels he follows, by name.
    ///
    /// # Errors
    /// [`Trouble::Disk`] when the file cannot be read.
    pub fn followed(&self) -> Result<Vec<Followed>, Trouble> {
        self.ask(rows::followed)
    }

    /// Whether he watched most of it, here or according to an export (D47, D53).
    ///
    /// # Errors
    /// [`Trouble::Disk`] when the file cannot be read.
    pub fn is_watched(&self, video: &VideoId) -> Result<bool, Trouble> {
        self.ask(|truth| {
            truth
                .prepare_cached("SELECT 1 FROM seen WHERE video = ? AND watched <> 0")?
                .exists([video.as_str()])
        })
    }

    /// The second at which he stopped. `None` means: from the beginning.
    ///
    /// # Errors
    /// [`Trouble::Disk`] when the file cannot be read.
    pub fn place(&self, video: &VideoId) -> Result<Option<u32>, Trouble> {
        self.ask(|truth| Ok(rows::record_of(truth, video)?.and_then(|record| record.place)))
    }

    /// What he did with one video, as his history says it. `None` when it is not in there.
    ///
    /// # Errors
    /// [`Trouble::Disk`] when the file cannot be read.
    pub fn seen(&self, video: &VideoId) -> Result<Option<Seen>, Trouble> {
        self.ask(|truth| Ok(rows::record_of(truth, video)?.map(Seen::from)))
    }

    /// Whether he said "Not for me" to the video or to its channel.
    ///
    /// # Errors
    /// [`Trouble::Disk`] when the file cannot be read.
    pub fn is_refused(&self, video: &VideoId, channel: &ChannelId) -> Result<bool, Trouble> {
        self.ask(|truth| {
            Ok(rows::has_video(truth, Table::RefusedVideo, video)?
                || rows::refusal_of(truth, channel)?.is_some())
        })
    }

    /// # Errors
    /// [`Trouble::Disk`] when the file cannot be read.
    pub fn is_swiped(&self, video: &VideoId) -> Result<bool, Trouble> {
        self.ask(|truth| rows::has_video(truth, Table::Swiped, video))
    }

    /// His history, 20 at a time from page 0. Half-watched videos come first (D56), then the
    /// latest ones. After a `forget`, the videos behind it move up by one.
    ///
    /// # Errors
    /// [`Trouble::Disk`] when the file cannot be read.
    pub fn history(&self, page: u32) -> Result<Page<Seen>, Trouble> {
        let records = self.ask(|truth| {
            let sql = "SELECT * FROM seen
                ORDER BY halfway DESC, at DESC, turn, video LIMIT ? OFFSET ?";
            read_all(truth, sql, &[Page::<Seen>::ASK, Page::<Seen>::skip(page)])
        })?;
        Ok(Page::of(records.into_iter().map(Seen::from).collect()))
    }

    /// What he refused, channels and videos together, 20 at a time from page 0. The newest comes
    /// first. What has no time comes last, by name. After a `take_back`, the ones behind it move
    /// up by one.
    ///
    /// # Errors
    /// [`Trouble::Disk`] when the file cannot be read.
    pub fn refused(&self, page: u32) -> Result<Page<Refused>, Trouble> {
        let (limit, skip) = (Page::<Refused>::ASK, Page::<Refused>::skip(page));
        self.ask(|truth| rows::refused(truth, limit, skip))
            .map(Page::of)
    }

    /// The videos the picks start from: the latest watched first.
    ///
    /// Everything he watched here is in it. An export adds the latest video of each channel only,
    /// so that years of history weigh no more than one video for each channel. A video whose
    /// channel is unknown cannot be counted that way and stays out. So does what he refused (D16).
    ///
    /// Every seed counts as watched, so `how` says why: here, or in an export. It never says
    /// `Halfway`, also when he is in the middle of it once more.
    ///
    /// # Errors
    /// [`Trouble::Disk`] when the file cannot be read.
    pub fn seeds(&self, limit: u32) -> Result<Vec<Seen>, Trouble> {
        self.ask(|truth| {
            // `numbered` begins with the columns of `seen`, and the reader stops before `nth`.
            let sql = "WITH numbered AS (
                    SELECT *, row_number() OVER (
                        PARTITION BY watched, channel ORDER BY at DESC, turn, video
                    ) AS nth
                    FROM seen
                    WHERE watched <> 0
                    AND video NOT IN (SELECT video FROM refused_video)
                    AND coalesce(channel, '') NOT IN (SELECT channel FROM refused_channel)
                )
                SELECT * FROM numbered
                WHERE watched = 2 OR (nth = 1 AND channel IS NOT NULL)
                ORDER BY at DESC, turn, video LIMIT ?";
            read_all(truth, sql, &[i64::from(limit)])
        })
        .map(|records| {
            let watched = records.into_iter().map(|record| {
                Seen::from(Record {
                    place: None,
                    ..record
                })
            });
            watched.collect()
        })
    }

    /// The parts he wants to see, in milliseconds, in order and without overlaps (R3).
    ///
    /// # Errors
    /// [`Trouble::Disk`] when the file cannot be read.
    pub fn kept_parts(&self, video: &VideoId) -> Result<Vec<(u32, u32)>, Trouble> {
        let parts = self.ask(|truth| {
            truth
                .prepare_cached(
                    "SELECT from_ms, to_ms FROM kept WHERE video = ? ORDER BY from_ms, to_ms",
                )?
                .query_map([video.as_str()], |row| Ok((row.get(0)?, row.get(1)?)))?
                .collect::<rusqlite::Result<Vec<(u32, u32)>>>()
        })?;
        Ok(parts.into_iter().fold(Vec::new(), |mut joined, part| {
            match joined.last_mut() {
                Some((_, end)) if part.0 <= *end => *end = part.1.max(*end),
                _ => joined.push(part),
            }
            joined
        }))
    }

    /// # Errors
    /// [`Trouble::Disk`] when the file cannot be read.
    pub fn settings(&self) -> Result<Settings, Trouble> {
        self.ask(|truth| {
            let mut settings = Settings::default();
            let mut statement = truth.prepare_cached("SELECT name, value FROM setting")?;
            let mut rows = statement.query([])?;
            while let Some(row) = rows.next()? {
                let (name, value): (String, String) = (row.get(0)?, row.get(1)?);
                settings.read(&name, &value);
            }
            Ok(settings)
        })
    }
}

fn read_all(truth: &Connection, sql: &str, numbers: &[i64]) -> rusqlite::Result<Vec<Record>> {
    truth
        .prepare_cached(sql)?
        .query_map(rusqlite::params_from_iter(numbers), read_record)?
        .collect()
}
