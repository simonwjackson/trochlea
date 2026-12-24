//! The handle that every part asks through, and what all requests have in common.

use std::{
    path::Path,
    sync::{
        Arc, Condvar, Mutex,
        atomic::{AtomicU32, Ordering},
    },
};

use jiff::{SignedDuration, Timestamp};
use serde_json::{Value, json};
use trochlea_core::Trouble;

use crate::{
    clock::Clock,
    json::{first, value_after},
    memory::{Memory, Version},
    net::{Answer, Method, Net, NetTrouble, Request},
    queue::{Kind, Queue, Urgency},
};

/// Used until the page has said which version is current. A version three weeks old still worked.
const VERSION: &str = "2.20261222.00.00";
const VERSION_LASTS: SignedDuration = SignedDuration::from_hours(24);

/// Asks YouTube and `SponsorBlock`. A clone shares the queue, so all parts together keep the pace.
#[derive(Clone, Debug)]
pub struct YouTube {
    pub(crate) shared: Arc<Shared>,
    urgency: Urgency,
    asked: Arc<AtomicU32>,
}

pub(crate) struct Shared {
    pub net: Box<dyn Net>,
    pub clock: Arc<dyn Clock>,
    pub queue: Queue,
    pub memory: Arc<Memory>,
    /// How many pictures are on their way. They have their own limit, see `pictures`.
    pub pictures: (Mutex<u32>, Condvar),
}

impl std::fmt::Debug for Shared {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Shared")
            .field("queue", &self.queue)
            .finish_non_exhaustive()
    }
}

impl YouTube {
    /// `visitor_file` keeps the visitor id and the pauses after a refusal.
    #[must_use]
    pub fn new(net: impl Net + 'static, clock: Arc<dyn Clock>, visitor_file: &Path) -> Self {
        let memory = Arc::new(Memory::open(visitor_file));
        let queue = Queue::new(clock.clone(), memory.clone());
        let shared = Shared {
            net: Box::new(net),
            clock,
            queue,
            memory,
            pictures: (Mutex::new(0), Condvar::new()),
        };
        Self {
            shared: Arc::new(shared),
            urgency: Urgency::Somebody,
            asked: Arc::default(),
        }
    }

    /// The same, for work that nobody waits for. Everything else goes before it. It counts its own requests.
    #[must_use]
    pub fn for_the_night(&self) -> Self {
        Self {
            shared: self.shared.clone(),
            urgency: Urgency::Night,
            asked: Arc::default(),
        }
    }

    /// How many requests this handle and its clones sent through the queue.
    #[must_use]
    pub fn asked(&self) -> u32 {
        self.asked.load(Ordering::Relaxed)
    }

    pub(crate) const fn urgency(&self) -> Urgency {
        self.urgency
    }

    pub(crate) fn now(&self) -> Timestamp {
        self.shared.clock.now()
    }

    /// Asks once, when it is this request's turn, and sorts out what is no answer.
    pub(crate) fn fetch(&self, kind: Kind, request: Request) -> Result<Answer, Trouble> {
        let turn = self.shared.queue.turn(kind, self.urgency)?;
        self.asked.fetch_add(1, Ordering::Relaxed);
        let answer = self.shared.net.send(request);
        drop(turn);
        let answer = answer.map_err(|trouble| match trouble {
            NetTrouble::Offline => Trouble::Offline,
            NetTrouble::NoAnswer => Trouble::NotAnswering,
        })?;
        let sent_away = answer
            .header("location")
            .is_some_and(|place| place.contains("/sorry/"));
        match answer.status {
            429 => Err(self.shared.queue.refused(kind)),
            _ if sent_away => Err(self.shared.queue.refused(kind)),
            500.. => Err(Trouble::NotAnswering),
            _ => Ok(answer),
        }
    }

