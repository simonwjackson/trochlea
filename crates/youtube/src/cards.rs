//! One video as a list shows it, from the two kinds of card that YouTube uses.

use jiff::{SignedDuration, Timestamp};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use trochlea_core::{Channel, ChannelId, Playable, Trouble, Video, VideoId};

use crate::{
    json::{each, first, holds, text},
    youtube::changed,
};

/// A video in a list.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Card {
    pub video: Video,
    /// What the card already says. `Unknown` for an ordinary video: only its page knows.
    pub playable: Playable,
    /// Missing when the card has no age, as for what runs live.
    pub came_out: Option<CameOut>,
}

/// Between which moments a video came out. Cards say "2 weeks ago", which is a week long. A feed knows the
/// second, and then both are the same.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CameOut {
    pub earliest: Timestamp,
    pub latest: Timestamp,
}

impl CameOut {
    #[must_use]
    pub const fn exactly(at: Timestamp) -> Self {
        Self {
            earliest: at,
            latest: at,
        }
    }
}

/// A page of a list. No cards means that YouTube said there are none.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Listed {
    pub cards: Vec<Card>,
    pub next: Option<Next>,
}

/// Where the list goes on. It fits only the list it came from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Next {
    pub(crate) token: String,
    /// The next pages of a channel do not repeat whose they are.
    pub(crate) channel: Option<Channel>,
}

const OLD_CARDS: [&str; 4] = [
    "videoRenderer",
    "compactVideoRenderer",
    "gridVideoRenderer",
    "playlistVideoRenderer",
];
const NEW_CARD: &str = "lockupViewModel";

/// How the cards of an answer are read.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Reader<'a> {
    /// The name of the request, for [`Trouble::Changed`].
    pub request: &'a str,
    pub now: Timestamp,
    /// Whose page it is. Cards on a channel's page do not name the channel.
    pub home: Option<&'a Channel>,
}

impl Reader<'_> {
    /// All cards of a list, and where it goes on.
    ///
    /// A single card that cannot be read is left out. When most cannot, or when no card has a length,
    /// YouTube changed them, and that must not look like a day without videos.
    pub fn list(self, node: &Value) -> Result<Listed, Trouble> {
        let (mut cards, mut seen) = (Vec::new(), 0_usize);
        let names = [
            OLD_CARDS[0],
            OLD_CARDS[1],
            OLD_CARDS[2],
            OLD_CARDS[3],
            NEW_CARD,
        ];
        each(node, &names, &["reelShelfRenderer"], &mut |name, card| {
            if name == NEW_CARD && !is_video(card) {
                return;
            }
            seen += 1;
            cards.extend(if name == NEW_CARD {
                self.new_card(card)
            } else {
                self.old_card(card)
            });
        });
        if cards.len() * 2 < seen {
            return Err(changed(
                self.request,
                &format!("{} of {seen} cards understood", cards.len()),
            ));
        }
        let says_something =
            |card: &Card| card.video.seconds.is_some() || card.playable == Playable::No;
        if cards.len() >= 5 && !cards.iter().any(says_something) {
            return Err(changed(self.request, "no card has a length"));
        }
        let next = next_token(node).map(|token| Next {
            token,
            channel: self.home.cloned(),
        });
        Ok(Listed { cards, next })
    }

    fn new_card(self, card: &Value) -> Option<Card> {
        let id = VideoId::new(card.get("contentId")?.as_str()?).ok()?;
        let about = first(card.get("metadata")?, "lockupMetadataViewModel")?;
        let title = text(about.get("title")?)?;

        let mut marks = Vec::new();
        each(
            card.get("contentImage").unwrap_or(&Value::Null),
            &["thumbnailBadgeViewModel"],
            &[],
            &mut |_, badge| {
                marks.extend(badge.get("text").and_then(Value::as_str));
            },
        );
        let mut badges = Vec::new();
        each(card, &["badgeViewModel"], &[], &mut |_, badge| {
            badges.extend(badge.get("badgeText").and_then(Value::as_str));
        });

        // The rows differ from page to page, so their place says nothing. The last one with text has the age.
        let mut rows: Vec<Vec<String>> = Vec::new();
        each(about, &["metadataParts"], &[], &mut |_, parts| {
            let parts = parts.as_array().map(Vec::as_slice).unwrap_or_default();
            let texts: Vec<_> = parts
                .iter()
                .filter_map(|part| text(part.get("text")?))
                .collect();
            if !texts.is_empty() {
                rows.push(texts);
            }
        });
        let last = rows.pop().unwrap_or_default();
        let channel = match self.home {
            Some(home) => home.clone(),
            None => Channel {
                id: about
                    .get("image")
                    .and_then(channel_id)
                    .or_else(|| channel_id(about))?,
                name: rows.first().unwrap_or(&last).first()?.clone(),
            },
        };
        let marks: Vec<&str> = marks
            .into_iter()
            .chain(last.iter().map(String::as_str))
            .collect();
        Some(self.card(id, title, channel, &marks, &badges))
    }

    fn old_card(self, card: &Value) -> Option<Card> {
        let id = VideoId::new(card.get("videoId")?.as_str()?).ok()?;
        let title = text(card.get("title")?)?;
        let owner = ["ownerText", "longBylineText", "shortBylineText"]
            .iter()
            .find_map(|name| card.get(name));
        let channel = match owner.and_then(|owner| {
            Some(Channel {
                id: channel_id(owner)?,
                name: text(owner)?,
            })
        }) {
            Some(channel) => channel,
            None => self.home?.clone(),
        };
        let texts: Vec<String> = ["lengthText", "publishedTimeText", "viewCountText"]
            .iter()
            .filter_map(|name| text(card.get(name)?))
            .collect();
        // Smaller cards have their length only on the picture.
        let on_picture = first(card, "thumbnailOverlayTimeStatusRenderer")
            .and_then(|mark| text(mark.get("text")?));
        let mut marks: Vec<&str> = texts
            .iter()
            .chain(&on_picture)
            .map(String::as_str)
            .collect();
        if card.get("upcomingEventData").is_some() {
            marks.push("Upcoming");
        }
        let mut badges = Vec::new();
        each(
            card.get("badges").unwrap_or(&Value::Null),
            &["label"],
            &[],
            &mut |_, label| badges.extend(label.as_str()),
        );
        if badges.contains(&"LIVE") {
            marks.push("LIVE");
        }
        Some(self.card(id, title, channel, &marks, &badges))
    }

    /// `marks` are the short texts on a card, in any order: length, state, views and age.
    fn card(
        self,
        id: VideoId,
        title: String,
        channel: Channel,
        marks: &[&str],
        badges: &[&str],
    ) -> Card {
        let now_or_later = |mark: &&str| {
            matches!(*mark, "LIVE" | "Upcoming")
                || mark.ends_with(" watching")
                || mark.ends_with(" waiting")
                || mark.starts_with("Scheduled")
        };
        let playable = if marks.iter().any(now_or_later) {
            Playable::No
        } else if badges.iter().any(|badge| badge.starts_with("Members")) {
            Playable::OnlyInBrowser
        } else {
            Playable::Unknown
        };
        Card {
            video: Video {
                id,
                title,
                channel,
                seconds: marks.iter().find_map(|mark| length(mark)),
                published: None,
                was_live: marks.iter().any(|mark| mark.starts_with("Streamed")),
            },
            playable,
            came_out: marks.iter().find_map(|mark| came_out(mark, self.now)),
        }
    }
}

