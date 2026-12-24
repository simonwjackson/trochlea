//! Takes over the channels and the history from a YouTube export (D20, D57).
//!
//! `docs/youtube.md` describes the files. Their names follow the language of the account, so they
//! are found by what is in them.

mod channels;
mod entry;
mod files;
mod html;
mod json;
mod titles;

use std::{collections::HashMap, path::Path};

use jiff::Timestamp;
use rusqlite::Connection;
use trochlea_core::{Channel, ChannelId, Trouble, VideoId};

use crate::{
    Followed, Library,
    played::{Record, Watched},
    rows::{self, Write},
    store::refused,
};
use entry::{Entry, What};

/// What came out of an export.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Imported {
    /// Channels in the export that he follows now, also those he followed before.
    pub channels: u32,
    /// Videos in the export, each counted once. They all count as watched now (D53).
    pub watched: u32,
    pub left_out: LeftOut,
}

/// What the export held and the library did not take, by reason.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LeftOut {
    /// Videos that no longer exist. The export does not say which ones.
    pub removed: u32,
    pub ads: u32,
    /// Songs in YouTube Music (D7).
    pub music: u32,
    /// Posts, games and whatever else is no video.
    pub other: u32,
    /// Channels that he refused here. An export does not overrule that.
    pub refused: u32,
    /// Files that broke off. What came before the break is taken over.
    pub broken_files: u32,
}

impl LeftOut {
    /// Everything but the files.
    #[must_use]
    pub const fn total(&self) -> u32 {
        self.removed + self.ads + self.music + self.other + self.refused
    }

    const fn add(&mut self, other: Self) {
        self.removed += other.removed;
        self.ads += other.ads;
        self.music += other.music;
        self.other += other.other;
        self.refused += other.refused;
        self.broken_files += other.broken_files;
    }
}

/// A video that an export says he watched.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Found {
    id: VideoId,
    title: String,
    channel: Option<Channel>,
    at: Option<Timestamp>,
    /// Its place in the export, for the files without readable times.
    turn: u32,
}

/// Everything that was read, before the library is asked about it.
#[derive(Debug, Default)]
struct Export {
    channels: Vec<Channel>,
    watched: HashMap<VideoId, Found>,
    left_out: LeftOut,
    /// Whether any file was one of an export.
    is_one: bool,
}

impl Library {
    /// Imports an export: a zip, the unpacked folder, a folder with several zips, or one file.
    ///
    /// All of it is saved, or nothing. The same export twice changes nothing the second time.
    /// What he did here is stronger: a follow keeps its first day, a refused channel stays refused,
    /// and a video keeps the place where he stopped.
    ///
    /// # Errors
    /// [`Trouble::NoExport`] when nothing of an export was found, and [`Trouble::Disk`] when the
    /// files cannot be read or the library cannot be saved.
    pub fn import(&self, files: &Path, now: Timestamp) -> Result<Imported, Trouble> {
        // Reading takes seconds. The library stays free for the other parts until it is done.
        let export = read(files)?;
        let mut store = self.store();
        let (writes, imported) = plan(store.truth(), &export, now).map_err(|why| refused(&why))?;
        store.save(&writes)?;
        Ok(imported)
    }
}

fn read(path: &Path) -> Result<Export, Trouble> {
    let mut export = Export::default();
    files::each(path, &mut |content| export.take(&content)).map_err(|why| refused(&why))?;
    if export.is_one {
        Ok(export)
    } else {
        Err(Trouble::NoExport)
    }
}

impl Export {
    /// Takes over what one file holds. Most files of an export are of no interest.
    fn take(&mut self, content: &files::Content) {
        let (entries, broken) = match content {
            files::Content::Csv(bytes) => {
                let channels = channels::read(bytes);
                self.is_one |= !channels.is_empty();
                self.channels.extend(channels);
                return;
            }
            files::Content::Json(bytes) => json::read(bytes),
            files::Content::Html(bytes) => (html::read(&String::from_utf8_lossy(bytes)), false),
            files::Content::Unreadable => {
                self.left_out.broken_files += 1;
                return;
            }
        };
        self.is_one |= !entries.is_empty();
        self.left_out.broken_files += u32::from(broken);
        self.take_entries(entries);
    }

    fn take_entries(&mut self, entries: Vec<Entry>) {
        let mut left_out = LeftOut::default();
        let mut videos = 0_u32;
        for (turn, entry) in (0_u32..).zip(entries) {
            match entry.what {
                What::Video(id) => {
                    videos += 1;
                    let found = Found {
                        id: id.clone(),
                        title: entry.title,
                        channel: entry.channel,
                        at: entry.at,
                        turn,
                    };
                    match self.watched.get_mut(&id) {
                        Some(before) => before.join(found),
                        None => drop(self.watched.insert(id, found)),
                    }
                }
                What::Removed => left_out.removed += 1,
                What::Ad => left_out.ads += 1,
                What::Music => left_out.music += 1,
                What::Other => left_out.other += 1,
                What::Search => {}
            }
        }
        // The searches are in a file of the same shape, with the ads that stood beside them.
        // Nobody misses those in his history.
        if videos > 0 {
            self.left_out.add(left_out);
        }
    }
}

impl Found {
    /// The same video twice: the latest time counts, and anything that only one of them says.
    fn join(&mut self, other: Self) {
        self.at = self.at.max(other.at);
        self.turn = self.turn.min(other.turn);
        self.channel = self.channel.take().or(other.channel);
    }
}

/// What the library has to write, and what the screen says about it.
fn plan(
    truth: &Connection,
    export: &Export,
    now: Timestamp,
) -> rusqlite::Result<(Vec<Write>, Imported)> {
    let mut writes = Vec::new();
    let mut imported = Imported {
        left_out: export.left_out,
        ..Imported::default()
    };
    let channels: HashMap<&ChannelId, &Channel> =
        (export.channels.iter().map(|channel| (&channel.id, channel))).collect();
    for channel in channels.into_values() {
        if rows::refusal_of(truth, &channel.id)?.is_some() {
            imported.left_out.refused += 1;
            continue;
        }
        imported.channels += 1;
        if rows::follow_of(truth, &channel.id)?.is_none() {
            writes.push(Write::followed(&Followed {
                channel: channel.clone(),
                since: now,
            }));
        }
    }
    // In the order of the file, SQLite fills one page after the other.
    let mut watched: Vec<&Found> = export.watched.values().collect();
    watched.sort_unstable_by(|one, other| one.id.cmp(&other.id));
    for found in watched {
        imported.watched += 1;
        let before = rows::record_of(truth, &found.id)?;
        let after = merged(before.as_ref(), found);
        if before.as_ref() != Some(&after) {
            writes.push(Write::seen(&after));
        }
    }
    Ok((writes, imported))
}

/// What the library knows about a video after an export named it.
fn merged(before: Option<&Record>, found: &Found) -> Record {
    let Some(before) = before else {
        return Record {
            id: found.id.clone(),
            title: found.title.clone(),
            channel: found.channel.clone(),
            seconds: None,
            place: None,
            watched: Watched::InExport,
            at: found.at,
            turn: found.turn,
        };
    };
    let mut after = before.clone();
    after.watched = after.watched.max(Watched::InExport);
    after.channel = after.channel.or_else(|| found.channel.clone());
    let only_from_exports = before.watched == Watched::InExport && before.place.is_none();
    if only_from_exports {
        after.at = after.at.max(found.at);
    }
    after
}