    /// Asks an endpoint of YouTube's own page.
    pub(crate) fn web(&self, kind: Kind, endpoint: &str, ask: Value) -> Result<Value, Trouble> {
        let version = self.version()?;
        let visitor = self.shared.memory.read(|kept| kept.visitor.clone());
        let mut client =
            json!({ "clientName": "WEB", "clientVersion": version, "hl": "en", "gl": "US" });
        let mut headers = vec![
            ("Origin", "https://www.youtube.com".to_owned()),
            ("X-YouTube-Client-Name", "1".to_owned()),
            ("X-YouTube-Client-Version", version),
        ];
        if let Some(visitor) = &visitor {
            client["visitorData"] = json!(visitor);
            headers.push(("X-Goog-Visitor-Id", visitor.clone()));
        }
        let answer = self.post(kind, endpoint, &client, headers, ask)?;
        if visitor.is_none()
            && let Some(new) = answer
                .pointer("/responseContext/visitorData")
                .and_then(Value::as_str)
        {
            self.shared
                .memory
                .change(|kept| kept.visitor = Some(new.to_owned()));
        }
        Ok(answer)
    }

    pub(crate) fn post(
        &self,
        kind: Kind,
        endpoint: &str,
        client: &Value,
        mut headers: Vec<(&'static str, String)>,
        ask: Value,
    ) -> Result<Value, Trouble> {
        let next_page = ask.get("continuation").is_some();
        let mut body = ask;
        body["context"] = json!({ "client": client });
        headers.push(("Content-Type", "application/json".to_owned()));
        let answer = self.fetch(
            kind,
            Request {
                method: Method::Post,
                url: format!("https://www.youtube.com/youtubei/v1/{endpoint}?prettyPrint=false"),
                headers,
                body: Some(body.to_string()),
            },
        )?;
        match answer.status {
            200 => serde_json::from_slice(&answer.body).map_err(|_| changed(endpoint, "no JSON")),
            404 => Err(Trouble::NotFound),
            // The mark of a next page is too old. Whoever wants it starts again from page 1.
            400 if next_page => Err(Trouble::NotFound),
            status => Err(changed(endpoint, &format!("status {status}"))),
        }
    }

    /// The version of YouTube's page, read once a day. Without it the last known one goes on.
    fn version(&self) -> Result<String, Trouble> {
        let now = self.now();
        let known = self.shared.memory.read(|kept| kept.version.clone());
        if let Some(known) = &known
            && now.duration_since(known.read_at).abs() < VERSION_LASTS
        {
            return Ok(known.name.clone());
        }
        let last = known.map_or_else(|| VERSION.to_owned(), |known| known.name);
        let name = match self.fetch(
            Kind::Version,
            Request::get("https://www.youtube.com/sw.js_data"),
        ) {
            Ok(answer) => version_in(&answer.body).unwrap_or(last),
            Err(Trouble::Offline) => return Err(Trouble::Offline),
            Err(_) => last,
        };
        // Also after a failure: asking again before every request would double them all.
        self.shared.memory.change(|kept| {
            kept.version = Some(Version {
                name: name.clone(),
                read_at: now,
            })
        });
        Ok(name)
    }

    pub(crate) fn refused(&self, kind: Kind) -> Trouble {
        self.shared.queue.refused(kind)
    }
}

/// The answer had another shape than the reader knows. `what` is for the log and names no video.
pub(crate) fn changed(request: &str, what: &str) -> Trouble {
    Trouble::Changed {
        what: format!("{request}: {what}"),
    }
}

/// YouTube says in words that something does not exist.
pub(crate) fn says_not_found(answer: &Value) -> bool {
    first(answer, "alertRenderer").and_then(|alert| alert.get("type")?.as_str()) == Some("ERROR")
}

/// `sw.js_data` is a list in lists, after a line that keeps scripts from running it.
fn version_in(body: &[u8]) -> Option<String> {
    fn find(node: &Value) -> Option<&str> {
        match node {
            Value::String(text) => {
                let numbers = text.starts_with("2.20") && text.split('.').count() == 4;
                (numbers && text.chars().all(|c| c.is_ascii_digit() || c == '.')).then_some(text)
            }
            Value::Array(items) => items.iter().find_map(find),
            _ => None,
        }
    }
    let page = std::str::from_utf8(body).ok()?;
    find(&value_after(page, ")]}'")?).map(str::to_owned)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn the_version_is_found_by_its_look() {
        let body = b")]}'\n\n[[\"yt.sw.adr\",null,[[[\"en\",\"US\",null,\"192.0.2.1\"],1,\"2.20261230.01.00\"]]]]";
        assert_eq!(version_in(body).unwrap(), "2.20261230.01.00");
        assert_eq!(version_in(b"<html>"), None);
    }
}
