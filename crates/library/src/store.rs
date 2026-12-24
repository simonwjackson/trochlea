//! The file, its copies, and what happens when one of them is damaged.
//!
//! | File | Holds |
//! |---|---|
//! | `library.db` | everything he did |
//! | `library-copy.db` | the same, written after it, so that one damaged file loses nothing |
//! | `library-day.db` | the same from up to a day ago, for the day on which both are damaged |
//! | `library.lock` | nothing. The app that runs holds it |
//!
//! What he deletes leaves all of them in the same call (D31).

use std::{
    fs::{self, File, OpenOptions, TryLockError},
    path::{Path, PathBuf},
    time::{Duration, SystemTime},
};

use jiff::{Timestamp, tz::TimeZone};
use rusqlite::{Connection, ErrorCode, MAIN_DB, OpenFlags, TransactionBehavior, ffi};
use trochlea_core::Trouble;

use crate::{
    files::{
        beside, make_folder, open_his, remove, replace, same_bytes, set_aside, sync_folder_of,
    },
    rows::{Table, Write, seals_hold},
    steps::{Step, bring_forward, version},
};

const TRUTH: &str = "library.db";
const COPY: &str = "library-copy.db";
const DAY: &str = "library-day.db";
const LOCK: &str = "library.lock";

const ONE_DAY: Duration = Duration::from_secs(24 * 60 * 60);

#[derive(Debug)]
pub(crate) struct Store {
    folder: PathBuf,
    truth: Connection,
    /// Missing when the copy could not be written. The next save makes a new one.
    copy: Option<Connection>,
    /// Last, so that the files are closed before another start gets them.
    _lock: Lock,
}

/// The system lets go of it when the app ends, however it ends.
#[derive(Debug)]
struct Lock(File);

impl Drop for Lock {
    /// Closing the file is not enough. A process that the app starts at this moment, such as
    /// yt-dlp, holds it too until its own program begins.
    fn drop(&mut self) {
        if let Err(why) = self.0.unlock() {
            tracing::warn!(%why, "the library was not released");
        }
    }
}

/// What was found where a file should be.
enum Health {
    Missing,
    Empty,
    Good(Connection, usize),
    /// A later version of the app wrote it.
    Newer,
    Damaged,
    /// The disk failed to read it. Its bytes may be fine.
    Unreadable(Trouble),
}

/// How closely a file is looked at.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Look {
    /// It equals its copy, byte for byte. Damage in one of them would show. A power cut can tear
    /// both in the same way, so the structure is looked at.
    Trusting,
    EveryRow,
}

pub(crate) fn refused(why: &impl ToString) -> Trouble {
    Trouble::Disk {
        why: why.to_string(),
    }
}

impl Store {
    pub(crate) fn open(
        folder: &Path,
        now: Timestamp,
        steps: &[Step],
    ) -> Result<(Self, Option<Trouble>), Trouble> {
        let lock = claim(folder)?;
        let (truth, trouble) = find(folder, now, steps)?;
        Ok((Self::with(folder, truth, now, lock), trouble))
    }

    /// Moves the files aside when nothing can be saved from them, and begins with an empty one.
    pub(crate) fn begin_again(
        folder: &Path,
        now: Timestamp,
        steps: &[Step],
    ) -> Result<(Self, Option<PathBuf>), Trouble> {
        let lock = claim(folder)?;
        let (truth, aside) = match find(folder, now, steps) {
            Ok((truth, _)) => (truth, None),
            Err(Trouble::LibraryDamaged) => {
                // The journal first: beside a new file, SQLite would play it back into that one.
                let files = [TRUTH, COPY, DAY].map(|name| folder.join(name));
                let files: Vec<_> = files
                    .into_iter()
                    .flat_map(|file| [beside(&file, "-journal"), file])
                    .collect();
                let date = now.to_zoned_datetime(TimeZone::UTC).date();
                let aside = set_aside(folder, &format!("damaged-{date}"), &files)
                    .map_err(|why| refused(&why))?;
                tracing::warn!("the damaged library was moved aside, and an empty one begins");
                (find(folder, now, steps)?.0, Some(aside))
            }
            Err(other) => return Err(other),
        };
        Ok((Self::with(folder, truth, now, lock), aside))
    }

