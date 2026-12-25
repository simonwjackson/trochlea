//! The network of the pretend phone: the invented YouTube of `picks`, with the pages that only an app needs, and with
//! trouble at the places that a test chooses.

use std::{
    collections::BTreeSet,
    path::Path,
    sync::{Arc, Condvar, Mutex, OnceLock},
};

use image::{ImageFormat, imageops::FilterType};
use serde_json::{Value, json};
use trochlea_core::VideoId;
use trochlea_youtube::{Answer, HandClock, Net, NetTrouble, Request};

use super::invented::{Counts, Goes, Invented, channel, number};

/// What happens to a request.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Says {
    Nothing(NetTrouble),
    Status(u16),
    /// The part that asks breaks off.
    BreaksOff,
    /// No answer, until the test takes this away.
    Hangs,
}

pub struct Outside {
    clock: Arc<HandClock>,
    pub counts: Arc<Counts>,
    goes: Mutex<Goes>,
    /// For every address that holds the text.
    trouble: Mutex<Vec<(&'static str, Says)>>,
    changed: Condvar,
    asked: Mutex<Vec<String>>,
    /// Whether videos have pictures. To prepare one takes a second here, and most tests are about something else.
    pub pictures: Mutex<bool>,
    /// Videos with a sponsor from the 10th to the 20th second.
    pub sponsored: Mutex<BTreeSet<VideoId>>,
}

/// A picture of the invented day, small, so that a night has not to prepare large ones.
fn picture(number: usize) -> Vec<u8> {
    static ALL: OnceLock<Vec<Vec<u8>>> = OnceLock::new();
    let all = ALL.get_or_init(|| {
        let stills = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../material/stills");
        let small = |name: &str| {
            let still = image::open(stills.join(name)).unwrap();
            let still = still.resize_exact(320, 180, FilterType::Triangle);
            let mut bytes = std::io::Cursor::new(Vec::new());
            still.write_to(&mut bytes, ImageFormat::Jpeg).unwrap();
            bytes.into_inner()
        };
        ["s02.jpg", "s05.jpg", "s08.jpg"].map(small).to_vec()
    });
    all[number % all.len()].clone()
}

fn found(body: impl Into<Vec<u8>>) -> Answer {
    Answer {
        status: 200,
        headers: Vec::new(),
        body: body.into(),
    }
}

fn next_page(token: &str) -> Value {
    json!({ "continuationItemRenderer": { "continuationEndpoint": { "continuationCommand": { "token": token } } } })
}

impl Outside {
    pub fn new(clock: Arc<HandClock>) -> Self {
        Self {
            clock,
            counts: Arc::default(),
            goes: Mutex::default(),
            trouble: Mutex::default(),
            changed: Condvar::new(),
            asked: Mutex::default(),
            pictures: Mutex::new(false),
            sponsored: Mutex::default(),
        }
    }

    pub fn goes(&self, goes: Goes) {
        *self.goes.lock().unwrap() = goes;
    }

    /// From now on this happens to every address with this text.
    pub fn at(&self, text: &'static str, says: Says) {
        self.trouble.lock().unwrap().push((text, says));
    }

    pub fn is_well(&self) {
        self.trouble.lock().unwrap().clear();
        self.changed.notify_all();
    }

    /// Every address that was asked for.
    pub fn asked(&self) -> Vec<String> {
        self.asked.lock().unwrap().clone()
    }

    pub fn asked_for(&self, text: &str) -> usize {
        self.asked().iter().filter(|url| url.contains(text)).count()
    }

    fn invented(&self, request: Request) -> Result<Answer, NetTrouble> {
        let invented = Invented {
            clock: self.clock.clone(),
            goes: *self.goes.lock().unwrap(),
            asked: self.counts.clone(),
        };
        invented.send(request)
    }

    /// The last fifteen videos of a channel, as cards.
    fn uploads(&self, of: usize) -> Result<Vec<Value>, NetTrouble> {
        let id = channel(of).id;
        let list = format!("VLUULF{}", &id.as_str()[2..]);
        let answer = self.invented(Request {
            method: trochlea_youtube::Method::Post,
            url: "https://www.youtube.com/youtubei/v1/browse?prettyPrint=false".to_owned(),
            headers: Vec::new(),
            body: Some(json!({ "browseId": list }).to_string()),
        })?;
        Ok(serde_json::from_slice(&answer.body).unwrap())
    }

