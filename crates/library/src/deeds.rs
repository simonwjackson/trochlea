//! What he does. Each deed is read, worked out and saved in one go.

use jiff::Timestamp;
use rusqlite::Connection;
use trochlea_core::{Channel, ChannelId, Trouble, Video, VideoId};

use crate::{
    Followed, Library,
    played::played,
    rows::{self, Table, Write},
    settings::Setting,
    store::refused,
};

/// Puts back what one deed changed (R2).
///
/// It cannot be copied, and [`Library::undo`] takes it away, so it works once. It is nowhere on
/// the disk, so it ends with the app.
#[derive(Debug)]
pub struct Undo(Vec<Write>);

/// What a deed writes, and what puts it back.
#[derive(Debug, Default)]
struct Deed {
    writes: Vec<Write>,
    back: Vec<Write>,
}

impl Library {
    /// Follows a channel. It is no longer refused.
    ///
    /// # Errors
    /// [`Trouble::Disk`] when it could not be saved.
    pub fn follow(&self, channel: &Channel, now: Timestamp) -> Result<Undo, Trouble> {
        self.deed(|truth| {
            let mut deed = Deed::default();
            if let Some(refused) = rows::refusal_of(truth, &channel.id)? {
                let drop = Write::drop_channel(Table::RefusedChannel, &channel.id);
                deed.writes.push(drop);
                deed.back.push(Write::refused_channel(&refused));
            }
            let before = rows::follow_of(truth, &channel.id)?;
            // The first day counts, because it decides which videos are new (D43).
            let since = before.as_ref().map_or(now, |before| before.since);
            let after = Followed {
                channel: channel.clone(),
                since,
            };
            if before.as_ref() != Some(&after) {
                deed.writes.push(Write::followed(&after));
            }
            if before.is_none() {
                let drop = Write::drop_channel(Table::Followed, &channel.id);
                deed.back.push(drop);
            }
            Ok(deed)
        })
    }

    /// # Errors
    /// [`Trouble::Disk`] when it could not be saved.
    pub fn unfollow(&self, channel: &ChannelId) -> Result<Undo, Trouble> {
        self.deed(|truth| {
            let mut deed = Deed::default();
            if let Some(before) = rows::follow_of(truth, channel)? {
                let drop = Write::drop_channel(Table::Followed, channel);
                deed.writes.push(drop);
                deed.back.push(Write::followed(&before));
            }
            Ok(deed)
        })
    }

    /// "Not for me" on one video.
    ///
    /// # Errors
    /// [`Trouble::Disk`] when it could not be saved.
    pub fn refuse_video(&self, video: &Video) -> Result<Undo, Trouble> {
        self.once(Table::RefusedVideo, &video.id, Write::refused_video(video))
    }

    /// "Not for me" on a whole channel. He no longer follows it.
    ///
    /// # Errors
    /// [`Trouble::Disk`] when it could not be saved.
    pub fn refuse_channel(&self, channel: &Channel) -> Result<Undo, Trouble> {
        self.deed(|truth| {
            let mut deed = Deed::default();
            if let Some(before) = rows::follow_of(truth, &channel.id)? {
                let drop = Write::drop_channel(Table::Followed, &channel.id);
                deed.writes.push(drop);
                deed.back.push(Write::followed(&before));
            }
            if rows::refusal_of(truth, &channel.id)?.is_none() {
                deed.writes.push(Write::refused_channel(channel));
                let drop = Write::drop_channel(Table::RefusedChannel, &channel.id);
                deed.back.push(drop);
            }
            Ok(deed)
        })
    }

    /// # Errors
    /// [`Trouble::Disk`] when it could not be saved.
    pub fn swipe_away(&self, video: &VideoId) -> Result<Undo, Trouble> {
        self.once(Table::Swiped, video, Write::swiped(video))
    }

    /// # Errors
    /// [`Trouble::Disk`] when it could not be saved. The deed then stands.
    pub fn undo(&self, undo: Undo) -> Result<(), Trouble> {
        self.store().save(&undo.0)
    }

    /// He played the video up to this second. From 80 % on it counts as watched (D47).
    ///
    /// # Errors
    /// [`Trouble::Disk`] when it could not be saved.
    pub fn played_to(&self, video: &Video, seconds: u32, now: Timestamp) -> Result<(), Trouble> {
        self.deed(|truth| {
            let before = rows::record_of(truth, &video.id)?;
            let after = played(before.clone(), video, seconds, now);
            let writes = after
                .filter(|after| before.as_ref() != Some(after))
                .map(|after| Write::seen(&after));
            Ok(Deed {
                writes: writes.into_iter().collect(),
                back: Vec::new(),
            })
        })?;
        Ok(())
    }

    /// He pressed "Go back". This part of this video is never skipped again (R3).
    ///
    /// # Errors
    /// [`Trouble::Disk`] when it could not be saved.
    pub fn do_not_skip(&self, video: &VideoId, from_ms: u32, to_ms: u32) -> Result<(), Trouble> {
        if from_ms >= to_ms {
            return Ok(());
        }
        self.store().save(&[Write::kept(video, from_ms, to_ms)])
    }

    /// Deletes everything about a video, so that no trace is left (D31).
    ///
    /// # Errors
    /// [`Trouble::Disk`] when a trace may be left. The same call again finishes the work.
    pub fn forget(&self, video: &VideoId) -> Result<(), Trouble> {
        let writes = Table::OF_VIDEOS.map(|table| Write::drop_video(table, video));
        self.store().save(&writes)
    }

    /// # Errors
    /// [`Trouble::Disk`] when it could not be saved.
    pub fn change(&self, setting: Setting) -> Result<(), Trouble> {
        let (name, value) = setting.words();
        self.store().save(&[Write::setting(name, value)])
    }

    /// A deed on a video that means nothing the second time.
    fn once(&self, table: Table, video: &VideoId, write: Write) -> Result<Undo, Trouble> {
        self.deed(|truth| {
            if rows::has_video(truth, table, video)? {
                return Ok(Deed::default());
            }
            Ok(Deed {
                writes: vec![write],
                back: vec![Write::drop_video(table, video)],
            })
        })
    }

    fn deed(
        &self,
        plan: impl FnOnce(&Connection) -> rusqlite::Result<Deed>,
    ) -> Result<Undo, Trouble> {
        let mut store = self.store();
        let deed = plan(store.truth()).map_err(|why| refused(&why))?;
        store.save(&deed.writes)?;
        Ok(Undo(deed.back))
    }
}
