//! The versions of the file. Each one brings its own step forward.
//!
//! A step that was released never changes again: files in that version exist.

use rusqlite::{Connection, Transaction, TransactionBehavior, types::Value};

use crate::rows::{seal, seal_again};

pub(crate) type Step = fn(&Transaction<'_>) -> rusqlite::Result<()>;

/// The first step makes version 1 out of nothing.
pub(crate) const STEPS: &[Step] = &[first, second];

/// The seal comes first, so that a later version can add a column at the end.
fn first(change: &Transaction<'_>) -> rusqlite::Result<()> {
    change.execute_batch(
        "CREATE TABLE file (
            seal INTEGER NOT NULL,
            version INTEGER NOT NULL
        ) STRICT;
        CREATE TABLE followed (
            seal INTEGER NOT NULL,
            channel TEXT NOT NULL PRIMARY KEY,
            name TEXT NOT NULL,
            since INTEGER NOT NULL
        ) STRICT, WITHOUT ROWID;
        CREATE TABLE refused_channel (
            seal INTEGER NOT NULL,
            channel TEXT NOT NULL PRIMARY KEY,
            name TEXT NOT NULL
        ) STRICT, WITHOUT ROWID;
        CREATE TABLE refused_video (
            seal INTEGER NOT NULL,
            video TEXT NOT NULL PRIMARY KEY,
            title TEXT NOT NULL,
            channel TEXT NOT NULL,
            channel_name TEXT NOT NULL
        ) STRICT, WITHOUT ROWID;
        CREATE TABLE swiped (
            seal INTEGER NOT NULL,
            video TEXT NOT NULL PRIMARY KEY
        ) STRICT, WITHOUT ROWID;
        CREATE TABLE seen (
            seal INTEGER NOT NULL,
            video TEXT NOT NULL PRIMARY KEY,
            title TEXT NOT NULL,
            channel TEXT,
            channel_name TEXT,
            seconds INTEGER,
            place INTEGER,
            watched INTEGER NOT NULL CHECK (watched IN (0, 1, 2)),
            at INTEGER,
            turn INTEGER NOT NULL,
            halfway INTEGER NOT NULL,
            CHECK (watched <> 0 OR place IS NOT NULL)
        ) STRICT, WITHOUT ROWID;
        CREATE INDEX seen_order ON seen (halfway DESC, at DESC, turn, video);
        CREATE TABLE kept (
            seal INTEGER NOT NULL,
            video TEXT NOT NULL,
            from_ms INTEGER NOT NULL,
            to_ms INTEGER NOT NULL,
            PRIMARY KEY (video, from_ms, to_ms)
        ) STRICT, WITHOUT ROWID;
        CREATE TABLE setting (
            seal INTEGER NOT NULL,
            name TEXT NOT NULL PRIMARY KEY,
            value TEXT NOT NULL
        ) STRICT, WITHOUT ROWID;",
    )
}

/// Version 2 keeps when he refused something. What he refused before has no time.
fn second(change: &Transaction<'_>) -> rusqlite::Result<()> {
    change.execute_batch(
        "ALTER TABLE refused_channel ADD COLUMN at INTEGER;
        ALTER TABLE refused_video ADD COLUMN at INTEGER;",
    )?;
    seal_again(change, "refused_channel", "channel")?;
    seal_again(change, "refused_video", "video")
}

/// The version of a file, or `None` when its seal does not hold.
///
/// The seal covers the text of all tables. Otherwise a changed letter in a column's kind goes
/// unnoticed, and SQLite writes later rows in another way.
pub(crate) fn version(connection: &Connection) -> rusqlite::Result<Option<usize>> {
    let (found, version): (i64, i64) =
        connection.query_row("SELECT seal, version FROM file", [], |row| {
            Ok((row.get(0)?, row.get(1)?))
        })?;
    let holds = found == seal_of_file(connection, version)?;
    Ok(usize::try_from(version).ok().filter(|_| holds))
}