/// Playlists and podcasts use the same card.
fn is_video(card: &Value) -> bool {
    card.get("contentType")
        .and_then(Value::as_str)
        .is_none_or(|kind| kind == "LOCKUP_CONTENT_TYPE_VIDEO")
}

/// The first channel that something links to.
pub(crate) fn channel_id(node: &Value) -> Option<ChannelId> {
    let mut found = None;
    each(node, &["browseId"], &[], &mut |_, id| {
        if found.is_none() {
            found = id.as_str().and_then(|id| ChannelId::new(id).ok());
        }
    });
    found
}

/// The mark of the next page is the last item of the list that holds the cards. Sort buttons and the
/// "About" panel of a channel hold marks that look the same and lead elsewhere.
fn next_token(node: &Value) -> Option<String> {
    let holds_cards =
        |item: &Value| holds(item, NEW_CARD) || OLD_CARDS.iter().any(|name| holds(item, name));
    match node {
        Value::Array(items) => {
            let mark = items.last().and_then(|last| {
                last.get("continuationItemRenderer")
                    .or_else(|| last.get("continuationItemViewModel"))
            });
            match mark {
                Some(mark) if items.iter().any(holds_cards) => first(mark, "token")
                    .and_then(Value::as_str)
                    .map(str::to_owned),
                _ => items.iter().find_map(next_token),
            }
        }
        Value::Object(fields) => fields.values().find_map(next_token),
        _ => None,
    }
}

/// "12:44" or "1:02:03".
pub(crate) fn length(text: &str) -> Option<u32> {
    let parts: Vec<&str> = text.split(':').collect();
    if !(2..=3).contains(&parts.len()) {
        return None;
    }
    parts.iter().try_fold(0_u32, |all, part| {
        let short = (1..=2).contains(&part.len()) && part.bytes().all(|b| b.is_ascii_digit());
        short
            .then(|| part.parse::<u32>().ok())
            .flatten()
            .map(|part| all * 60 + part)
    })
}

/// "2 weeks ago", "2w ago" or "Streamed 3 days ago": at least two weeks, and less than three.
fn came_out(mark: &str, now: Timestamp) -> Option<CameOut> {
    const HOUR: i64 = 3600;
    const DAY: i64 = 24 * HOUR;
    let age = mark.strip_suffix(" ago")?;
    let start = age.find(|c: char| c.is_ascii_digit())?;
    let digits = age[start..]
        .chars()
        .take_while(char::is_ascii_digit)
        .count();
    let count: i64 = age[start..start + digits].parse().ok()?;
    // The length of one unit at least and at most, because months and years differ.
    let (short, long) = match age[start + digits..].trim().trim_end_matches('s') {
        "" | "sec" | "second" => (1, 1),
        "m" | "min" | "minute" => (60, 60),
        "h" | "hr" | "hour" => (HOUR, HOUR),
        "d" | "day" => (DAY, DAY),
        "w" | "wk" | "week" => (7 * DAY, 7 * DAY),
        "mo" | "month" => (28 * DAY, 31 * DAY),
        "y" | "yr" | "year" => (365 * DAY, 366 * DAY),
        _ => return None,
    };
    let before = |seconds: i64| now.checked_sub(SignedDuration::from_secs(seconds)).ok();
    Some(CameOut {
        earliest: before((count + 1).checked_mul(long)?)?,
        latest: before(count.checked_mul(short)?)?,
    })
}

#[cfg(test)]
#[path = "cards_tests.rs"]
mod tests;
