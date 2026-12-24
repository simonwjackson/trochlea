//! An invented YouTube with 1,200 channels, and an invented person.
//!
//! The network answers in the shapes of `tests/material`, worked out from the ids alone, so every run is the same.
//! What goes wrong, and when, is a setting.
#![allow(dead_code, clippy::unwrap_used)] // Each test file uses a part of it.

use std::{
    collections::BTreeSet,
    path::Path,
    sync::{
        Arc,
        atomic::{AtomicU32, Ordering},
    },
};

use jiff::{SignedDuration, Timestamp, ZonedDateTime, civil::date, tz};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use trochlea_core::{Channel, ChannelId, Day, Trouble, VideoId};
use trochlea_picks::{Night, Past, Reads, Watched};
use trochlea_youtube::{Answer, Clock, HandClock, Net, NetTrouble, Request, YouTube};

pub const CHANNELS: usize = 1200;
const SUBJECTS: usize = 12;
/// These stand beside every video, whatever its subject.
pub const EVERYWHERE: std::ops::Range<usize> = 0..2;
/// What the neutral searches find.
const NEUTRAL: usize = 1190;

/// The numbers of streams begin here. Every fourth channel ends one every three days.
pub const STREAMS_FROM: usize = 50_000;

fn chance(parts: &[&str], below: usize) -> usize {
    let hash = Sha256::digest(parts.join("/").as_bytes());
    usize::from(u16::from_be_bytes([hash[0], hash[1]])) % below
}

pub fn channel(n: usize) -> Channel {
    Channel {
        id: ChannelId::new(format!("UCinvented{n:014}")).unwrap(),
        name: format!("Channel {n}"),
    }
}

pub fn number(id: &ChannelId) -> usize {
    id.as_str()[10..].parse().unwrap()
}

pub fn video(channel: usize, n: usize) -> VideoId {
    VideoId::new(format!("v{channel:04}x{n:05}")).unwrap()
}

/// The channel and the number of a video.
pub fn parts(id: &str) -> (usize, usize) {
    (id[1..5].parse().unwrap(), id[6..11].parse().unwrap())
}

/// What is special about a video.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Special {
    Nothing,
    Live,
    Streamed,
    Short,
    Foreign,
    /// Its card says nothing. Only its page does.
    AgeRestricted,
    Gone,
}

pub fn special(id: &str) -> Special {
    if parts(id).1 >= STREAMS_FROM {
        return Special::Streamed;
    }
    match chance(&["special", id], 40) {
        0 => Special::Live,
        1 => Special::Streamed,
        2 | 3 => Special::Short,
        4 | 5 => Special::Foreign,
        6 | 7 => Special::AgeRestricted,
        8 | 9 => Special::Gone,
        _ => Special::Nothing,
    }
}

fn title(id: &str) -> String {
    if special(id) == Special::Foreign {
        format!("Как починить часы {id}")
    } else {
        format!("How to repair {id}")
    }
}

fn seconds(id: &str) -> usize {
    if special(id) == Special::Short {
        120
    } else {
        200 + chance(&["length", id], 3000)
    }
}

/// When a stream was over, or a video came out. Every channel has its own rhythm, from one video a day to one in five
/// days.
pub fn published(channel: usize, n: usize) -> Timestamp {
    let first: Timestamp = "2026-10-01T00:00:00Z".parse().unwrap();
    let (n, days) = if n >= STREAMS_FROM {
        (n - STREAMS_FROM, 3)
    } else {
        (n, 1 + channel % 5)
    };
    let every = i64::try_from(days).unwrap() * 24 * 60;
    let minutes = i64::try_from(n).unwrap() * every + i64::try_from(channel * 37 % 1440).unwrap();
    first
        .checked_add(SignedDuration::from_mins(minutes))
        .unwrap()
}

