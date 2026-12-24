//! Lists of videos: a playlist that a link names, and the lists of a channel's uploads.

use serde_json::{Value, json};
use trochlea_core::{ChannelId, Trouble};

use crate::{
    cards::{Listed, Next, Reader},
    json::{first, text},
    queue::Kind,
    youtube::{YouTube, changed, says_not_found},
};

/// The name of a playlist in a link, such as `PL...`.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ListId(String);

impl ListId {
    /// Nothing when the text cannot be the id of a list.
    #[must_use]
    pub fn new(text: &str) -> Option<Self> {
        let fits = (2..=64).contains(&text.len())
            && text
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"-_".contains(&b));
        fits.then(|| Self(text.to_owned()))
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl YouTube {
    /// Up to 100 videos of a playlist, in its order.
    ///
    /// # Errors
    /// [`Trouble::NotFound`] when there is no such list. See [`Trouble`] for the others.
    pub fn playlist(&self, id: &ListId, next: Option<&Next>) -> Result<Listed, Trouble> {
        self.playlist_with_name(id, next).map(|(listed, _)| listed)
    }

    /// The same, and what the playlist is called. The next pages do not always say it.
    ///
    /// # Errors
    /// As for [`YouTube::playlist`].
    pub fn playlist_with_name(
        &self,
        id: &ListId,
        next: Option<&Next>,
    ) -> Result<(Listed, Option<String>), Trouble> {
        let ask = match next {
            Some(next) => json!({ "continuation": next.token }),
            None => json!({ "browseId": format!("VL{}", id.as_str()) }),
        };
        let answer = self.web(Kind::List, "browse", ask)?;
        if says_not_found(&answer) {
            return Err(Trouble::NotFound);
        }
        let listed = Reader {
            request: "playlist",
            now: self.now(),
            home: None,
        }
        .list(&answer)?;
        // An empty playlist exists, but no real one was seen, so its answer is not known.
        if listed.cards.is_empty() && next.is_none() {
            return Err(changed("playlist", "no cards"));
        }
        Ok((listed, name(&answer)))
    }

    /// One of the lists that YouTube keeps of every channel: `UULF` holds the long videos, `UULV` the streams.
    pub(crate) fn uploads(&self, channel: &ChannelId, prefix: &str) -> Result<Listed, Trouble> {
        let name = format!("{prefix}{}", channel.as_str().trim_start_matches("UC"));
        self.playlist(&ListId::new(&name).ok_or(Trouble::NotFound)?, None)
    }
}

/// It stands in the description of the page, and in some answers in its head.
fn name(answer: &Value) -> Option<String> {
    let title = |node: &str| first(answer, node)?.get("title").cloned();
    let title = title("playlistMetadataRenderer").or_else(|| title("playlistHeaderRenderer"))?;
    title.as_str().map(str::to_owned).or_else(|| text(&title))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_name_stands_in_one_of_two_places() {
        let page =
            json!({ "metadata": { "playlistMetadataRenderer": { "title": "Slow repairs" } } });
        assert_eq!(name(&page).as_deref(), Some("Slow repairs"));
        let head = json!({ "header": { "playlistHeaderRenderer": { "title": { "simpleText": "Slow repairs" } } } });
        assert_eq!(name(&head).as_deref(), Some("Slow repairs"));
        assert_eq!(name(&json!({ "contents": {} })), None);
    }
}
