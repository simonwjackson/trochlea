//! New videos of a followed channel.

use jiff::Timestamp;
use quick_xml::{Reader as Xml, events::Event};
use serde::{Deserialize, Serialize};
use trochlea_core::{Channel, ChannelId, Playable, Trouble, Video, VideoId};

use crate::{
    cards::{CameOut, Card},
    net::Request,
    queue::Kind,
    youtube::{YouTube, changed},
};

impl YouTube {
    /// The newest long videos of a channel: no Shorts, no streams, and nothing for members only.
    ///
    /// From the feed there are up to 15, each with the second it came out, but without a length. When the
    /// feed server is down, as it is at times, they come from a list, with a length and a rounded age.
    ///
    /// # Errors
    /// See [`Trouble`]. A channel without long videos has none, which is no error.
    pub fn new_videos(&self, channel: &ChannelId) -> Result<Vec<Card>, Trouble> {
        match self.feed(channel) {
            Ok(cards) => return Ok(cards),
            Err(Trouble::Offline) => return Err(Trouble::Offline),
            // The server is down for a while, and the next channel would run into it again.
            Err(Trouble::NotAnswering) => drop(self.shared.queue.down(Kind::Feed)),
            Err(trouble) => tracing::info!(%trouble, "no feed, asking for the list"),
        }
        self.newest_in_list(channel)
    }

    /// The same from the list alone, for whoever knows that the feeds are down.
    ///
    /// # Errors
    /// See [`Trouble`]. A channel without long videos has none, which is no error.
    pub fn newest_in_list(&self, channel: &ChannelId) -> Result<Vec<Card>, Trouble> {
        none_when_missing(self.uploads(channel, "UULF").map(|listed| listed.cards))
    }

    /// The streams of a channel that are over. What runs now or comes later is left out.
    ///
    /// # Errors
    /// See [`Trouble`].
    pub fn finished_streams(&self, channel: &ChannelId) -> Result<Vec<Card>, Trouble> {
        let mut cards =
            none_when_missing(self.uploads(channel, "UULV").map(|listed| listed.cards))?;
        cards.retain(|card| card.playable != Playable::No);
        for card in &mut cards {
            card.video.was_live = true;
        }
        Ok(cards)
    }

    /// The same from the feed alone, for whoever asks many channels. One request, whatever happens.
    ///
    /// # Errors
    /// [`Trouble::NotFound`] when the channel has no such feed: it is gone, or has no long videos.
    /// [`Trouble::NotAnswering`] when the server is down, which says nothing about the rest of YouTube.
    pub fn feed(&self, channel: &ChannelId) -> Result<Vec<Card>, Trouble> {
        self.feed_of(channel, "UULF", Entry::card)
    }

    /// The last 15 streams of a channel, also those that run now or are still to come.
    ///
    /// # Errors
    /// As for [`YouTube::feed`]. A channel that never streamed has no such feed.
    pub fn stream_feed(&self, channel: &ChannelId) -> Result<Vec<Signal>, Trouble> {
        self.feed_of(channel, "UULV", Entry::signal)
    }

    fn feed_of<T>(
        &self,
        channel: &ChannelId,
        prefix: &str,
        as_what: impl Fn(Entry) -> Option<T>,
    ) -> Result<Vec<T>, Trouble> {
        let list = channel.as_str().trim_start_matches("UC");
        let url = format!("https://www.youtube.com/feeds/videos.xml?playlist_id={prefix}{list}");
        let answer = self.fetch(Kind::Feed, Request::get(url))?;
        match answer.status {
            200 => read(&answer.body, as_what).ok_or_else(|| changed("feed", "no entries")),
            404 => Err(Trouble::NotFound),
            status => Err(changed("feed", &format!("status {status}"))),
        }
    }
}

fn none_when_missing(cards: Result<Vec<Card>, Trouble>) -> Result<Vec<Card>, Trouble> {
    match cards {
        Err(Trouble::NotFound) => Ok(Vec::new()),
        other => other,
    }
}

/// A stream as the feed of its channel names it. The feed does not say whether it is over, so this only tells that
/// something is new or has changed. The list of the channel says what it is.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Signal {
    pub id: VideoId,
    /// When its recording came out. Before that, when it began or was announced.
    pub published: Timestamp,
    /// The last change of its entry.
    pub updated: Timestamp,
}

#[derive(Default)]
struct Entry {
    id: String,
    title: String,
    channel: String,
    name: String,
    published: String,
    updated: String,
}

impl Entry {
    fn signal(self) -> Option<Signal> {
        let published = self.published.parse().ok()?;
        Some(Signal {
            id: VideoId::new(self.id).ok()?,
            published,
            updated: self.updated.parse().unwrap_or(published),
        })
    }

    fn card(self) -> Option<Card> {
        let published: Timestamp = self.published.parse().ok()?;
        Some(Card {
            video: Video {
                id: VideoId::new(self.id).ok()?,
                title: self.title,
                channel: Channel {
                    id: ChannelId::new(self.channel).ok()?,
                    name: self.name,
                },
                seconds: None,
                published: Some(published),
                was_live: false,
            },
            playable: Playable::Unknown,
            came_out: Some(CameOut::exactly(published)),
        })
    }
}

/// Nothing when this is no feed. A feed without entries is a channel without videos.
fn read<T>(body: &[u8], as_what: impl Fn(Entry) -> Option<T>) -> Option<Vec<T>> {
    let text = std::str::from_utf8(body).ok()?;
    let mut xml = Xml::from_str(text);
    let (mut path, mut all, mut seen) = (Vec::<String>::new(), Vec::new(), 0_usize);
    let (mut entry, mut is_feed) = (None::<Entry>, false);
    loop {
        match xml.read_event().ok()? {
            Event::Start(tag) => {
                let name = tag.local_name().as_ref().to_owned();
                is_feed |= name == "feed";
                if name == "entry" {
                    entry = Some(Entry::default());
                    seen += 1;
                }
                path.push(name);
            }
            Event::End(_) => {
                if path.pop().as_deref() == Some("entry") {
                    all.extend(entry.take().and_then(&as_what));
                }
            }
            Event::Text(words) => add(entry.as_mut(), &path, &words.xml10_content()),
            Event::CData(words) => add(entry.as_mut(), &path, &words.xml10_content()),
            Event::GeneralRef(sign) => {
                let sign = sign.xml10_content();
                let known = quick_xml::escape::unescape(&format!("&{sign};"))
                    .ok()?
                    .into_owned();
                add(entry.as_mut(), &path, &known);
            }
            Event::Eof => break,
            _ => {}
        }
    }
    (is_feed && all.len() * 2 >= seen).then_some(all)
}

/// The parts of a text come one after the other, cut at every `&amp;`.
fn add(entry: Option<&mut Entry>, path: &[String], words: &str) {
    let Some(entry) = entry else { return };
    let inside = path
        .iter()
        .rposition(|name| name == "entry")
        .map_or(&[][..], |at| &path[at + 1..]);
    let field = match inside {
        [name] if name == "videoId" => &mut entry.id,
        [name] if name == "channelId" => &mut entry.channel,
        [name] if name == "title" => &mut entry.title,
        [name] if name == "published" => &mut entry.published,
        [name] if name == "updated" => &mut entry.updated,
        [author, name] if author == "author" && name == "name" => &mut entry.name,
        _ => return,
    };
    field.push_str(words);
}
