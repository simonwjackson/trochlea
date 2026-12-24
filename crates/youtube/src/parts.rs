//! The parts of a video that somebody marked to be skipped (D40), from `SponsorBlock`.
//!
//! The service gets the first four characters of a hash and answers for about 130 videos, so it never learns
//! which one was meant.

use serde::Deserialize;
use sha2::{Digest, Sha256};
use trochlea_core::{Helper, Trouble, VideoId};

use crate::{net::Request, queue::Kind, youtube::YouTube};

/// What a part is. Filler, such as jokes and side stories, is never asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PartKind {
    Sponsor,
    /// The creator's own ads.
    OwnAd,
    /// "Like and subscribe".
    Reminder,
    Intro,
    Credits,
    /// Scenes of the same video, and trailers for it.
    Preview,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Part {
    pub from_ms: u32,
    pub to_ms: u32,
    pub kind: PartKind,
    /// How long the video was when somebody marked this part. Missing when the service does not know.
    pub length_ms: Option<u32>,
}

#[derive(Deserialize)]
struct Marked {
    #[serde(rename = "videoID")]
    video: String,
    #[serde(default)]
    segments: Vec<Segment>,
}

#[derive(Deserialize)]
struct Segment {
    category: String,
    segment: (f64, f64),
    #[serde(rename = "videoDuration", default)]
    length: f64,
}

impl YouTube {
    /// The parts of this video, in their order. They may overlap, see [`usable_parts`].
    ///
    /// # Errors
    /// [`Trouble::HelperMissing`] when the service is away. The video plays without skipping then (R4).
    pub fn parts_to_skip(&self, id: &VideoId) -> Result<Vec<Part>, Trouble> {
        let hash = Sha256::digest(id.as_str().as_bytes());
        let url = format!(
            "https://sponsor.ajay.app/api/skipSegments/{:02x}{:02x}?categories=%5B%22sponsor%22%2C%22selfpromo%22%2C%22interaction%22%2C%22intro%22%2C%22outro%22%2C%22preview%22%2C%22hook%22%5D&actionTypes=%5B%22skip%22%5D",
            hash[0], hash[1]
        );
        let missing = Trouble::HelperMissing(Helper::SponsorBlock);
        let answer = match self.fetch(Kind::Parts, Request::get(url)) {
            Ok(answer) => answer,
            Err(Trouble::Offline) => return Err(Trouble::Offline),
            Err(_) => return Err(missing),
        };
        // 404 is the usual way to say that nothing is known.
        if answer.status == 404 {
            return Ok(Vec::new());
        }
        let marked: Vec<Marked> = serde_json::from_slice(&answer.body).map_err(|error| {
            tracing::warn!(%error, status = answer.status, "SponsorBlock answered something else");
            missing
        })?;
        let ours = marked
            .into_iter()
            .filter(|video| video.video == id.as_str());
        let mut parts: Vec<Part> = ours
            .flat_map(|video| video.segments)
            .filter_map(|segment| segment.part())
            .collect();
        parts.sort_by_key(|part| (part.from_ms, part.to_ms));
        Ok(parts)
    }
}

impl Segment {
    fn part(&self) -> Option<Part> {
        let kind = match self.category.as_str() {
            "sponsor" => PartKind::Sponsor,
            "selfpromo" => PartKind::OwnAd,
            "interaction" => PartKind::Reminder,
            "intro" => PartKind::Intro,
            "outro" => PartKind::Credits,
            "preview" | "hook" => PartKind::Preview,
            _ => return None,
        };
        let (from_ms, to_ms) = (thousandths(self.segment.0)?, thousandths(self.segment.1)?);
        (from_ms < to_ms).then_some(Part {
            from_ms,
            to_ms,
            kind,
            length_ms: thousandths(self.length).filter(|ms| *ms > 0),
        })
    }
}

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn thousandths(seconds: f64) -> Option<u32> {
    let ms = (seconds * 1000.0).round();
    (ms >= 0.0 && ms <= f64::from(u32::MAX)).then_some(ms as u32)
}

/// What may be skipped in a video of this length: nothing that was marked for another cut of it, and
/// overlapping parts joined to one.
#[must_use]
pub fn usable_parts(parts: &[Part], seconds: u32) -> Vec<Part> {
    /// The length on YouTube is rounded, so two seconds are no other cut.
    const SAME_CUT_MS: u32 = 2000;
    let mut usable: Vec<Part> = Vec::new();
    for part in parts {
        let same_cut = part
            .length_ms
            .is_none_or(|ms| ms.abs_diff(seconds.saturating_mul(1000)) <= SAME_CUT_MS);
        match usable.last_mut() {
            _ if !same_cut => {}
            Some(last) if part.from_ms <= last.to_ms => last.to_ms = last.to_ms.max(part.to_ms),
            _ => usable.push(*part),
        }
    }
    usable
}
