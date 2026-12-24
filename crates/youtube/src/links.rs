//! What a link means. Most links say it themselves, and only a name needs a request.

use percent_encoding::percent_decode_str;
use serde_json::{Value, json};
use trochlea_core::{ChannelId, Trouble, VideoId};

use crate::{
    net::{Method, Request},
    playlist::ListId,
    queue::Kind,
    youtube::{YouTube, changed},
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Meaning {
    /// Starts at this second, when the link says so.
    Video {
        id: VideoId,
        at_seconds: Option<u32>,
    },
    /// That one Short, as a normal video (D46).
    Short(VideoId),
    Channel(ChannelId),
    Playlist(ListId),
    /// Not a link to something on YouTube that this app shows.
    Elsewhere,
}

/// What the text of a link says.
#[derive(Debug, PartialEq, Eq)]
enum Read {
    Is(Meaning),
    /// Only YouTube knows whose name this is.
    Name(String),
}

impl YouTube {
    /// # Errors
    /// [`Trouble::NotFound`] for a name that nobody has. See [`Trouble`] for the others.
    pub fn meaning(&self, link: &str) -> Result<Meaning, Trouble> {
        let url = match read(link) {
            Read::Is(meaning) => return Ok(meaning),
            Read::Name(url) => url,
        };
        let answer = self.web(Kind::Link, "navigation/resolve_url", json!({ "url": url }))?;
        let end = answer
            .get("endpoint")
            .ok_or_else(|| changed("link", "no endpoint"))?;
        let word = |path: &str| end.pointer(path).and_then(Value::as_str);
        if let Some(id) = word("/reelWatchEndpoint/videoId").and_then(|id| VideoId::new(id).ok()) {
            return Ok(Meaning::Short(id));
        }
        if let Some(id) = word("/watchEndpoint/videoId").and_then(|id| VideoId::new(id).ok()) {
            let at = end
                .pointer("/watchEndpoint/startTimeSeconds")
                .and_then(Value::as_u64);
            return Ok(Meaning::Video {
                id,
                at_seconds: at.and_then(|at| u32::try_from(at).ok()),
            });
        }
        if let Some(place) = word("/browseEndpoint/browseId") {
            if let Ok(id) = ChannelId::new(place) {
                return Ok(Meaning::Channel(id));
            }
            if let Some(id) = place.strip_prefix("VL").and_then(ListId::new) {
                return Ok(Meaning::Playlist(id));
            }
        }
        // Another link, as for `youtu.be`. It is read once, and never followed further.
        if let Some(Read::Is(meaning)) = word("/urlEndpoint/url").map(read) {
            return Ok(meaning);
        }
        Ok(Meaning::Elsewhere)
    }

    /// Whether YouTube shows this video as a Short.
    ///
    /// # Errors
    /// [`Trouble::NotFound`] when there is no such video. See [`Trouble`] for the others.
    pub fn is_short(&self, id: &VideoId) -> Result<bool, Trouble> {
        let mut request = Request::get(format!("https://www.youtube.com/shorts/{}", id.as_str()));
        request.method = Method::Head;
        match self.fetch(Kind::Link, request)?.status {
            200 => Ok(true),
            303 => Ok(false),
            404 => Err(Trouble::NotFound),
            status => Err(changed("short", &format!("status {status}"))),
        }
    }
}

fn read(link: &str) -> Read {
    let link = link.trim();
    // `vnd.youtube:ID` and `youtube://www.youtube.com/...`: what pages use for "open in the app".
    let own = (link.strip_prefix("vnd.youtube:")).or_else(|| link.strip_prefix("youtube:"));
    if let Some(Ok(id)) = own.map(VideoId::new) {
        return Read::Is(Meaning::Video {
            id,
            at_seconds: None,
        });
    }
    let link = own.unwrap_or(link);
    let bare = (link.strip_prefix("https://"))
        .or_else(|| link.strip_prefix("http://"))
        .or_else(|| link.strip_prefix("//"))
        .unwrap_or(link);
    let bare = bare.split('#').next().unwrap_or_default();
    let (place, query) = bare.split_once('?').unwrap_or((bare, ""));
    let (host, path) = place.split_once('/').unwrap_or((place, ""));
    let host = host.to_ascii_lowercase();
    let value = |name: &str| {
        let pair = query
            .split('&')
            .filter_map(|pair| pair.split_once('='))
            .find(|(key, _)| *key == name);
        pair.map(|(_, value)| percent_decode_str(value).decode_utf8_lossy().into_owned())
    };
    let at_seconds = value("t")
        .or_else(|| value("start"))
        .and_then(|time| moment(&time));
    let video = |id: &str| match VideoId::new(id) {
        Ok(id) => Read::Is(Meaning::Video { id, at_seconds }),
        Err(_) => Read::Is(Meaning::Elsewhere),
    };
    let mut steps = path.split('/').filter(|step| !step.is_empty());
    let (one, two) = (steps.next(), steps.next());
    if host == "youtu.be" {
        return video(one.unwrap_or_default());
    }
    if ![
        "youtube.com",
        "www.youtube.com",
        "m.youtube.com",
        "music.youtube.com",
        "www.youtube-nocookie.com",
    ]
    .contains(&host.as_str())
    {
        return Read::Is(Meaning::Elsewhere);
    }
    match (one, two) {
        (Some("watch"), None) => video(&value("v").unwrap_or_default()),
        (Some("live" | "embed" | "v"), Some(id)) => video(id),
        (Some("shorts"), Some(id)) => {
            Read::Is(VideoId::new(id).map_or(Meaning::Elsewhere, Meaning::Short))
        }
        (Some("channel"), Some(id)) => {
            Read::Is(ChannelId::new(id).map_or(Meaning::Elsewhere, Meaning::Channel))
        }
        (Some("playlist"), None) => Read::Is(
            value("list")
                .and_then(|id| ListId::new(&id))
                .map_or(Meaning::Elsewhere, Meaning::Playlist),
        ),
        (None, _) | (Some("feed" | "results" | "watch"), _) => Read::Is(Meaning::Elsewhere),
        // `/@name`, `/c/name`, `/user/name` and `/name`. YouTube gets the address without what stands behind it.
        _ => Read::Name(format!("https://www.youtube.com/{path}")),
    }
}

/// `75`, `75s` or `1h2m3s`.
fn moment(text: &str) -> Option<u32> {
    let (mut all, mut number) = (0_u32, String::new());
    for c in text.chars() {
        let unit = match c {
            '0'..='9' => {
                number.push(c);
                continue;
            }
            'h' => 3600,
            'm' => 60,
            's' => 1,
            _ => return None,
        };
        all = all.checked_add(number.parse::<u32>().ok()?.checked_mul(unit)?)?;
        number.clear();
    }
    if number.is_empty() {
        Some(all)
    } else {
        all.checked_add(number.parse().ok()?)
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn video(at_seconds: Option<u32>) -> Read {
        Read::Is(Meaning::Video {
            id: VideoId::new("inv0001cloc").unwrap(),
            at_seconds,
        })
    }

    #[test]
    fn most_links_need_no_request() {
        for link in [
            "https://www.youtube.com/watch?v=inv0001cloc",
            "youtube.com/watch?list=PLinvented&v=inv0001cloc",
            "https://youtu.be/inv0001cloc?si=invented",
            "https://m.youtube.com/live/inv0001cloc",
            "https://www.youtube-nocookie.com/embed/inv0001cloc",
            "vnd.youtube:inv0001cloc",
            "vnd.youtube://www.youtube.com/watch?v=inv0001cloc",
            "youtube://youtu.be/inv0001cloc",
        ] {
            assert_eq!(read(link), video(None), "{link}");
        }
        assert_eq!(read("https://youtu.be/inv0001cloc?t=75"), video(Some(75)));
        assert_eq!(
            read("https://www.youtube.com/watch?v=inv0001cloc&t=1h2m3s"),
            video(Some(3723))
        );
        assert_eq!(
            read("https://www.youtube.com/watch?v=inv0001cloc&t=75s#x"),
            video(Some(75))
        );
        let list = ListId::new("PLinventedlist").unwrap();
        assert_eq!(
            read("https://www.youtube.com/playlist?list=PLinventedlist"),
            Read::Is(Meaning::Playlist(list))
        );
    }

    #[test]
    fn d46_a_link_to_a_short_is_that_one_short() {
        let short = Meaning::Short(VideoId::new("invs001reel").unwrap());
        assert_eq!(
            read("https://youtube.com/shorts/invs001reel?feature=share"),
            Read::Is(short)
        );
    }

    #[test]
    fn a_name_is_asked_for_without_its_tracking() {
        let name = Read::Name("https://www.youtube.com/@thequietkiln-invented".to_owned());
        assert_eq!(
            read("https://www.youtube.com/@thequietkiln-invented?si=invented"),
            name
        );
    }

    #[test]
    fn what_is_not_youtube_stays_elsewhere() {
        for link in [
            "https://example.org/watch?v=inv0001cloc",
            "https://www.youtube.com/",
            "nonsense",
            "",
            "https://youtu.be/",
        ] {
            assert_eq!(read(link), Read::Is(Meaning::Elsewhere), "{link}");
        }
    }
}
