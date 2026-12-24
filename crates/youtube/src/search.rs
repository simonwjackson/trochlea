//! Search, with the date and the length that somebody chose.

use base64::{Engine, engine::general_purpose::STANDARD};
use serde_json::json;
use trochlea_core::Trouble;

use crate::{
    cards::{Listed, Next, Reader},
    json::holds,
    queue::Kind,
    youtube::{YouTube, changed},
};

/// How old a result may be.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum When {
    Today,
    ThisWeek,
    ThisMonth,
    ThisYear,
}

/// How long a result may be.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Length {
    Under3Minutes,
    From3To20Minutes,
    Over20Minutes,
}

impl Length {
    const fn fits(self, seconds: u32) -> bool {
        // YouTube's own edges are not sharp, so a minute more or less is left alone.
        match self {
            Self::Under3Minutes => seconds < 240,
            Self::From3To20Minutes => 120 < seconds && seconds < 1260,
            Self::Over20Minutes => 1140 < seconds,
        }
    }
}

/// The filter is a small message in base64. It always asks for videos only: without that, half of a page is Shorts.
fn filter(when: Option<When>, length: Option<Length>) -> String {
    let mut inner = Vec::new();
    if let Some(when) = when {
        inner.extend([
            0x08,
            match when {
                When::Today => 2,
                When::ThisWeek => 3,
                When::ThisMonth => 4,
                When::ThisYear => 5,
            },
        ]);
    }
    inner.extend([0x10, 0x01]);
    if let Some(length) = length {
        inner.extend([
            0x18,
            match length {
                Length::Under3Minutes => 4,
                Length::From3To20Minutes => 5,
                Length::Over20Minutes => 2,
            },
        ]);
    }
    let mut message = vec![0x12, u8::try_from(inner.len()).unwrap_or_default()];
    message.extend(inner);
    STANDARD.encode(message)
}

impl YouTube {
    /// 20 videos, without Shorts. The next page keeps the filters.
    ///
    /// # Errors
    /// See [`Trouble`]. Nothing found is no error: the list is empty.
    pub fn search(
        &self,
        words: &str,
        when: Option<When>,
        length: Option<Length>,
        next: Option<&Next>,
    ) -> Result<Listed, Trouble> {
        let ask = match next {
            Some(next) => json!({ "continuation": next.token }),
            None => json!({ "query": words, "params": filter(when, length) }),
        };
        let answer = self.web(Kind::Search, "search", ask)?;
        let mut found = Reader {
            request: "search",
            now: self.now(),
            home: None,
        }
        .list(&answer)?;
        if found.cards.is_empty() && next.is_none() && !holds(&answer, "backgroundPromoRenderer") {
            return Err(changed("search", "no cards"));
        }
        if let Some(length) = length {
            found.cards.retain(|card| {
                card.video
                    .seconds
                    .is_none_or(|seconds| length.fits(seconds))
            });
        }
        Ok(found)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_filter_is_the_one_that_youtube_lists() {
        assert_eq!(
            filter(Some(When::ThisYear), Some(Length::Over20Minutes)),
            "EgYIBRABGAI="
        );
        assert_eq!(filter(None, None), "EgIQAQ==");
        assert_eq!(filter(None, Some(Length::From3To20Minutes)), "EgQQARgF");
        assert_eq!(filter(Some(When::ThisWeek), None), "EgQIAxAB");
        assert_eq!(
            filter(Some(When::ThisMonth), Some(Length::From3To20Minutes)),
            "EgYIBBABGAU="
        );
        assert_eq!(filter(None, Some(Length::Under3Minutes)), "EgQQARgE");
    }
}