fn card(id: &str) -> Value {
    let (channel_number, _) = parts(id);
    let channel = channel(channel_number);
    let clock = format!("{}:{:02}", seconds(id) / 60, seconds(id) % 60);
    let (mark, about) = match special(id) {
        Special::Live => ("LIVE", vec!["100 watching"]),
        Special::Streamed => (clock.as_str(), vec!["14K", "Streamed 3d ago"]),
        _ => (clock.as_str(), vec!["14K", "2w ago"]),
    };
    let texts = |texts: Vec<&str>| json!({ "metadataParts": texts.iter().map(|text| json!({ "text": { "content": text } })).collect::<Vec<_>>() });
    json!({ "lockupViewModel": {
        "contentId": id,
        "contentType": "LOCKUP_CONTENT_TYPE_VIDEO",
        "contentImage": { "thumbnailViewModel": { "thumbnailBadgeViewModel": { "text": mark } } },
        "metadata": { "lockupMetadataViewModel": {
            "title": { "content": title(id) },
            "image": { "browseEndpoint": { "browseId": channel.id.as_str() } },
            "metadata": { "contentMetadataViewModel": { "metadataRows": [texts(vec![&channel.name]), texts(about)] } },
        } },
    } })
}

/// Fifteen of the same subject, three from anywhere, and one of each channel that stands beside everything.
fn beside(id: &str) -> Vec<String> {
    let subject = parts(id).0 % SUBJECTS;
    let pick = |k: usize| {
        let k = k.to_string();
        let channel = match k.parse::<usize>().unwrap() {
            0..15 => subject + SUBJECTS * chance(&["same", id, &k], CHANNELS / SUBJECTS / 3),
            15..18 => chance(&["any", id, &k], CHANNELS),
            k => EVERYWHERE.start + k - 18,
        };
        video(channel, chance(&["which", id, &k], 60))
            .as_str()
            .to_owned()
    };
    let found: BTreeSet<String> = (0..20).map(pick).collect();
    found.into_iter().collect()
}

/// When the network gives out.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Goes {
    #[default]
    Well,
    /// Off after so many requests.
    OfflineAfter(u32),
    /// Refuses everything after so many requests.
    RefusedAfter(u32),
    /// Related videos come in a form that nobody knows.
    Changed,
    /// The feed server is down, and the lists answer.
    FeedsDown,
    /// The same, from the so many-th feed on.
    FeedsDownAfter(u32),
    /// Every tenth channel gets no answer from the feed server.
    SomeFeedsFail,
    /// YouTube gave the feeds another address.
    FeedsMoved,
}

/// What the network was asked.
#[derive(Debug, Default)]
pub struct Counts {
    all: AtomicU32,
    feeds: AtomicU32,
}

impl Counts {
    pub fn all(&self) -> u32 {
        self.all.load(Ordering::Relaxed)
    }

    pub fn feeds(&self) -> u32 {
        self.feeds.load(Ordering::Relaxed)
    }

    pub fn others(&self) -> u32 {
        self.all() - self.feeds()
    }
}

#[derive(Debug)]
pub struct Invented {
    pub clock: Arc<HandClock>,
    pub goes: Goes,
    pub asked: Arc<Counts>,
}

impl Invented {
    fn answer(&self, request: &Request) -> (u16, String) {
        let body: Value = request
            .body
            .as_deref()
            .and_then(|body| serde_json::from_str(body).ok())
            .unwrap_or_default();
        let word = |name: &str| {
            body.get(name)
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned()
        };
        let url = request.url.as_str();
        if url.ends_with("/sw.js_data") {
            return (200, ")]}'\n[\"2.20261222.00.00\"]".to_owned());
        }
        if url.contains("/v1/next") {
            if self.goes == Goes::Changed {
                return (200, json!({ "contents": { "twoColumnWatchNextResults": { "secondaryResults": [{ "newCard": {} }] } } }).to_string());
            }
            let cards: Vec<Value> = beside(&word("videoId")).iter().map(|id| card(id)).collect();
            return (200, json!({ "contents": { "twoColumnWatchNextResults": { "secondaryResults": cards } } }).to_string());
        }
        if url.contains("/v1/search") {
            let found = video(NEUTRAL + chance(&[&word("query")], 10), 1);
            return (200, json!([card(found.as_str())]).to_string());
        }
        if url.contains("/v1/browse") {
            // The list of a channel's streams, or of its uploads when the feeds are down.
            let list = word("browseId");
            let numbers: Vec<usize> = match list.get(..6) {
                Some("VLUULV") => self.streams(list_owner(&list)).collect(),
                Some("VLUULF") => self.uploads(list_owner(&list)).collect(),
                _ => Vec::new(),
            };
            if !numbers.is_empty() {
                let channel = list_owner(&list);
                let cards: Vec<Value> = numbers
                    .into_iter()
                    .map(|n| self.aged_card(channel, n))
                    .collect();
                return (200, json!(cards).to_string());
            }
            return (
                200,
                json!({ "alerts": [{ "alertRenderer": { "type": "ERROR" } }] }).to_string(),
            );
        }
        if let Some(list) = url.split("playlist_id=UULF").nth(1) {
            let of = number(&ChannelId::new(format!("UC{list}")).unwrap());
            let before = self.asked.feeds.fetch_add(1, Ordering::Relaxed);
            match self.goes {
                Goes::FeedsDown => return (503, String::new()),
                Goes::FeedsDownAfter(at) if before >= at => return (503, String::new()),
                Goes::SomeFeedsFail if of % 10 == 3 => return (503, String::new()),
                Goes::FeedsMoved => return (404, String::new()),
                _ => return (200, self.feed(of)),
            }
        }
        let id = url
            .split("watch?v=")
            .nth(1)
            .unwrap()
            .split('&')
            .next()
            .unwrap();
        (200, page(id))
    }

