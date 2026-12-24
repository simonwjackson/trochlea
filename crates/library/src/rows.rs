//! What stands in the file: one kind of row for each thing he did.
//!
//! Every row begins with a seal, a number worked out from the rest of the row. SQLite finds damage
//! to its own structure, but a changed letter in a title or a changed place looks fine to it.

use jiff::Timestamp;
use rusqlite::{
    Connection, Row, ffi, params_from_iter,
    types::{Type, Value},
};
use sha2::{Digest, Sha256};
use trochlea_core::{Channel, ChannelId, VideoId, trouble::BadId};

use crate::{
    Followed,
    played::{Record, Watched},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Table {
    Followed,
    RefusedChannel,
    RefusedVideo,
    Swiped,
    Seen,
    Kept,
    Setting,
}

impl Table {
    pub(crate) const ALL: [Self; 7] = [
        Self::Followed,
        Self::RefusedChannel,
        Self::RefusedVideo,
        Self::Swiped,
        Self::Seen,
        Self::Kept,
        Self::Setting,
    ];

    /// The tables that can say something about a video.
    pub(crate) const OF_VIDEOS: [Self; 4] =
        [Self::RefusedVideo, Self::Swiped, Self::Seen, Self::Kept];

    pub(crate) const fn name(self) -> &'static str {
        match self {
            Self::Followed => "followed",
            Self::RefusedChannel => "refused_channel",
            Self::RefusedVideo => "refused_video",
            Self::Swiped => "swiped",
            Self::Seen => "seen",
            Self::Kept => "kept",
            Self::Setting => "setting",
        }
    }

    /// The column that says whose row it is.
    const fn key(self) -> &'static str {
        match self {
            Self::Followed | Self::RefusedChannel => "channel",
            Self::RefusedVideo | Self::Swiped | Self::Seen | Self::Kept => "video",
            Self::Setting => "name",
        }
    }
}

/// One change to the file. The same list goes into the file and into its copy.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Write {
    /// The row without its seal, in the order of the columns.
    Put { table: Table, values: Vec<Value> },
    /// Every row with this key.
    Drop { table: Table, key: String },
}

impl Write {
    /// Whether something must be gone afterwards, also from the copies (D31).
    pub(crate) const fn takes_away(&self) -> bool {
        matches!(self, Self::Drop { .. })
    }

    pub(crate) fn apply(&self, connection: &Connection) -> rusqlite::Result<()> {
        match self {
            Self::Put { table, values } => {
                let places = ", ?".repeat(values.len());
                let sql = format!("INSERT OR REPLACE INTO {} VALUES (?{places})", table.name());
                let sealed = Value::Integer(seal(table.name(), values));
                let all = std::iter::once(&sealed).chain(values);
                connection
                    .prepare_cached(&sql)?
                    .execute(params_from_iter(all))?;
            }
            Self::Drop { table, key } => {
                let sql = format!("DELETE FROM {} WHERE {} = ?", table.name(), table.key());
                connection.prepare_cached(&sql)?.execute([key])?;
            }
        }
        Ok(())
    }

    pub(crate) fn drop_channel(table: Table, id: &ChannelId) -> Self {
        Self::Drop {
            table,
            key: id.as_str().to_owned(),
        }
    }

    pub(crate) fn drop_video(table: Table, id: &VideoId) -> Self {
        Self::Drop {
            table,
            key: id.as_str().to_owned(),
        }
    }

    pub(crate) fn followed(followed: &Followed) -> Self {
        Self::Put {
            table: Table::Followed,
            values: vec![
                text(followed.channel.id.as_str()),
                text(&followed.channel.name),
                Value::Integer(followed.since.as_millisecond()),
            ],
        }
    }

    pub(crate) fn refused_channel(channel: &Channel) -> Self {
        Self::Put {
            table: Table::RefusedChannel,
            values: vec![text(channel.id.as_str()), text(&channel.name)],
        }
    }