fn seal_of_file(connection: &Connection, version: i64) -> rusqlite::Result<i64> {
    let mut values = vec![Value::Integer(version)];
    let mut statement = connection
        .prepare("SELECT type, name, tbl_name, sql FROM sqlite_schema ORDER BY type, name")?;
    let mut rows = statement.query([])?;
    while let Some(row) = rows.next()? {
        for column in 0..4 {
            values.push(row.get(column)?);
        }
    }
    Ok(seal("file", &values))
}

/// Brings a file from version `from` to the newest one, or leaves it as it is.
pub(crate) fn bring_forward(
    connection: &mut Connection,
    from: usize,
    steps: &[Step],
) -> rusqlite::Result<()> {
    if from >= steps.len() {
        return Ok(());
    }
    let change = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    for step in &steps[from..] {
        step(&change)?;
    }
    let version = i64::try_from(steps.len()).unwrap_or(i64::MAX);
    let sealed = seal_of_file(&change, version)?;
    change.execute("DELETE FROM file", [])?;
    change.execute("INSERT INTO file VALUES (?, ?)", [sealed, version])?;
    change.commit()
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use std::fs;

    use jiff::Timestamp;
    use tempfile::tempdir;
    use trochlea_core::{Channel, ChannelId, Trouble};

    use super::*;
    use crate::{
        Followed,
        rows::{self, Write},
        store::Store,
    };

    /// What a later version may do: a new column and a new table.
    fn later(change: &Transaction<'_>) -> rusqlite::Result<()> {
        change.execute_batch(
            "ALTER TABLE swiped ADD COLUMN at INTEGER;
            CREATE TABLE later (seal INTEGER NOT NULL, video TEXT NOT NULL PRIMARY KEY) STRICT;",
        )?;
        seal_again(change, "swiped", "video")
    }

    fn broken(change: &Transaction<'_>) -> rusqlite::Result<()> {
        later(change)?;
        change.execute_batch("SELECT no_such_thing")
    }

    const LATER: &[Step] = &[first, second, later];

    fn follow() -> Followed {
        Followed {
            channel: Channel {
                id: ChannelId::new("UCinvented00000000000001").unwrap(),
                name: "Invented".to_owned(),
            },
            since: Timestamp::UNIX_EPOCH,
        }
    }

    #[test]
    fn a_new_version_brings_an_old_file_forward_and_keeps_everything() {
        let folder = tempdir().unwrap();
        let open = |steps: &[Step]| Store::open(folder.path(), Timestamp::UNIX_EPOCH, steps);
        let (mut store, _) = open(STEPS).unwrap();
        let swiped = trochlea_core::VideoId::new("inv00000001").unwrap();
        store
            .save(&[Write::followed(&follow()), Write::swiped(&swiped)])
            .unwrap();
        drop(store);

        // A step that fails leaves the old version as it was.
        assert!(matches!(
            open(&[first, second, broken]),
            Err(Trouble::Disk { .. })
        ));
        assert_eq!(
            rows::followed(open(STEPS).unwrap().0.truth()).unwrap(),
            [follow()]
        );

        let (store, trouble) = open(LATER).unwrap();
        assert_eq!(trouble, None);
        assert_eq!(rows::followed(store.truth()).unwrap(), [follow()]);
        drop(store);
        // Every row has a seal that holds, in the copy too.
        fs::write(folder.path().join("library.db"), "damaged").unwrap();
        let (store, trouble) = open(LATER).unwrap();
        assert!(matches!(trouble, Some(Trouble::LibraryRestored { .. })));
        assert_eq!(rows::followed(store.truth()).unwrap(), [follow()]);
    }

    #[test]
    fn an_older_app_does_not_touch_the_file_of_a_newer_one() {
        let folder = tempdir().unwrap();
        let open = |steps: &[Step]| Store::open(folder.path(), Timestamp::UNIX_EPOCH, steps);
        drop(open(LATER).unwrap());
        let before = fs::read(folder.path().join("library.db")).unwrap();
        assert_eq!(open(STEPS).map(drop), Err(Trouble::LibraryNewer));
        // Also when only its copies are left.
        fs::remove_file(folder.path().join("library.db")).unwrap();
        assert_eq!(open(STEPS).map(drop), Err(Trouble::LibraryNewer));
        assert_eq!(
            fs::read(folder.path().join("library-copy.db")).unwrap(),
            before
        );
    }
}
