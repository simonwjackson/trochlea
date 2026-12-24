//! What YouTube places beside a video. Signed out, this is the only way to discover.

use serde_json::json;
use trochlea_core::{Trouble, VideoId};

use crate::{
    cards::{Listed, Next, Reader},
    json::first,
    queue::Kind,
    youtube::{YouTube, changed},
};

impl YouTube {
    /// 20 videos for each page. A missing or age-restricted video has none.
    ///
    /// # Errors
    /// See [`Trouble`].
    pub fn related(&self, id: &VideoId, next: Option<&Next>) -> Result<Listed, Trouble> {
        let reader = Reader {
            request: "related",
            now: self.now(),
            home: None,
        };
        if let Some(next) = next {
            return reader.list(&self.web(
                Kind::Related,
                "next",
                json!({ "continuation": next.token }),
            )?);
        }
        let answer = self.web(Kind::Related, "next", json!({ "videoId": id.as_str() }))?;
        let page = first(&answer, "twoColumnWatchNextResults")
            .ok_or_else(|| changed("related", "no page"))?;
        let Some(beside) = page.get("secondaryResults") else {
            return Ok(Listed::default());
        };
        let listed = reader.list(beside)?;
        if listed.cards.is_empty() {
            return Err(changed("related", "no cards"));
        }
        Ok(listed)
    }
}