    pub(crate) fn refused_video(video: &trochlea_core::Video) -> Self {
        Self::Put {
            table: Table::RefusedVideo,
            values: vec![
                text(video.id.as_str()),
                text(&video.title),
                text(video.channel.id.as_str()),
                text(&video.channel.name),
            ],
        }
    }

    pub(crate) fn swiped(video: &VideoId) -> Self {
        Self::Put {
            table: Table::Swiped,
            values: vec![text(video.as_str())],
        }
    }

    pub(crate) fn seen(record: &Record) -> Self {
        let channel = record.channel.as_ref();
        Self::Put {
            table: Table::Seen,
            values: vec![
                text(record.id.as_str()),
                text(&record.title),
                maybe(channel.map(|channel| text(channel.id.as_str()))),
                maybe(channel.map(|channel| text(&channel.name))),
                maybe(record.seconds.map(number)),
                maybe(record.place.map(number)),
                Value::Integer(record.watched.number()),
                maybe(record.at.map(|at| Value::Integer(at.as_millisecond()))),
                number(record.turn),
                Value::Integer(i64::from(record.is_halfway())),
            ],
        }
    }

    pub(crate) fn kept(video: &VideoId, from_ms: u32, to_ms: u32) -> Self {
        Self::Put {
            table: Table::Kept,
            values: vec![text(video.as_str()), number(from_ms), number(to_ms)],
        }
    }

    pub(crate) fn setting(name: &str, value: &str) -> Self {
        Self::Put {
            table: Table::Setting,
            values: vec![text(name), text(value)],
        }
    }
}

fn text(text: &str) -> Value {
    Value::Text(text.to_owned())
}

fn number(number: u32) -> Value {
    Value::Integer(i64::from(number))
}

fn maybe(value: Option<Value>) -> Value {
    value.unwrap_or(Value::Null)
}

/// The start of a SHA-256 over the name of the table and every value with its kind and length.
pub(crate) fn seal(table: &str, values: &[Value]) -> i64 {
    let mut sum = Sha256::new();
    let mut add = |kind: u8, bytes: &[u8]| {
        sum.update([kind]);
        sum.update((bytes.len() as u64).to_le_bytes());
        sum.update(bytes);
    };
    add(0, table.as_bytes());
    for value in values {
        match value {
            Value::Null => add(1, &[]),
            Value::Integer(number) => add(2, &number.to_le_bytes()),
            Value::Real(number) => add(3, &number.to_le_bytes()),
            Value::Text(text) => add(4, text.as_bytes()),
            Value::Blob(bytes) => add(5, bytes),
        }
    }
    let mut start = [0; 8];
    start.copy_from_slice(&sum.finalize()[..8]);
    i64::from_le_bytes(start)
}

/// Whether every row of a table still has the seal it was written with.
pub(crate) fn seals_hold(connection: &Connection, table: &str) -> rusqlite::Result<bool> {
    let mut statement = connection.prepare(&format!("SELECT * FROM {table}"))?;
    let columns = statement.column_count();
    let mut rows = statement.query([])?;
    while let Some(row) = rows.next()? {
        if !holds(row, table, columns)? {
            return Ok(false);
        }
    }
    Ok(true)
}

