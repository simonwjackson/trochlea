//! A channel and its videos.

use serde_json::{Value, json};
use trochlea_core::{Channel, ChannelId, Trouble};

use crate::{
    cards::{Listed, Next, Reader},
    json::{each, first, text},
    queue::Kind,
    youtube::{YouTube, changed, says_not_found},
};

/// The tab with the long videos: no Shorts and no streams.
const VIDEOS: &str = "EgZ2aWRlb3PyBgQKAjoA";

/// What the page of a channel shows. The next pages hold only videos: there the texts are empty.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChannelPage {
    pub channel: Channel,
    pub description: String,
    /// "312K subscribers", as YouTube writes it.
    pub followers: Option<String>,
    /// The address of the channel's own picture.
    pub picture: Option<String>,
    pub videos: Listed,
}

impl YouTube {
    /// 30 videos, the newest first.
    ///
    /// # Errors
    /// [`Trouble::NotFound`] when there is no such channel. See [`Trouble`] for the others.
    pub fn channel(&self, id: &ChannelId, next: Option<&Next>) -> Result<ChannelPage, Trouble> {
        if let Some(next) = next {
            let answer = self.web(
                Kind::Channel,
                "browse",
                json!({ "continuation": next.token }),
            )?;
            let channel = next.channel.clone().unwrap_or_else(|| Channel {
                id: id.clone(),
                name: String::new(),
            });
            let videos = Reader {
                request: "channel",
                now: self.now(),
                home: Some(&channel),
            }
            .list(&answer)?;
            return Ok(ChannelPage {
                channel,
                description: String::new(),
                followers: None,
                picture: None,
                videos,
            });
        }
        let answer = self.web(
            Kind::Channel,
            "browse",
            json!({ "browseId": id.as_str(), "params": VIDEOS }),
        )?;
        if says_not_found(&answer) {
            return Err(Trouble::NotFound);
        }
        let about = first(&answer, "channelMetadataRenderer")
            .ok_or_else(|| changed("channel", "no name"))?;
        let name = about
            .get("title")
            .and_then(Value::as_str)
            .ok_or_else(|| changed("channel", "no name"))?;
        let channel = Channel {
            id: id.clone(),
            name: name.to_owned(),
        };
        let page = |videos| ChannelPage {
            channel: channel.clone(),
            description: about
                .get("description")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned(),
            followers: followers(&answer),
            picture: about
                .pointer("/avatar/thumbnails/0/url")
                .and_then(Value::as_str)
                .map(str::to_owned),
            videos,
        };
        let shown = videos_tab(&answer);
        if matches!(shown, Tab::Missing) {
            return Ok(page(Listed::default()));
        }
        let read = match shown {
            Tab::Open(tab) => Reader {
                request: "channel",
                now: self.now(),
                home: Some(&channel),
            }
            .list(tab)?,
            Tab::Closed | Tab::Missing => Listed::default(),
        };
        if read.cards.is_empty() {
            // The list of the channel's uploads holds the same videos in the same order.
            tracing::warn!("no cards on a channel's page, asking for its list");
            return self.uploads(id, "UULF").map(page);
        }
        Ok(page(read))
    }
}

enum Tab<'a> {
    Open(&'a Value),
    /// It exists, but YouTube shows another one.
    Closed,
    /// The channel has only Shorts or streams.
    Missing,
}

fn videos_tab(answer: &Value) -> Tab<'_> {
    let (mut found, mut tabs) = (Tab::Missing, 0);
    each(answer, &["tabRenderer"], &[], &mut |_, tab| {
        tabs += 1;
        if tab.get("title").and_then(Value::as_str) == Some("Videos") {
            let open = tab.get("selected").and_then(Value::as_bool) == Some(true);
            found = if open { Tab::Open(tab) } else { Tab::Closed };
        }
    });
    if tabs == 0 { Tab::Closed } else { found }
}

fn followers(answer: &Value) -> Option<String> {
    let mut found = None;
    each(
        first(answer, "pageHeaderViewModel")?,
        &["metadataParts"],
        &[],
        &mut |_, parts| {
            let texts = parts
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|part| text(part.get("text")?));
            found = found
                .take()
                .or_else(|| texts.into_iter().find(|text| text.contains("subscriber")));
        },
    );
    found
}
