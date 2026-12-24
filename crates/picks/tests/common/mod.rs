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
use trochlea_picks::{NewPage, Night, Past, Reads, Watched};
use trochlea_youtube::{Answer, Clock, HandClock, Net, NetTrouble, Request, YouTube};

pub const CHANNELS: usize = 1200;
const SUBJECTS: usize = 12;
/// These stand beside every video, whatever its subject.
pub const EVERYWHERE: std::ops::Range<usize> = 0..2;
/// What the neutral searches find.
const NEUTRAL: usize = 1190;

/// The numbers of streams begin here.
pub const STREAMS_FROM: usize = 50_000;
/// One that never ends. It began on the 10th of December.
const NEVER_ENDS: usize = STREAMS_FROM + 900;
/// These channels stream for the first time on the 18th of December.
pub const LATE_STARTERS: std::ops::Range<usize> = 1000..1014;

/// Every fifth channel is over with one stream every three days, and some of these have one that never ends.
pub fn streams(channel: usize) -> bool {
    channel.is_multiple_of(5) && channel < LATE_STARTERS.start || LATE_STARTERS.contains(&channel)
}

/// Where a stream stands, each with the time that the feed gives it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stream {
    Coming(Timestamp),
    Running(Timestamp),
    Over(Timestamp),
}

impl Stream {
    const fn at(self) -> Timestamp {
        match self {
            Self::Coming(at) | Self::Running(at) | Self::Over(at) => at,
        }
    }
}

/// Every stream runs for three hours. Every second channel announces it 30 hours before it is over.
pub fn stream(channel: usize, n: usize, now: Timestamp) -> Option<Stream> {
    if n == NEVER_ENDS {
        let began: Timestamp = "2026-12-10T00:00:00Z".parse().unwrap();
        return (channel.is_multiple_of(25) && now >= began).then_some(Stream::Running(began));
    }
    let over = published(channel, n);
    let first: Timestamp = "2026-12-18T00:00:00Z".parse().unwrap();
    if !streams(channel) || LATE_STARTERS.contains(&channel) && over < first {
        return None;
    }
    let hours = SignedDuration::from_hours;
    match (over <= now, over - hours(3) <= now, over - hours(30) <= now) {
        (true, ..) => Some(Stream::Over(over)),
        (_, true, _) => Some(Stream::Running(over - hours(3))),
        (.., true) if channel.is_multiple_of(2) => Some(Stream::Coming(over - hours(30))),
        _ => None,
    }
}

/// All streams of a channel that YouTube shows now, the newest first.
pub fn streams_of(channel: usize, now: Timestamp) -> Vec<(usize, Stream)> {
    let numbers = (STREAMS_FROM..STREAMS_FROM + 60).chain([NEVER_ENDS]);
    let mut all: Vec<_> = numbers
        .filter_map(|n| Some((n, stream(channel, n, now)?)))
        .collect();
    all.sort_by_key(|(_, stream)| std::cmp::Reverse(stream.at()));
    all
}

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

/// How many minutes the gaps of a night take. The answers come on top: about 0.2 s for a feed, and 0.5 s for others.
pub fn minutes(clock: &HandClock, now: &ZonedDateTime) -> i64 {
    Clock::now(clock).duration_since(now.timestamp()).as_mins()
}

/// Streams have tests of their own.
pub fn is_stream(id: &VideoId) -> bool {
    parts(id.as_str()).1 >= STREAMS_FROM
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
    // Streams of different channels are over on different days.
    let (n, days, later) = if n >= STREAMS_FROM {
        (n - STREAMS_FROM, 3, channel % 3)
    } else {
        (n, 1 + channel % 5, 0)
    };
    let days = n * days + later;
    let minutes = i64::try_from(days * 24 * 60 + channel * 37 % 1440).unwrap();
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
    signals: AtomicU32,
}

impl Counts {
    pub fn all(&self) -> u32 {
        self.all.load(Ordering::Relaxed)
    }

    /// Feeds of long videos.
    pub fn feeds(&self) -> u32 {
        self.feeds.load(Ordering::Relaxed)
    }

    /// Feeds of streams.
    pub fn signals(&self) -> u32 {
        self.signals.load(Ordering::Relaxed)
    }