    /// Goes on with a good file, and brings the copies up to it.
    fn with(folder: &Path, truth: Connection, now: Timestamp, lock: Lock) -> Self {
        let mut store = Self {
            folder: folder.to_owned(),
            truth,
            copy: None,
            _lock: lock,
        };
        // A disk without room for the copies is no reason to keep him from his library.
        let copied = if are_twins(&folder.join(TRUTH), &folder.join(COPY)) {
            store.connect_copy()
        } else {
            // Every row was looked at just now.
            store.renew_copy()
        };
        if let Err(why) = copied.and_then(|()| store.renew_day_when_old(now)) {
            tracing::warn!(%why, "the library has no fresh copy");
        }
        store
    }

    /// Where the questions go.
    pub(crate) const fn truth(&self) -> &Connection {
        &self.truth
    }

    /// Saves all of it or nothing. When this gives `Ok`, it is on the disk.
    ///
    /// An error after something was taken away can also mean that a copy still has it. The same
    /// call again puts that right.
    pub(crate) fn save(&mut self, writes: &[Write]) -> Result<(), Trouble> {
        if writes.is_empty() {
            return Ok(());
        }
        let takes_away = writes.iter().any(Write::takes_away);
        if takes_away {
            let day = self.folder.join(DAY);
            remove(&day)
                .and_then(|()| sync_folder_of(&day))
                .map_err(|why| refused(&why))?;
        }
        apply(&mut self.truth, writes).map_err(|why| refused(&why))?;
        if let Err(why) = self.save_copy(writes) {
            tracing::warn!(%why, "the copy of the library was not written");
            if takes_away {
                return Err(why);
            }
        }
        if takes_away && let Err(why) = self.renew_day(None) {
            tracing::warn!(%why, "the library has no copy of the day");
        }
        Ok(())
    }

    /// Puts the same writes into the copy, or makes a new one when it had stayed behind.
    fn save_copy(&mut self, writes: &[Write]) -> Result<(), Trouble> {
        if let Some(copy) = &mut self.copy {
            match apply(copy, writes) {
                Ok(()) => return Ok(()),
                Err(why) => tracing::warn!(%why, "the copy of the library stayed behind"),
            }
        }
        self.copy = None;
        // Damage must not travel from the file into its copy. A new connection reads what is on
        // the disk now, and not what this one still knows.
        match examine(&self.folder.join(TRUTH), Look::EveryRow, usize::MAX)? {
            Health::Good(..) => self.renew_copy(),
            _ => Err(refused(
                &"the library is damaged. The next start repairs it",
            )),
        }
    }

    /// Only for a file that is known to be good.
    fn renew_copy(&mut self) -> Result<(), Trouble> {
        let (truth, copy) = (self.folder.join(TRUTH), self.folder.join(COPY));
        replace(&truth, &copy, None).map_err(|why| refused(&why))?;
        self.connect_copy()
    }

    fn connect_copy(&mut self) -> Result<(), Trouble> {
        let copy = connect(&self.folder.join(COPY)).map_err(|why| refused(&why))?;
        self.copy = Some(copy);
        Ok(())
    }

    fn renew_day_when_old(&self, now: Timestamp) -> Result<(), Trouble> {
        let made = saved_at(&self.folder.join(DAY));
        let age = (system(now).zip(made)).and_then(|(now, made)| now.duration_since(made).ok());
        // A copy from the future comes from a wrong clock. It is replaced too.
        if age.is_some_and(|age| age < ONE_DAY) {
            return Ok(());
        }
        self.renew_day(system(now))
    }

    fn renew_day(&self, now: Option<SystemTime>) -> Result<(), Trouble> {
        let (truth, day) = (self.folder.join(TRUTH), self.folder.join(DAY));
        replace(&truth, &day, now).map_err(|why| refused(&why))
    }
}

