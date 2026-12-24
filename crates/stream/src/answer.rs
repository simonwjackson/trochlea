//! Reads what yt-dlp prints. Pure.

use jiff::{SignedDuration, Timestamp};
use serde::Deserialize;

use crate::stream::{Address, Codec, Picture, Sound, Stream};

/// What yt-dlp has to print: one line of JSON with only the fields below. All of it has 11 MB for some videos.
pub(crate) const PRINT: &str = "%(formats.:.{format_id,url,protocol,vcodec,acodec,width,height,fps,dynamic_range,language,language_preference,tbr,has_drm,available_at,http_headers})j";

/// When no address says when it ends.
const LASTS: SignedDuration = SignedDuration::from_hours(5);

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct Format {
    format_id: String,
    url: Option<String>,
    protocol: Option<String>,
    vcodec: Option<String>,
    acodec: Option<String>,
    width: Option<u32>,
    height: Option<u32>,
    fps: Option<f64>,
    dynamic_range: Option<String>,
    language: Option<String>,
    language_preference: Option<i32>,
    tbr: Option<f64>,
    has_drm: Option<serde_json::Value>,
    available_at: Option<f64>,
    http_headers: Headers,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct Headers {
    #[serde(rename = "User-Agent")]
    agent: Option<String>,
}

/// A stream, and when its addresses begin to work. YouTube holds some of them back for a few seconds.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Read {
    pub stream: Stream,
    pub ready: Timestamp,
}

/// `None` when nothing in it can be played, or when it has another shape.
pub(crate) fn read(printed: &str, now: Timestamp) -> Option<Read> {
    let formats: Vec<Format> = printed
        .lines()
        .find_map(|line| serde_json::from_str(line).ok())?;
    let usable: Vec<&Format> = formats.iter().filter(|format| format.is_usable()).collect();
    let alone = |format: &&&Format| !format.has_sound();
    // In old videos picture and sound can be in one file only. It is small, so it comes last.
    let mut pictures: Vec<Picture> = usable
        .iter()
        .filter(alone)
        .filter_map(|format| format.picture())
        .collect();
    if pictures.is_empty() {
        pictures = usable
            .iter()
            .filter_map(|format| format.picture())
            .collect();
    }
    if pictures.is_empty() {
        return None;
    }
    let sounds = || usable.iter().filter(|format| format.has_sound());
    let sound = sounds()
        .filter(|format| !format.has_picture())
        .max_by(|a, b| a.sound_rank().total_cmp(&b.sound_rank()))
        .or_else(|| sounds().max_by(|a, b| a.sound_rank().total_cmp(&b.sound_rank())))
        .and_then(|format| format.sound());
    let expires = usable
        .iter()
        .filter_map(|format| expiry(format.url.as_deref()?))
        .min();
    let ready = usable
        .iter()
        .filter_map(|format| moment(format.available_at?))
        .fold(now, Timestamp::max);
    Some(Read {
        stream: Stream {
            pictures,
            sound,
            found: now,
            expires: expires.unwrap_or_else(|| now.checked_add(LASTS).unwrap_or(Timestamp::MAX)),
        },
        ready,
    })
}

#[allow(clippy::cast_possible_truncation, reason = "whole seconds are enough")]
fn moment(seconds: f64) -> Option<Timestamp> {
    Timestamp::from_second(seconds.ceil() as i64).ok()
}

/// The moment that stands in the address itself.
fn expiry(url: &str) -> Option<Timestamp> {
    let (_, questions) = url.split_once('?')?;
    let second = questions
        .split('&')
        .find_map(|part| part.strip_prefix("expire="))?;
    Timestamp::from_second(second.parse().ok()?).ok()
}

fn is_there(codec: Option<&str>) -> bool {
    codec.is_some_and(|codec| codec != "none")
}

impl Format {
    fn has_picture(&self) -> bool {
        is_there(self.vcodec.as_deref())
    }

    fn has_sound(&self) -> bool {
        is_there(self.acodec.as_deref())
    }

    /// Leaves out what the player cannot take, and what YouTube changed by machine: pictures made larger (`-sr`) and
    /// levelled sound (`-drc`).
    fn is_usable(&self) -> bool {
        use serde_json::Value;
        let locked = !matches!(self.has_drm, None | Some(Value::Null | Value::Bool(false)));
        self.url.is_some()
            && self.protocol.as_deref() == Some("https")
            && !locked
            && !self.format_id.contains("-sr")
            && !self.format_id.contains("-drc")
    }

    fn address(&self) -> Option<Address> {
        Some(Address::Web {
            url: self.url.clone()?,
            agent: self.http_headers.agent.clone(),
        })
    }

    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    fn picture(&self) -> Option<Picture> {
        let ordinary = self
            .dynamic_range
            .as_deref()
            .is_none_or(|range| range == "SDR");
        let (width, height) = (self.width?, self.height?);
        (ordinary && width > 0 && height > 0).then_some(Picture {
            id: self.format_id.clone(),
            address: self.address()?,
            codec: codec(self.vcodec.as_deref()?)?,
            width,
            height,
            frames: self.fps.unwrap_or(30.0).round().clamp(1.0, 240.0) as u32,
        })
    }

    /// The original first, whatever its language. Then Opus, then the better one.
    fn sound_rank(&self) -> f64 {
        let original = f64::from(self.language_preference.unwrap_or(0));
        let opus = self.acodec.as_deref() == Some("opus");
        original * 1e6 + if opus { 1e5 } else { 0.0 } + self.tbr.unwrap_or(0.0).min(9e4)
    }

    fn sound(&self) -> Option<Sound> {
        Some(Sound {
            id: self.format_id.clone(),
            address: self.address()?,
            language: self.language.clone(),
        })
    }
}

/// Only pictures with 8 bits for each colour: more was never tried on the chip.
fn codec(name: &str) -> Option<Codec> {
    let mut parts = name.split('.');
    let family = parts.next()?;
    let rest: Vec<&str> = parts.collect();
    match family {
        "av01" => (rest.get(2).is_none_or(|bits| *bits == "08")).then_some(Codec::Av1),
        // "vp9", "vp09.00.41.08" and the like. Profile 2 has more bits.
        "vp9" | "vp09" => {
            let profile = rest
                .first()
                .is_none_or(|profile| matches!(*profile, "0" | "00"));
            profile.then_some(Codec::Vp9)
        }
        "avc1" | "avc3" => Some(Codec::H264),
        _ => None,
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
#[path = "answer_tests.rs"]
mod tests;
