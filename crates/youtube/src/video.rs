//! Everything about one video, from its watch page.

use jiff::Timestamp;
use serde_json::{Value, json};
use trochlea_core::{Channel, ChannelId, Playable, Trouble, Video, VideoId};

use crate::{
    cards::{Card, Reader, length},
    json::{each, first, text, value_after},
    net::Request,
    queue::Kind,
    youtube::{YouTube, changed},
};

const PLAYER: &str = "var ytInitialPlayerResponse = ";
const BESIDE: &str = "var ytInitialData = ";

/// What the watch page says about a video.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Known {
    /// With its length, and with the exact time when the page has it.
    pub video: Video,
    pub playable: Playable,
    pub chapters: Vec<Chapter>,
    /// The specification of the sheets with moments, as YouTube sent it. The part that shows moments reads it.
    pub moments: Option<String>,
    /// The captions that exist. Their addresses end after about 7 hours.
    pub captions: Vec<CaptionTrack>,
    pub related: Vec<Card>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Chapter {
    pub at_seconds: u32,
    pub title: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CaptionTrack {
    /// `en`, or `pt-BR`.
    pub language: String,
    /// "English (auto-generated)".
    pub name: String,
    pub by_machine: bool,
    pub address: String,
}

impl YouTube {
    /// Reads the watch page of a video.
    ///
    /// # Errors
    /// [`Trouble::NotFound`] when there is no such video, or not any more. A video that does not play here is no
    /// error: [`Known::playable`] says so. See [`Trouble`] for the others.
    pub fn video(&self, id: &VideoId) -> Result<Known, Trouble> {
        let mut page = Request::get(format!(
            "https://www.youtube.com/watch?v={}&hl=en",
            id.as_str()
        ));
        page.headers.push(("Accept-Language", "en".to_owned()));
        if let Some(visitor) = self.shared.memory.read(|kept| kept.visitor.clone()) {
            page.headers.push(("X-Goog-Visitor-Id", visitor));
        }
        let answer = self.fetch(Kind::Video, page)?;
        let html = String::from_utf8_lossy(&answer.body);
        self.keep_visitor(&html);
        let Some(player) = value_after(&html, PLAYER) else {
            tracing::warn!(
                status = answer.status,
                "no player answer in the watch page, asking for it alone"
            );
            return self.video_from_player(id);
        };
        let beside = value_after(&html, BESIDE).unwrap_or(Value::Null);
        self.read(id, &player, &beside, Kind::Video)
    }

    /// The same without the page: no chapters, no related videos, no time, and without the largest moments.
    fn video_from_player(&self, id: &VideoId) -> Result<Known, Trouble> {
        const AGENT: &str = "Mozilla/5.0 (Macintosh; Intel Mac OS X 15_7_3) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/26.0 Safari/605.1.15";
        let mut client = json!({
            "clientName": "VISIONOS", "clientVersion": "1.02", "deviceMake": "Apple", "deviceModel": "RealityDevice17,1",
            "osName": "visionOS", "osVersion": "26.5.23O471", "hl": "en", "gl": "US", "userAgent": AGENT,
        });
        let mut headers = vec![
            ("Origin", "https://www.youtube.com".to_owned()),
            ("X-YouTube-Client-Name", "101".to_owned()),
            ("X-YouTube-Client-Version", "1.02".to_owned()),
            ("User-Agent", AGENT.to_owned()),
        ];
        if let Some(visitor) = self.shared.memory.read(|kept| kept.visitor.clone()) {
            client["visitorData"] = json!(visitor);
            headers.push(("X-Goog-Visitor-Id", visitor));
        }
        let ask = json!({ "videoId": id.as_str(), "contentCheckOk": true, "racyCheckOk": true });
        let player = self.post(Kind::Player, "player", &client, headers, ask)?;
        self.read(id, &player, &Value::Null, Kind::Player)
    }

    fn read(
        &self,
        id: &VideoId,
        player: &Value,
        beside: &Value,
        kind: Kind,
    ) -> Result<Known, Trouble> {
        let playable = match state(player, kind) {
            State::Is(playable) => playable,
            State::Refused => return Err(self.refused(kind)),
            State::Gone => return Err(Trouble::NotFound),
            State::NotUnderstood => return Err(changed("video", "no state")),
        };
        let about = player
            .get("videoDetails")
            .ok_or_else(|| changed("video", "no details"))?;
        let word = |name: &str| about.get(name).and_then(Value::as_str);
        let (Some(title), Some(channel)) = (
            word("title"),
            word("channelId").and_then(|id| ChannelId::new(id).ok()),
        ) else {
            return Err(changed("video", "no title or channel"));
        };
        let seconds = word("lengthSeconds")
            .and_then(|text| text.parse().ok())
            .filter(|seconds| *seconds > 0);
        let video = Video {
            id: id.clone(),
            title: title.to_owned(),
            channel: Channel {
                id: channel,
                name: word("author").unwrap_or_default().to_owned(),
            },
            seconds,
            published: first(player, "publishDate")
                .and_then(Value::as_str)
                .and_then(|at| at.parse::<Timestamp>().ok()),
            was_live: about.get("isLiveContent") == Some(&Value::Bool(true))
                && playable != Playable::No,
        };
        let related = beside
            .pointer("/contents/twoColumnWatchNextResults/secondaryResults")
            .map(|beside| {
                Reader {
                    request: "video",
                    now: self.now(),
                    home: None,
                }
                .list(beside)
            })
            .transpose()
            // The video itself is what was asked for. It must not fail because of what stands beside it.
            .unwrap_or_default()
            .unwrap_or_default();
        Ok(Known {
            video,
            playable,
            chapters: chapters(beside),
            moments: player
                .pointer("/storyboards/playerStoryboardSpecRenderer/spec")
                .and_then(Value::as_str)
                .map(str::to_owned),
            captions: captions(player),
            related: related.cards,
        })
    }
}

enum State {
    Is(Playable),
    Refused,
    Gone,
    NotUnderstood,
}

/// "Age-restricted" and "refused" have the same status. Only the words, and the missing details, tell them apart.
fn state(player: &Value, kind: Kind) -> State {
    let status = player
        .pointer("/playabilityStatus/status")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let reason = player
        .pointer("/playabilityStatus/reason")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let details = player.get("videoDetails");
    let is = |name: &str| details.and_then(|details| details.get(name)) == Some(&Value::Bool(true));
    match status {
        "LOGIN_REQUIRED" if details.is_none() || reason.contains("not a bot") => State::Refused,
        "" => State::NotUnderstood,
        _ if details.is_none() => State::Gone,
        "OK" if is("isLive") || is("isUpcoming") => State::Is(Playable::No),
        "OK" => State::Is(Playable::Yes),
        "LOGIN_REQUIRED" | "AGE_CHECK_REQUIRED" | "CONTENT_CHECK_REQUIRED" => {
            State::Is(Playable::OnlyInBrowser)
        }
        "UNPLAYABLE" if reason.contains("members") || reason.contains("payment") => {
            State::Is(Playable::OnlyInBrowser)
        }
        // Asked alone, `player` says this about videos for children, which play on the page.
        "UNPLAYABLE" if kind == Kind::Player && reason == "This video is not available" => {
            State::Is(Playable::Unknown)
        }
        _ => State::Is(Playable::No),
    }
}

fn chapters(beside: &Value) -> Vec<Chapter> {
    let mut found: Vec<Chapter> = Vec::new();
    each(
        beside,
        &["macroMarkersListItemRenderer"],
        &[],
        &mut |_, item| {
            // YouTube's own chapters have their second only in words: "1:25".
            let at = item
                .pointer("/onTap/watchEndpoint/startTimeSeconds")
                .and_then(Value::as_u64);
            let at = at.and_then(|at| u32::try_from(at).ok());
            let at = at.or_else(|| length(&item.get("timeDescription").and_then(text)?));
            if let (Some(at_seconds), Some(title)) = (at, item.get("title").and_then(text)) {
                found.push(Chapter { at_seconds, title });
            }
        },
    );
    // The page holds a list of the creator and one of YouTube's own at times. Mixed they make no sense, and the
    // second begins at the start again.
    let second = found
        .windows(2)
        .position(|pair| pair[1].at_seconds <= pair[0].at_seconds);
    found.truncate(second.map_or(found.len(), |at| at + 1));
    found
}

fn captions(player: &Value) -> Vec<CaptionTrack> {
    let tracks = player
        .pointer("/captions/playerCaptionsTracklistRenderer/captionTracks")
        .and_then(Value::as_array);
    let read = |track: &Value| {
        Some(CaptionTrack {
            language: track.get("languageCode")?.as_str()?.to_owned(),
            name: track.get("name").and_then(text).unwrap_or_default(),
            by_machine: track.get("kind").and_then(Value::as_str) == Some("asr"),
            address: track.get("baseUrl")?.as_str()?.to_owned(),
        })
    };
    tracks.into_iter().flatten().filter_map(read).collect()
}
