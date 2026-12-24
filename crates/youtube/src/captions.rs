//! The captions of a video, from an address in its watch page.

use serde::Deserialize;
use trochlea_core::Trouble;

use crate::{
    net::Request,
    queue::Kind,
    video::CaptionTrack,
    youtube::{YouTube, changed},
};

/// What stands on the screen for a while.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CaptionLine {
    pub from_ms: u32,
    pub to_ms: u32,
    /// May have two rows.
    pub text: String,
}

#[derive(Deserialize)]
struct Page {
    events: Vec<Event>,
}

#[derive(Deserialize)]
struct Event {
    #[serde(rename = "tStartMs", default)]
    from: i64,
    #[serde(rename = "dDurationMs", default)]
    lasts: i64,
    /// Missing when the event only places the window.
    #[serde(rename = "segs", default)]
    pieces: Vec<Piece>,
}

#[derive(Deserialize)]
struct Piece {
    #[serde(rename = "utf8", default)]
    text: String,
}

impl YouTube {
    /// The lines of one track, in their order. YouTube allows one such request in 20 seconds, so this can take that
    /// long.
    ///
    /// # Errors
    /// [`Trouble::NotFound`] when the address is too old: read the watch page again. See [`Trouble`] for the others.
    pub fn captions(&self, track: &CaptionTrack) -> Result<Vec<CaptionLine>, Trouble> {
        let answer = self.fetch(Kind::Captions, Request::get(address(&track.address)))?;
        match answer.status {
            200 => {}
            403 | 404 | 410 => return Err(Trouble::NotFound),
            status => return Err(changed("captions", &format!("status {status}"))),
        }
        let page: Page =
            serde_json::from_slice(&answer.body).map_err(|_| changed("captions", "no events"))?;
        Ok(lines(page, track.by_machine))
    }
}

/// The address asks for the form that is easiest to read, whatever form it named before.
fn address(given: &str) -> String {
    let (page, questions) = given.split_once('?').unwrap_or((given, ""));
    let mut questions: Vec<&str> = questions
        .split('&')
        .filter(|question| !question.is_empty() && !question.starts_with("fmt="))
        .collect();
    questions.push("fmt=json3");
    let start = if page.starts_with('/') {
        "https://www.youtube.com"
    } else {
        ""
    };
    format!("{start}{page}?{}", questions.join("&"))
}

fn lines(page: Page, by_machine: bool) -> Vec<CaptionLine> {
    let read = |event: Event| {
        let text: String = event
            .pieces
            .iter()
            .map(|piece| piece.text.as_str())
            .collect();
        // An empty mark that captions by hand use for their looks.
        let text = text.replace('\u{200b}', "").trim().to_owned();
        let from_ms = u32::try_from(event.from.max(0)).ok()?;
        let to_ms = u32::try_from(event.from.saturating_add(event.lasts)).ok()?;
        (!text.is_empty() && to_ms > from_ms).then_some(CaptionLine {
            from_ms,
            to_ms,
            text,
        })
    };
    let mut lines: Vec<CaptionLine> = page.events.into_iter().filter_map(read).collect();
    lines.sort_by_key(|line| line.from_ms);
    if by_machine {
        // Machine captions roll: each line stays while the next one is written below it. We show one line at a time.
        for n in 1..lines.len() {
            lines[n - 1].to_ms = lines[n - 1].to_ms.min(lines[n].from_ms);
        }
    }
    lines
}

/// The track that fits a sound: the same language, and by hand before by machine. A video with dubs has a track by
/// machine for each of them.
#[must_use]
pub fn captions_for<'a>(
    tracks: &'a [CaptionTrack],
    language: Option<&str>,
) -> Option<&'a CaptionTrack> {
    let family = |language: &str| {
        let family = language.split(['-', '_']).next().unwrap_or(language);
        family.to_lowercase()
    };
    let fits = |track: &&CaptionTrack| {
        language.is_none_or(|language| family(language) == family(&track.language))
    };
    tracks.iter().filter(fits).min_by_key(|track| {
        // `en-GB` goes before `en` when the sound is `en-GB`.
        (track.by_machine, Some(track.language.as_str()) != language)
    })
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn track(language: &str, by_machine: bool) -> CaptionTrack {
        CaptionTrack {
            language: language.to_owned(),
            name: String::new(),
            by_machine,
            address: String::new(),
        }
    }

    #[test]
    fn the_track_fits_the_original_sound() {
        let tracks = [
            track("de", true),
            track("en", true),
            track("en-GB", false),
            track("fr", false),
        ];
        let language = |sound| captions_for(&tracks, sound).map(|track| track.language.as_str());
        assert_eq!(language(Some("en-US")), Some("en-GB"), "by hand first");
        assert_eq!(language(Some("de-DE")), Some("de"));
        assert_eq!(
            language(Some("ja")),
            None,
            "no captions rather than foreign ones"
        );
        assert_eq!(language(None), Some("en-GB"));
    }

    #[test]
    fn the_address_asks_for_json_once() {
        assert_eq!(
            address("https://www.youtube.com/api/timedtext?v=a&fmt=srv3&lang=en"),
            "https://www.youtube.com/api/timedtext?v=a&lang=en&fmt=json3"
        );
        assert_eq!(
            address("/api/timedtext?v=a"),
            "https://www.youtube.com/api/timedtext?v=a&fmt=json3"
        );
    }
}