    /// The numbers of the last fifteen videos of a channel, the newest first.
    fn uploads(&self, channel: usize) -> impl Iterator<Item = usize> {
        let count = (0..200)
            .take_while(|n| published(channel, *n) <= self.clock.now())
            .count();
        (count.saturating_sub(15)..count).rev()
    }

    fn streams(&self, channel: usize) -> impl Iterator<Item = usize> {
        let over =
            |n: &usize| channel.is_multiple_of(4) && published(channel, *n) <= self.clock.now();
        let count = (STREAMS_FROM..STREAMS_FROM + 100).take_while(over).count();
        (STREAMS_FROM..STREAMS_FROM + count).rev()
    }

    /// A card as in a list, with an age in whole hours or days.
    fn aged_card(&self, channel: usize, n: usize) -> Value {
        let mut card = card(video(channel, n).as_str());
        let hours = self
            .clock
            .now()
            .duration_since(published(channel, n))
            .as_hours();
        let age = if hours < 24 {
            format!("{hours} hours ago")
        } else {
            format!("{} days ago", hours / 24)
        };
        card["lockupViewModel"]["contentImage"]["thumbnailViewModel"]["thumbnailBadgeViewModel"]
            ["text"] = json!("20:00");
        card["lockupViewModel"]["metadata"]["lockupMetadataViewModel"]["metadata"]["contentMetadataViewModel"]
            ["metadataRows"][1] = json!({ "metadataParts": [{ "text": { "content": "9K views" } }, { "text": { "content": age } }] });
        card
    }

    fn feed(&self, n: usize) -> String {
        let of = channel(n);
        let entries: String = self
            .uploads(n)
            .map(|k| {
                let id = video(n, k);
                format!(
                    "<entry><yt:videoId>{id}</yt:videoId><yt:channelId>{}</yt:channelId><title>{}</title><author><name>{}</name></author><published>{}</published></entry>",
                    of.id.as_str(),
                    title(id.as_str()),
                    of.name,
                    published(n, k),
                    id = id.as_str(),
                )
            })
            .collect();
        format!("<feed xmlns:yt=\"y\">{entries}</feed>")
    }
}

/// Whose list this is, from `VLUULF` or `VLUULV` and the rest of the channel's id.
fn list_owner(list: &str) -> usize {
    number(&ChannelId::new(format!("UC{}", &list[6..])).unwrap())
}

fn page(id: &str) -> String {
    let (of, n) = parts(id);
    let channel = channel(of);
    let details = json!({
        "videoId": id, "title": title(id), "lengthSeconds": if special(id) == Special::Live { "0".to_owned() } else { seconds(id).to_string() }, "channelId": channel.id.as_str(),
        "author": channel.name, "isLiveContent": special(id) == Special::Streamed, "isLive": special(id) == Special::Live,
    });
    let when =
        json!({ "playerMicroformatRenderer": { "publishDate": published(of, n).to_string() } });
    let player = match special(id) {
        Special::Gone => {
            json!({ "playabilityStatus": { "status": "ERROR", "reason": "This video is unavailable" } })
        }
        Special::AgeRestricted => json!({
            "playabilityStatus": { "status": "LOGIN_REQUIRED", "reason": "Sign in to confirm your age" },
            "videoDetails": details, "microformat": when,
        }),
        _ => {
            json!({ "playabilityStatus": { "status": "OK" }, "videoDetails": details, "microformat": when })
        }
    };
    format!("<script>var ytInitialPlayerResponse = {player};</script>")
}