/// The file in the newest version, or the best copy in its place, or an empty one at the start.
fn find(
    folder: &Path,
    now: Timestamp,
    steps: &[Step],
) -> Result<(Connection, Option<Trouble>), Trouble> {
    let (path, copy) = (folder.join(TRUTH), folder.join(COPY));
    for name in [TRUTH, COPY, DAY] {
        remove(&beside(&folder.join(name), ".new")).map_err(|why| refused(&why))?;
    }
    let look = if are_twins(&path, &copy) {
        Look::Trusting
    } else {
        Look::EveryRow
    };
    let (mut truth, from, trouble) = match examine(&path, look, steps.len())? {
        Health::Good(truth, from) => (truth, from, None),
        Health::Newer => return Err(Trouble::LibraryNewer),
        bad => take_a_copy(folder, bad, steps.len())?,
    };
    if from < steps.len() {
        if from > 0 {
            // Whatever the step does, yesterday's version is still there.
            replace(&path, &folder.join(DAY), system(now)).map_err(|why| refused(&why))?;
        }
        bring_forward(&mut truth, from, steps).map_err(|why| refused(&why))?;
    }
    Ok((truth, trouble))
}

fn claim(folder: &Path) -> Result<Lock, Trouble> {
    let lock = make_folder(folder).and_then(|()| open_his(&folder.join(LOCK)));
    let lock = lock.map_err(|why| refused(&why))?;
    match lock.try_lock() {
        Ok(()) => Ok(Lock(lock)),
        Err(TryLockError::WouldBlock) => Err(Trouble::LibraryInUse),
        Err(TryLockError::Error(why)) => Err(refused(&why)),
    }
}

fn system(time: Timestamp) -> Option<SystemTime> {
    SystemTime::try_from(time).ok()
}

fn saved_at(path: &Path) -> Option<SystemTime> {
    fs::metadata(path).and_then(|file| file.modified()).ok()
}

/// Whether the file and its copy are equal, with nothing half done in either.
fn are_twins(truth: &Path, copy: &Path) -> bool {
    let half_done = [truth, copy]
        .iter()
        .any(|path| beside(path, "-journal").exists());
    !half_done && same_bytes(truth, copy).unwrap_or(false)
}

/// Puts the best copy in the place of the file, or begins an empty library when there never was one.
fn take_a_copy(
    folder: &Path,
    found: Health,
    newest: usize,
) -> Result<(Connection, usize, Option<Trouble>), Trouble> {
    let path = folder.join(TRUTH);
    let mut damaged = matches!(found, Health::Damaged);
    let mut unreadable = match found {
        Health::Unreadable(why) => Some(why),
        _ => None,
    };
    for name in [COPY, DAY] {
        let copy = folder.join(name);
        let saved = saved_at(&copy);
        match examine(&copy, Look::EveryRow, newest)? {
            Health::Missing => {}
            Health::Empty | Health::Damaged => damaged = true,
            Health::Unreadable(why) => unreadable = Some(why),
            Health::Newer => return Err(Trouble::LibraryNewer),
            Health::Good(_, version) => {
                replace(&copy, &path, saved).map_err(|why| refused(&why))?;
                let truth = connect(&path).map_err(|why| refused(&why))?;
                let copy = saved
                    .and_then(|saved| Timestamp::try_from(saved).ok())
                    .unwrap_or(Timestamp::UNIX_EPOCH);
                tracing::warn!("the library was damaged, and a copy took its place");
                return Ok((truth, version, Some(Trouble::LibraryRestored { copy })));
            }
        }
    }
    // Nothing is touched, so that somebody can still try to save what is in there. A disk that
    // does not read may do so tomorrow, and then nobody has to begin again.
    if let Some(why) = unreadable {
        return Err(why);
    }
    if damaged {
        return Err(Trouble::LibraryDamaged);
    }
    open_his(&path).map_err(|why| refused(&why))?;
    let truth = connect(&path).map_err(|why| refused(&why))?;
    Ok((truth, 0, None))
}

fn connect(path: &Path) -> rusqlite::Result<Connection> {
    let flags = OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    let connection = Connection::open_with_flags(path, flags)?;
    connection.busy_timeout(Duration::from_secs(2))?;
    connection.set_prepared_statement_cache_capacity(64);
    connection.execute_batch(
        // `EXTRA` also waits for the folder, so a saved deed survives a power cut.
        "PRAGMA synchronous = EXTRA;
        -- Zeroes take the place of what is deleted (D31).
        PRAGMA secure_delete = ON;
        -- Nothing he did goes into a temporary folder.
        PRAGMA temp_store = MEMORY;
        PRAGMA cache_size = -16000;
        PRAGMA cell_size_check = ON;
        PRAGMA trusted_schema = OFF;
        PRAGMA journal_mode = DELETE;",
    )?;
    Ok(connection)
}

