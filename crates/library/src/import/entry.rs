//! One line of the history, the same for JSON and HTML.

use jiff::Timestamp;
use trochlea_core::{Channel, ChannelId, VideoId};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Entry {
    pub what: What,
    pub title: String,
    pub channel: Option<Channel>,
    pub at: Option<Timestamp>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum What {
    Video(VideoId),
    /// The video is gone, and so is its address.
    Removed,
    Ad,
    /// A song in YouTube Music. Another app is for those (D7).
    Music,
    Search,
    /// A post, a game, or something newer.
    Other,
}

impl What {
    /// What an address means. The language of the account does not matter here.
    pub(super) fn of(address: Option<&str>, is_ad: bool) -> Self {
        if is_ad {
            return Self::Ad;
        }
        let Some(address) = address else {
            return Self::Removed;
        };
        let rest = address
            .trim()
            .trim_start_matches("https://")
            .trim_start_matches("http://");
        let (host, path) = rest.split_once('/').unwrap_or((rest, ""));
        let id = match host {
            "music.youtube.com" => return Self::Music,
            "youtu.be" => path,
            "youtube.com" | "www.youtube.com" | "m.youtube.com" => {
                if path.starts_with("results") {
                    return Self::Search;
                }
                let of_query = || {
                    let query = path.strip_prefix("watch?")?;
                    query.split('&').find_map(|part| part.strip_prefix("v="))
                };
                ["shorts/", "live/", "embed/"]
                    .iter()
                    .find_map(|kind| path.strip_prefix(kind))
                    .or_else(of_query)
                    .unwrap_or("")
            }
            _ => "",
        };
        let id = id.split(['?', '&', '#', '/']).next().unwrap_or("");
        VideoId::new(id).map_or(Self::Other, Self::Video)
    }
}

/// The channel behind an address such as `https://www.youtube.com/channel/UC...`.
pub(super) fn channel(address: &str, name: &str) -> Option<Channel> {
    let (_, id) = address.split_once("/channel/")?;
    let id = ChannelId::new(id.split(['?', '&', '#', '/']).next()?).ok()?;
    let name = name.trim();
    Some(Channel {
        name: if name.is_empty() { id.as_str() } else { name }.to_owned(),
        id,
    })
}

/// "From Google Ads", in any language: the name of the service is never translated.
pub(super) fn names_ads(text: &str) -> bool {
    text.contains("Google Ads")
}