impl Net for Invented {
    fn send(&self, request: Request) -> Result<Answer, NetTrouble> {
        let asked = self.asked.all.fetch_add(1, Ordering::Relaxed);
        let (status, body) = match self.goes {
            Goes::OfflineAfter(at) if asked >= at => return Err(NetTrouble::Offline),
            Goes::RefusedAfter(at) if asked >= at => (429, String::new()),
            _ => self.answer(&request),
        };
        Ok(Answer {
            status,
            headers: Vec::new(),
            body: body.into_bytes(),
        })
    }
}

/// What he did, in memory.
#[derive(Clone, Debug, Default)]
pub struct Shelf {
    pub followed: Vec<Channel>,
    /// The latest first.
    pub watched: Vec<Watched>,
    pub swiped: BTreeSet<VideoId>,
    pub refused_videos: BTreeSet<VideoId>,
    pub refused_channels: BTreeSet<ChannelId>,
    pub endless: bool,
}

impl Shelf {
    /// Follows these channels, and watched these videos here, the latest first.
    pub fn of(
        followed: impl IntoIterator<Item = usize>,
        watched: impl IntoIterator<Item = (usize, usize)>,
    ) -> Self {
        let watched = watched.into_iter().map(|(of, n)| {
            let id = video(of, n);
            Watched {
                title: title(id.as_str()),
                id,
                channel: Some(channel(of)),
                here: true,
            }
        });
        Self {
            followed: followed.into_iter().map(channel).collect(),
            watched: watched.collect(),
            ..Self::default()
        }
    }

    /// Eight channels of three subjects, and twenty videos of nine channels.
    pub fn usual() -> Self {
        Self::of(
            [12, 24, 37, 49, 61, 74, 86, 98],
            (0..20).map(|n| ([12, 24, 37, 110, 122, 133, 145, 157, 170][n % 9], 20 + n)),
        )
    }
}

impl Past for Shelf {
    fn followed(&self) -> Result<Vec<Channel>, Trouble> {
        Ok(self.followed.clone())
    }

    fn watched(&self, at_most: u32) -> Result<Vec<Watched>, Trouble> {
        Ok(self
            .watched
            .iter()
            .take(at_most as usize)
            .cloned()
            .collect())
    }

    fn is_done_with(&self, video: &VideoId) -> Result<bool, Trouble> {
        Ok(self.swiped.contains(video) || self.watched.iter().any(|watched| watched.id == *video))
    }

    fn is_refused(&self, video: &VideoId, channel: &ChannelId) -> Result<bool, Trouble> {
        Ok(self.refused_videos.contains(video) || self.refused_channels.contains(channel))
    }

    fn is_endless(&self) -> Result<bool, Trouble> {
        Ok(self.endless)
    }
}

/// Four in the morning and ten minutes, in a fixed offset: a clean system may have no time zone data.
pub fn morning(day: i8) -> ZonedDateTime {
    at(day, 4)
}

pub fn at(day: i8, hour: i8) -> ZonedDateTime {
    date(2026, 12, day)
        .at(hour, 10, 0, 0)
        .to_zoned_datetime(tz::TimeZone::fixed(tz::offset(-7)))
        .unwrap()
}

pub fn night(now: ZonedDateTime) -> Night {
    Night {
        day: Day::at(&now),
        now,
        reads: Reads::of_language("en"),
    }
}

/// This invented YouTube at this moment, and the number of requests it got.
pub fn youtube(
    now: &ZonedDateTime,
    goes: Goes,
    folder: &Path,
) -> (YouTube, Arc<Counts>, Arc<HandClock>) {
    let clock = Arc::new(HandClock::at(now.timestamp()));
    let asked = Arc::<Counts>::default();
    let net = Invented {
        clock: clock.clone(),
        goes,
        asked: asked.clone(),
    };
    (
        YouTube::new(net, clock.clone(), &folder.join("visitor.json")),
        asked,
        clock,
    )
}
