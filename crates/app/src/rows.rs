//! What a list and the first page show of a video: what YouTube says of it, and what he did with it.

use std::collections::BTreeSet;

use trochlea_core::{Channel, ChannelId, Pick, Playable, Trouble, Video, VideoId};
use trochlea_library::{How, Library};
use trochlea_screens::messages::{Offer, Offered, Row, Seen};
use trochlea_youtube::Card;

use crate::album::Album;

/// An export does not always know the channel of a video, and a row needs one. This one has no name, and nobody has it.
pub(crate) fn nobody() -> Channel {
    Channel {
        id: ChannelId::new("UC----------------------")
            .unwrap_or_else(|_| unreachable!("it has the right length")),
        name: String::new(),
    }
}

/// Knows what he did, for one page.
pub(crate) struct Dresser<'a> {
    library: &'a Library,
    album: &'a Album,
    follows: BTreeSet<ChannelId>,
    /// Lists show words, so only the picture in the light is needed (D69).
    pub quiet: bool,
}

impl<'a> Dresser<'a> {
    pub fn new(library: &'a Library, album: &'a Album) -> Result<Self, Trouble> {
        let followed = library.followed()?.into_iter();
        Ok(Self {
            library,
            album,
            follows: followed.map(|followed| followed.channel.id).collect(),
            quiet: library.settings()?.quiet,
        })
    }

    pub fn follows(&self, channel: &ChannelId) -> bool {
        self.follows.contains(channel)
    }

    fn seen(&self, video: &VideoId) -> Result<Seen, Trouble> {
        Ok(self
            .library
            .seen(video)?
            .map_or(Seen::No, |seen| as_seen(seen.how)))
    }

    pub fn rows(&self, cards: &[Card]) -> Result<Vec<Row>, Trouble> {
        cards.iter().map(|card| self.row(card)).collect()
    }

    fn row(&self, card: &Card) -> Result<Row, Trouble> {
        let video = card.video.clone();
        Ok(Row {
            at: card
                .came_out
                .map(|came_out| came_out.latest)
                .or(video.published),
            playable: card.playable,
            follows: self.follows(&video.channel.id),
            seen: self.seen(&video.id)?,
            picture: self.album.get(&video.id),
            video,
        })
    }

    pub fn of_history(&self, seen: trochlea_library::Seen) -> Row {
        let channel = seen.channel.unwrap_or_else(nobody);
        Row {
            at: seen.at,
            // Nobody asked again since he played it.
            playable: Playable::Unknown,
            follows: self.follows(&channel.id),
            seen: as_seen(seen.how),
            picture: self.album.get(&seen.id),
            video: Video {
                id: seen.id,
                title: seen.title,
                channel,
                seconds: seen.seconds,
                published: None,
                was_live: false,
            },
        }
    }

    pub fn offers(&self, picks: Vec<Pick>) -> Result<Vec<Offer>, Trouble> {
        picks.into_iter().map(|pick| self.offer(pick)).collect()
    }

    fn offer(&self, pick: Pick) -> Result<Offer, Trouble> {
        let video = &pick.video;
        let state = if self.library.is_refused(&video.id, &video.channel.id)?
            // On the first page a swipe puts a video away too, and there is no other word for that.
            || self.library.is_swiped(&video.id)?
        {
            Offered::Refused
        } else if self.library.is_watched(&video.id)? {
            Offered::Watched
        } else {
            Offered::Waiting
        };
        Ok(Offer {
            picture: self.album.get(&video.id),
            state,
            pick,
        })
    }
}

/// As long as the library is not open, nobody knows more.
pub(crate) fn waiting(album: &Album, picks: Vec<Pick>) -> Vec<Offer> {
    let offer = |pick: Pick| Offer {
        picture: album.get(&pick.video.id),
        state: Offered::Waiting,
        pick,
    };
    picks.into_iter().map(offer).collect()
}

const fn as_seen(how: How) -> Seen {
    match how {
        How::Halfway { place } => Seen::Halfway { place },
        How::Watched | How::InExport => Seen::Watched,
    }
}