/// Reads a row for a deed, which may write it back. A damaged one would get a new seal that holds,
/// and go into the copy too.
fn sealed_row<Item>(
    connection: &Connection,
    table: Table,
    key: &str,
    read: impl FnOnce(&Row<'_>) -> rusqlite::Result<Item>,
) -> rusqlite::Result<Option<Item>> {
    let (name, column) = (table.name(), table.key());
    let mut statement =
        connection.prepare_cached(&format!("SELECT * FROM {name} WHERE {column} = ?"))?;
    let columns = statement.column_count();
    let mut rows = statement.query([key])?;
    let Some(row) = rows.next()? else {
        return Ok(None);
    };
    if holds(row, name, columns)? {
        read(row).map(Some)
    } else {
        Err(rusqlite::Error::SqliteFailure(
            ffi::Error::new(ffi::SQLITE_CORRUPT),
            Some("a row is damaged".to_owned()),
        ))
    }
}

fn holds(row: &Row<'_>, table: &str, columns: usize) -> rusqlite::Result<bool> {
    let values: Vec<Value> = (1..columns)
        .map(|column| row.get(column))
        .collect::<Result<_, _>>()?;
    Ok(row.get::<_, Value>(0)? == Value::Integer(seal(table, &values)))
}

/// An id that is none can only come from a file that was changed from outside.
fn no_id(column: usize, bad: BadId) -> rusqlite::Error {
    rusqlite::Error::FromSqlConversionFailure(column, Type::Text, Box::new(bad))
}

fn channel_id(row: &Row<'_>, column: usize) -> rusqlite::Result<ChannelId> {
    ChannelId::new(row.get::<_, String>(column)?).map_err(|bad| no_id(column, bad))
}

fn time(row: &Row<'_>, column: usize) -> rusqlite::Result<Option<Timestamp>> {
    let milliseconds: Option<i64> = row.get(column)?;
    milliseconds
        .map(Timestamp::from_millisecond)
        .transpose()
        .map_err(|bad| {
            rusqlite::Error::FromSqlConversionFailure(column, Type::Integer, Box::new(bad))
        })
}

fn read_followed(row: &Row<'_>) -> rusqlite::Result<Followed> {
    Ok(Followed {
        channel: Channel {
            id: channel_id(row, 1)?,
            name: row.get(2)?,
        },
        since: time(row, 3)?.unwrap_or(Timestamp::UNIX_EPOCH),
    })
}

pub(crate) fn followed(connection: &Connection) -> rusqlite::Result<Vec<Followed>> {
    connection
        .prepare_cached("SELECT * FROM followed ORDER BY name, channel")?
        .query_map([], read_followed)?
        .collect()
}

pub(crate) fn follow_of(
    connection: &Connection,
    channel: &ChannelId,
) -> rusqlite::Result<Option<Followed>> {
    sealed_row(connection, Table::Followed, channel.as_str(), read_followed)
}

pub(crate) fn refusal_of(
    connection: &Connection,
    channel: &ChannelId,
) -> rusqlite::Result<Option<Channel>> {
    sealed_row(connection, Table::RefusedChannel, channel.as_str(), |row| {
        Ok(Channel {
            id: channel_id(row, 1)?,
            name: row.get(2)?,
        })
    })
}

/// Whether a table has a row about this video.
pub(crate) fn has_video(
    connection: &Connection,
    table: Table,
    video: &VideoId,
) -> rusqlite::Result<bool> {
    let sql = format!("SELECT 1 FROM {} WHERE video = ?", table.name());
    connection.prepare_cached(&sql)?.exists([video.as_str()])
}

/// Reads a whole row of the table `seen`.
pub(crate) fn read_record(row: &Row<'_>) -> rusqlite::Result<Record> {
    let id: String = row.get(1)?;
    let channel = match row.get::<_, Option<String>>(3)? {
        None => None,
        Some(_) => Some(Channel {
            id: channel_id(row, 3)?,
            name: row.get(4)?,
        }),
    };
    Ok(Record {
        id: VideoId::new(id).map_err(|bad| no_id(1, bad))?,
        title: row.get(2)?,
        channel,
        seconds: row.get(5)?,
        place: row.get(6)?,
        watched: Watched::from_number(row.get(7)?),
        at: time(row, 8)?,
        turn: row.get(9)?,
    })
}

pub(crate) fn record_of(
    connection: &Connection,
    video: &VideoId,
) -> rusqlite::Result<Option<Record>> {
    sealed_row(connection, Table::Seen, video.as_str(), read_record)
}
