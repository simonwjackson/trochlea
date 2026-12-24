//! What the rest of the app gets.

use std::{fmt, path::PathBuf};

use jiff::Timestamp;

/// Where the bytes of a stream are.
///
/// An address of YouTube holds the public address of the network. So it has no way into a log: its debug form says
/// only what kind it is.
#[derive(Clone, PartialEq, Eq)]
pub enum Address {
    Web {
        url: String,
        /// The name under which yt-dlp asked. The stream server gets the same one.
        agent: Option<String>,
    },
    /// On this computer, for tests and for the small program that shows a file.
    File(PathBuf),
}

impl fmt::Debug for Address {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Web { .. } => "Web(..)",
            Self::File(_) => "File(..)",
        })
    }
}

/// How the picture was packed. The order is the order of size, the smallest first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Codec {
    Av1,
    Vp9,
    H264,
}

/// One way to get the picture.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Picture {
    /// YouTube's number for the format. A fresh address must be for the same one.
    pub id: String,
    pub address: Address,
    pub codec: Codec,
    pub width: u32,
    pub height: u32,
    /// Frames in a second.
    pub frames: u32,
}

impl Picture {
    /// What people call the quality: 1080 for a wide video and for an upright one.
    #[must_use]
    pub fn lines(&self) -> u32 {
        self.width.min(self.height)
    }
}

/// The original sound, never a dub made by a machine.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sound {
    pub id: String,
    pub address: Address,
    /// `en-US`. Captions that fit are in this language.
    pub language: Option<String>,
}

/// Everything there is to play of one video.
///
/// All pictures are here and not only the best: another quality must not cost another lookup.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stream {
    pub pictures: Vec<Picture>,
    /// Missing for a silent video. For an old video it can have the address of a picture: both are in one file then.
    pub sound: Option<Sound>,
    pub found: Timestamp,
    /// The addresses end then, about six hours after they were found.
    pub expires: Timestamp,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_address_cannot_get_into_a_log() {
        let address = Address::Web {
            url: "https://media.example.invalid/play?ip=192.0.2.1".to_owned(),
            agent: None,
        };
        assert!(!format!("{address:?}").contains("192"));
    }
}
