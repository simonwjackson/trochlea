//! Answers from a folder instead of the network, and a way to make such a folder.
//!
//! `index.json` lists them: the request, the status, the headers, and the file with the body. The invented
//! answers in `tests/material` have this form, and so does everything that [`Recording`] writes.

use std::{
    collections::BTreeMap,
    fs, io,
    path::{Path, PathBuf},
    sync::{Mutex, PoisonError},
};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::net::{Answer, Net, NetTrouble, Request};

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Entry {
    kind: String,
    name: String,
    method: String,
    url: String,
    /// The body of the request without `context`, which differs from day to day.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    ask: Option<Value>,
    status: u16,
    #[serde(default)]
    headers: BTreeMap<String, String>,
    body: String,
}

/// What makes two requests the same.
fn key(method: &str, url: &str, ask: Option<&Value>) -> String {
    format!(
        "{method} {url} {}",
        ask.map(Value::to_string).unwrap_or_default()
    )
}

fn ask_of(request: &Request) -> Option<Value> {
    let mut ask: Value = serde_json::from_str(request.body.as_deref()?).ok()?;
    ask.as_object_mut()?.remove("context");
    Some(ask)
}

/// A network that knows only what is in its folder, and says `NoAnswer` to everything else.
#[derive(Debug)]
pub struct Recorded {
    folder: PathBuf,
    entries: BTreeMap<String, Entry>,
}

impl Recorded {
    /// # Errors
    /// When the folder has no index, or one of another form.
    pub fn open(folder: &Path) -> io::Result<Self> {
        let entries: Vec<Entry> = serde_json::from_slice(&fs::read(folder.join("index.json"))?)?;
        let entries = entries
            .into_iter()
            .map(|entry| (key(&entry.method, &entry.url, entry.ask.as_ref()), entry))
            .collect();
        Ok(Self {
            folder: folder.to_owned(),
            entries,
        })
    }
}

impl Net for Recorded {
    fn send(&self, request: Request) -> Result<Answer, NetTrouble> {
        let ask = ask_of(&request);
        let entry = self
            .entries
            .get(&key(request.method.name(), &request.url, ask.as_ref()))
            .ok_or(NetTrouble::NoAnswer)?;
        Ok(Answer {
            status: entry.status,
            headers: entry.headers.clone().into_iter().collect(),
            body: fs::read(self.folder.join(&entry.body)).map_err(|_| NetTrouble::NoAnswer)?,
        })
    }
}

/// Passes requests on and keeps every answer.
#[derive(Debug)]
pub struct Recording<N> {
    net: N,
    folder: PathBuf,
    entries: Mutex<Vec<Entry>>,
}

impl<N: Net> Recording<N> {
    /// Goes on with the folder when it already has answers.
    ///
    /// # Errors
    /// When the folder cannot be made or its index has another form.
    pub fn into(folder: &Path, net: N) -> io::Result<Self> {
        fs::create_dir_all(folder)?;
        let entries = match fs::read(folder.join("index.json")) {
            Ok(bytes) => serde_json::from_slice(&bytes)?,
            Err(_) => Vec::new(),
        };
        Ok(Self {
            net,
            folder: folder.to_owned(),
            entries: Mutex::new(entries),
        })
    }

    fn keep(&self, request: &Request, answer: &Answer) -> io::Result<()> {
        let mut entries = self.entries.lock().unwrap_or_else(PoisonError::into_inner);
        let name = format!("{:04}", entries.len());
        let kind = request
            .url
            .split('?')
            .next()
            .and_then(|url| url.rsplit('/').next())
            .unwrap_or_default()
            .to_owned();
        fs::write(self.folder.join(format!("{name}.body")), &answer.body)?;
        entries.push(Entry {
            kind,
            body: format!("{name}.body"),
            name,
            method: request.method.name().to_owned(),
            url: request.url.clone(),
            ask: ask_of(request),
            status: answer.status,
            headers: answer
                .headers
                .iter()
                .filter(|(name, _)| !name.eq_ignore_ascii_case("set-cookie"))
                .cloned()
                .collect(),
        });
        fs::write(
            self.folder.join("index.json"),
            serde_json::to_vec_pretty(&*entries)?,
        )
    }
}

impl<N: Net> Net for Recording<N> {
    fn send(&self, request: Request) -> Result<Answer, NetTrouble> {
        let answer = self.net.send(request.clone())?;
        if let Err(error) = self.keep(&request, &answer) {
            tracing::error!(%error, "the answer was not kept");
        }
        Ok(answer)
    }
}