fn apply(connection: &mut Connection, writes: &[Write]) -> rusqlite::Result<()> {
    let change = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    for write in writes {
        write.apply(&change)?;
    }
    change.commit()
}

fn examine(path: &Path, look: Look, newest: usize) -> Result<Health, Trouble> {
    match fs::metadata(path) {
        Err(why) if why.kind() == std::io::ErrorKind::NotFound => return Ok(Health::Missing),
        Err(why) => return Err(refused(&why)),
        Ok(file) if file.len() == 0 => return Ok(Health::Empty),
        Ok(_) => {}
    }
    let looked = connect(path).and_then(|connection| {
        // SQLite opens a file that it may not write, and only the first save would fail. The
        // right is missing, or a damaged byte in the file says that a later SQLite made it.
        if connection.is_readonly(MAIN_DB)? {
            let damaged = OpenOptions::new().write(true).open(path).is_ok();
            return Err(rusqlite::Error::SqliteFailure(
                ffi::Error::new(if damaged {
                    ffi::SQLITE_NOTADB
                } else {
                    ffi::SQLITE_READONLY
                }),
                Some("the file cannot be written".to_owned()),
            ));
        }
        let mut inside = look_inside(&connection, look)?;
        // A step may give rows a new seal. It must not make a damaged one look good.
        if matches!(inside, Inside::Good(version) if version < newest) && look != Look::EveryRow {
            inside = look_inside(&connection, Look::EveryRow)?;
        }
        Ok((connection, inside))
    });
    match looked {
        Ok((_, Inside::Damaged)) => Ok(Health::Damaged),
        Ok((_, Inside::Empty)) => Ok(Health::Empty),
        Ok((_, Inside::Good(version))) if version > newest => Ok(Health::Newer),
        Ok((connection, Inside::Good(version))) => Ok(Health::Good(connection, version)),
        Err(why) if is_damage(&why) => Ok(Health::Damaged),
        Err(why) if does_not_read(&why) => Ok(Health::Unreadable(refused(&why))),
        Err(why) => Err(refused(&why)),
    }
}

enum Inside {
    Empty,
    Good(usize),
    Damaged,
}

fn look_inside(connection: &Connection, look: Look) -> rusqlite::Result<Inside> {
    let check = match look {
        Look::Trusting => "PRAGMA quick_check(1)",
        Look::EveryRow => "PRAGMA integrity_check(1)",
    };
    let found: String = connection.query_row(check, [], |row| row.get(0))?;
    if found != "ok" {
        return Ok(Inside::Damaged);
    }
    let tables: i64 =
        connection.query_row("SELECT count(*) FROM sqlite_schema", [], |row| row.get(0))?;
    if tables == 0 {
        return Ok(Inside::Empty);
    }
    let Some(version) = version(connection)? else {
        return Ok(Inside::Damaged);
    };
    if look == Look::EveryRow {
        for table in Table::ALL {
            // A newer file may have no such table. Then it is not ours to judge.
            if !connection.table_exists(None::<&str>, table.name())? {
                continue;
            }
            if !seals_hold(connection, table.name())? {
                return Ok(Inside::Damaged);
            }
        }
    }
    Ok(Inside::Good(version))
}

/// Whether the disk failed to give the bytes. A good copy helps here too.
fn does_not_read(why: &rusqlite::Error) -> bool {
    let code = why.sqlite_error().map(|found| found.extended_code.get());
    matches!(
        code,
        Some(ffi::SQLITE_IOERR_READ | ffi::SQLITE_IOERR_CORRUPTFS)
    )
}

/// Whether an error says that the bytes are wrong, and not that the disk or the rights are.
///
/// Taking one for the other is bad in both directions: a file without rights must not be replaced.
fn is_damage(why: &rusqlite::Error) -> bool {
    match why {
        rusqlite::Error::SqliteFailure(found, _) => match found.code {
            ErrorCode::DatabaseCorrupt | ErrorCode::NotADatabase | ErrorCode::Unknown => true,
            ErrorCode::SystemIoFailure => matches!(
                found.extended_code.get(),
                ffi::SQLITE_IOERR_SHORT_READ | ffi::SQLITE_IOERR_DATA
            ),
            _ => false,
        },
        // A row that is missing, or holds another kind of value than it must.
        _ => true,
    }
}