    /// What counts for the limit of 149.
    pub fn others(&self) -> u32 {
        self.all() - self.feeds() - self.signals()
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
            let now = self.clock.now();
            let cards: Vec<Value> = match list.get(..6) {
                Some("VLUULV") => {
                    let of = list_owner(&list);
                    let streams = streams_of(of, now).into_iter();
                    streams
                        .map(|(n, stream)| self.stream_card(of, n, stream))
                        .collect()
                }
                Some("VLUULF") => {
                    let of = list_owner(&list);
                    self.uploads(of).map(|n| self.aged_card(of, n)).collect()
                }
                _ => Vec::new(),
            };
            if !cards.is_empty() {
                return (200, json!(cards).to_string());
            }
            return (
                200,
                json!({ "alerts": [{ "alertRenderer": { "type": "ERROR" } }] }).to_string(),
            );
        }
        if let Some(list) = url.split("playlist_id=").nth(1) {
            let of = list_owner(&format!("VL{list}"));
            let signal = list.starts_with("UULV");
            let count = if signal {
                &self.asked.signals
            } else {
                &self.asked.feeds
            };
            let before = count.fetch_add(1, Ordering::Relaxed);
            match self.goes {
                Goes::FeedsDown => return (503, String::new()),
                Goes::FeedsDownAfter(at) if before >= at => return (503, String::new()),
                Goes::SomeFeedsFail if of % 10 == 3 => return (503, String::new()),
                Goes::FeedsMoved => return (404, String::new()),
                // A channel that never streamed has no such feed, or an empty one.
                _ if signal && streams_of(of, self.clock.now()).is_empty() && of % 2 == 1 => {
                    return (404, String::new());
                }
                _ if signal => return (200, self.feed_of_streams(of)),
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
        (200, page(id, self.clock.now()))
    }

    /// The numbers of the last fifteen videos of a channel, the newest first.
    fn uploads(&self, channel: usize) -> impl Iterator<Item = usize> {
        let count = (0..200)
            .take_while(|n| published(channel, *n) <= self.clock.now())
            .count();
        (count.saturating_sub(15)..count).rev()
    }

    /// How a list says how long ago something was, in whole hours or days.
    fn age(&self, at: Timestamp) -> String {
        let hours = self.clock.now().duration_since(at).as_hours();
        if hours < 24 {
            format!("{hours} hours ago")
        } else {
            format!("{} days ago", hours / 24)
        }
    }

    /// A card as in a list, with an age.
    fn aged_card(&self, channel: usize, n: usize) -> Value {
        let age = self.age(published(channel, n));
        said_card(&video(channel, n), "20:00", &["9K views", &age])
    }

    fn stream_card(&self, channel: usize, n: usize, stream: Stream) -> Value {
        let id = video(channel, n);
        match stream {
            Stream::Coming(_) => said_card(
                &id,
                "Upcoming",
                &["5 waiting", "Scheduled for 12/28/26, 3:00 AM"],
            ),
            Stream::Running(_) => said_card(&id, "LIVE", &["100 watching"]),
            Stream::Over(at) => said_card(
                &id,
                "1:20:00",
                &["9K views", &format!("Streamed {}", self.age(at))],
            ),
        }
    }

    fn feed(&self, of: usize) -> String {
        feed(of, self.uploads(of).map(|n| (n, published(of, n))))
    }

    /// It names what runs and what is still to come just like what is over.
    fn feed_of_streams(&self, of: usize) -> String {
        let streams = streams_of(of, self.clock.now()).into_iter().take(15);
        feed(of, streams.map(|(n, stream)| (n, stream.at())))
    }
}

/// The card of a video with this on its picture, and these words in its last row.
fn said_card(id: &VideoId, mark: &str, about: &[&str]) -> Value {
    let mut card = card(id.as_str());
    let words: Vec<Value> = about
        .iter()
        .map(|word| json!({ "text": { "content": word } }))
        .collect();
    let lockup = &mut card["lockupViewModel"];
    lockup["contentImage"]["thumbnailViewModel"]["thumbnailBadgeViewModel"]["text"] = json!(mark);
    lockup["metadata"]["lockupMetadataViewModel"]["metadata"]["contentMetadataViewModel"]["metadataRows"]
        [1] = json!({ "metadataParts": words });
    card
}

fn feed(of: usize, entries: impl Iterator<Item = (usize, Timestamp)>) -> String {
    let channel = channel(of);
    let entries: String = entries
        .map(|(n, at)| {
            let id = video(of, n);
            format!(
                "<entry><yt:videoId>{id}</yt:videoId><yt:channelId>{}</yt:channelId><title>{}</title><author><name>{}</name></author><published>{at}</published></entry>",
                channel.id.as_str(),
                title(id.as_str()),
                channel.name,
                id = id.as_str(),
            )
        })
        .collect();
    format!("<feed xmlns:yt=\"y\">{entries}</feed>")
}

/// Whose list this is, from `VLUULF` or `VLUULV` and the rest of the channel's id.
fn list_owner(list: &str) -> usize {
    number(&ChannelId::new(format!("UC{}", &list[6..])).unwrap())
}

fn page(id: &str, now: Timestamp) -> String {
    let (of, n) = parts(id);
    let channel = channel(of);
    let stream = if n >= STREAMS_FROM {
        stream(of, n, now)
    } else {
        None
    };
    let running = special(id) == Special::Live || matches!(stream, Some(Stream::Running(_)));
    let coming = matches!(stream, Some(Stream::Coming(_)));
    let details = json!({
        "videoId": id, "title": title(id), "lengthSeconds": if running || coming { "0".to_owned() } else { seconds(id).to_string() }, "channelId": channel.id.as_str(),
        "author": channel.name, "isLiveContent": special(id) == Special::Streamed, "isLive": running, "isUpcoming": coming,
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
            [12, 24, 37, 49, 61, 74, 86, 95],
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
        before: NewPage::default(),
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