    /// What the invented YouTube of `picks` does not have. `None`: it has it.
    fn own(&self, request: &Request) -> Option<Result<Answer, NetTrouble>> {
        let url = request.url.as_str();
        if let Some(id) = url.strip_prefix("https://i.ytimg.com/vi/") {
            let of = id.bytes().map(usize::from).sum();
            let there = *self.pictures.lock().unwrap();
            let none = Answer {
                status: 404,
                headers: Vec::new(),
                body: Vec::new(),
            };
            return Some(Ok(if there { found(picture(of)) } else { none }));
        }
        if url.contains("/sb/") {
            return Some(Ok(found(picture(0))));
        }
        if url.contains("/api/timedtext") {
            let line =
                json!({ "tStartMs": 0, "dDurationMs": 60_000, "segs": [{ "utf8": "Salt." }] });
            return Some(Ok(found(json!({ "events": [line] }).to_string())));
        }
        if url.contains("sponsor.ajay.app") {
            let sponsored = self.sponsored.lock().unwrap();
            let part = |id: &VideoId| {
                json!({ "videoID": id.as_str(), "segments": [
                    { "category": "sponsor", "segment": [10.0, 20.0], "videoDuration": 60.0 }
                ] })
            };
            let all: Vec<Value> = sponsored.iter().map(part).collect();
            return Some(Ok(found(json!(all).to_string())));
        }
        let ask: Value = request
            .body
            .as_deref()
            .and_then(|body| serde_json::from_str(body).ok())
            .unwrap_or_default();
        let word = |name: &str| ask.get(name).and_then(Value::as_str);
        if url.contains("/v1/search") {
            return self.search(word("query"), word("continuation"));
        }
        if url.contains("/v1/browse") {
            return self.browse(word("browseId")?);
        }
        if url.contains("resolve_url") {
            // `/@channel12` is channel 12.
            let number: usize = word("url")?.rsplit("channel").next()?.parse().ok()?;
            let id = channel(number).id;
            let end = json!({ "endpoint": { "browseEndpoint": { "browseId": id.as_str() } } });
            return Some(Ok(found(end.to_string())));
        }
        None
    }

    /// Two pages of fifteen for words that begin with "channel", such as "channel 40".
    fn search(
        &self,
        words: Option<&str>,
        token: Option<&str>,
    ) -> Option<Result<Answer, NetTrouble>> {
        let last = |text: &str| text.rsplit(' ').next()?.parse::<usize>().ok();
        if let Some(token) = token {
            let number = last(token)?;
            return Some(
                self.uploads(number + 1)
                    .map(|cards| found(json!(cards).to_string())),
            );
        }
        let words = words?;
        if words.starts_with("nothing") {
            return Some(Ok(found(
                json!([{ "backgroundPromoRenderer": {} }]).to_string(),
            )));
        }
        let number = words.strip_prefix("channel ").and_then(last)?;
        Some(self.uploads(number).map(|mut cards| {
            cards.push(next_page(&format!("more of {number}")));
            found(json!(cards).to_string())
        }))
    }

    fn browse(&self, id: &str) -> Option<Result<Answer, NetTrouble>> {
        let of = if id.starts_with("UC") {
            number(&trochlea_core::ChannelId::new(id).ok()?)
        } else {
            id.strip_prefix("VLPLinvented")?.parse().ok()?
        };
        let name = channel(of).name;
        Some(self.uploads(of).map(|cards| {
            let page = json!({
                "metadata": {
                    "channelMetadataRenderer": { "title": name },
                    "playlistMetadataRenderer": { "title": format!("The best of {name}") },
                },
                "contents": [{ "tabRenderer": { "title": "Videos", "selected": true, "content": cards } }],
            });
            found(page.to_string())
        }))
    }

    /// The page of a video, with the visitor id, moments and captions that a real one has.
    fn finished(&self, mut answer: Answer) -> Answer {
        let page = String::from_utf8(answer.body).unwrap();
        let start = "<script>var ytInitialPlayerResponse = ";
        let inner = page
            .strip_prefix(start)
            .and_then(|rest| rest.strip_suffix(";</script>"));
        let Some(inner) = inner else {
            answer.body = page.into_bytes();
            return answer;
        };
        let mut player: Value = serde_json::from_str(inner).unwrap();
        if player["playabilityStatus"]["status"] == "OK" {
            let sheets =
                "https://i.ytimg.com/sb/x/storyboard3_L$L/$N.jpg?sqp=q|160#90#24#2#2#2500#M$M#rs$A";
            player["storyboards"] = json!({ "playerStoryboardSpecRenderer": { "spec": sheets } });
            player["captions"] = json!({ "playerCaptionsTracklistRenderer": { "captionTracks": [
                { "languageCode": "en", "name": { "simpleText": "English" }, "baseUrl": "/api/timedtext?v=x" }
            ] } });
        }
        let page =
            format!("{start}{player};</script><script>\"VISITOR_DATA\":\"invented\"</script>");
        answer.body = page.into_bytes();
        answer
    }
}

impl Net for Outside {
    fn send(&self, request: Request) -> Result<Answer, NetTrouble> {
        self.asked.lock().unwrap().push(request.url.clone());
        let body = request.body.clone().unwrap_or_default();
        let find = |trouble: &Vec<(&'static str, Says)>| {
            let fits = |text: &str| request.url.contains(text) || body.contains(text);
            trouble
                .iter()
                .find(|(text, _)| fits(text))
                .map(|(_, says)| *says)
        };
        let mut trouble = self.trouble.lock().unwrap();
        while find(&trouble) == Some(Says::Hangs) {
            trouble = self.changed.wait(trouble).unwrap();
        }
        let says = find(&trouble);
        drop(trouble);
        match says {
            Some(Says::Nothing(why)) => return Err(why),
            Some(Says::Status(status)) => {
                return Ok(Answer {
                    status,
                    headers: Vec::new(),
                    body: Vec::new(),
                });
            }
            Some(Says::BreaksOff) => panic!("a reader breaks off"),
            Some(Says::Hangs) | None => {}
        }
        if let Some(own) = self.own(&request) {
            return own;
        }
        let is_page = request.url.contains("/watch?v=");
        let answer = self.invented(request)?;
        Ok(if is_page {
            self.finished(answer)
        } else {
            answer
        })
    }
}
