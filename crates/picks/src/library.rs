//! The five questions, answered by the library of the app.

use trochlea_core::{Channel, ChannelId, Trouble, VideoId};
use trochlea_library::{How, Library};

use crate::past::{Past, Watched};

impl Past for Library {
    fn followed(&self) -> Result<Vec<Channel>, Trouble> {
        let followed = Self::followed(self)?.into_iter();
        Ok(followed.map(|followed| followed.channel).collect())
    }

    fn watched(&self, at_most: u32) -> Result<Vec<Watched>, Trouble> {
        let seeds = self.seeds(at_most)?.into_iter();
        let watched = seeds.map(|seen| Watched {
            id: seen.id,
            title: seen.title,
            channel: seen.channel,
            here: seen.how != How::InExport,
        });
        Ok(watched.collect())
    }

    fn is_done_with(&self, video: &VideoId) -> Result<bool, Trouble> {
        Ok(self.is_watched(video)? || self.is_swiped(video)?)
    }

    fn is_refused(&self, video: &VideoId, channel: &ChannelId) -> Result<bool, Trouble> {
        Self::is_refused(self, video, channel)
    }

    fn is_endless(&self) -> Result<bool, Trouble> {
        Ok(self.settings()?.endless)
    }
}
