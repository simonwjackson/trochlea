//! A video and its channel, as every part knows them.

use jiff::Timestamp;
use serde::{Deserialize, Serialize};

use crate::trouble::BadId;

/// The eleven characters that YouTube gives a video.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct VideoId(String);

/// `UC` and 22 characters.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct ChannelId(String);

fn is_id_character(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '-' || c == '_'
}

impl VideoId {
    /// # Errors
    /// When the text is not eleven characters of YouTube's alphabet.
    pub fn new(text: impl Into<String>) -> Result<Self, BadId> {
        let text = text.into();
        if text.len() == 11 && text.chars().all(is_id_character) {
            Ok(Self(text))
        } else {
            Err(BadId(text))
        }
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl ChannelId {
    /// # Errors
    /// When the text is not `UC` and 22 characters of YouTube's alphabet.
    pub fn new(text: impl Into<String>) -> Result<Self, BadId> {
        let text = text.into();
        if text.len() == 24 && text.starts_with("UC") && text.chars().all(is_id_character) {
            Ok(Self(text))
        } else {
            Err(BadId(text))
        }
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for VideoId {
    type Error = BadId;
    fn try_from(text: String) -> Result<Self, BadId> {
        Self::new(text)
    }
}

impl From<VideoId> for String {
    fn from(id: VideoId) -> Self {
        id.0
    }
}

impl TryFrom<String> for ChannelId {
    type Error = BadId;
    fn try_from(text: String) -> Result<Self, BadId> {
        Self::new(text)
    }
}

impl From<ChannelId> for String {
    fn from(id: ChannelId) -> Self {
        id.0
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Channel {
    pub id: ChannelId,
    pub name: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Video {
    pub id: VideoId,
    /// The creator's title, untouched. Screens shorten it (D64).
    pub title: String,
    pub channel: Channel,
    /// Missing for what runs live, and in the feed until the length is known.
    pub seconds: Option<u32>,
    /// The exact time. Cards on YouTube only have a rounded age, and then this is missing.
    pub published: Option<Timestamp>,
    /// It was a live stream once.
    pub was_live: bool,
}

/// Whether a video plays here, without an account (D20, D49).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Playable {
    Yes,
    /// Nobody has looked yet.
    Unknown,
    /// Age-restricted, members only or paid. It stays, marked "opens in the browser".
    OnlyInBrowser,
    /// Gone, private, not in this country, or live now.
    No,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_id_has_the_right_length_and_letters() {
        assert!(VideoId::new("abc-DEF_123").is_ok());
        assert!(VideoId::new("too-short").is_err());
        assert!(VideoId::new("abc/DEF_123").is_err());
        assert!(ChannelId::new("UCabcdefghijklmnopqrstuv").is_ok());
        assert!(ChannelId::new("XXabcdefghijklmnopqrstuv").is_err());
    }

    #[test]
    fn a_bad_id_in_a_file_is_an_error_and_not_a_video() {
        assert!(serde_json::from_str::<VideoId>("\"nonsense\"").is_err());
    }
}
