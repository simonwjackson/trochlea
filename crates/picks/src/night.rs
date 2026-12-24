//! Asks YouTube, step by step. Every answer is kept, and a step that has one is not asked again.

use serde::{Deserialize, Serialize, de::DeserializeOwned};
use trochlea_core::{Channel, ChannelId, Playable, Trouble, Video, VideoId};
use trochlea_youtube::{Card, YouTube};

use crate::{plan::REQUESTS, progress::Progress};

/// Searches that say nothing about him. What YouTube places beside their results, it places beside everything.
const NEUTRAL: [&str; 8] = [
    "news today",
    "official music video",
    "football highlights",
    "easy dinner recipe",
    "minecraft",
    "makeup tutorial",
    "car review",
    "workout at home",
];
/// How many requests one step can take: a feed and then the list, or a page and then the player alone.
const STEP: u32 = 2;
/// After so many failures one after the other, the rest would fail too.
const FAILURES: u32 = 3;

/// What the page of a pick said.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum Checked {
    There { video: Video, playable: Playable },
    Gone,
}

/// Something could not be asked. The night goes on without it, but it remembers why.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Missed {
    /// The next one may work.
    One(Trouble),
    /// The rest of this kind will not work tonight, or there are no requests left.
    Rest(Option<Trouble>),
}

/// What was found for each thing that was asked about, and the last trouble.
type Answers<'a, I, T> = (Vec<(&'a I, T)>, Option<Trouble>);

#[derive(Debug)]
pub(crate) struct Asking {
    youtube: YouTube,
    progress: Progress,
    failures: u32,
}

impl Asking {
    pub fn new(youtube: &YouTube, progress: Progress) -> Self {
        Self {
            youtube: youtube.for_the_night(),
            progress,
            failures: 0,
        }
    }

    /// How many requests this night sent, also before it was killed.
    pub const fn asked(&self) -> u32 {
        self.progress.asked
    }

    /// One step: from the progress, or from YouTube.
    ///
    /// Without a network nothing else works either, so that ends the night. It goes on later from here.
    fn step<T>(
        &mut self,
        name: &str,
        limit: u32,
        ask: impl FnOnce(&YouTube) -> Result<T, Trouble>,
    ) -> Result<Result<T, Missed>, Trouble>
    where
        T: Serialize + DeserializeOwned,
    {
        if let Some(known) = self.progress.get(name) {
            return Ok(Ok(known));
        }
        if self.asked() + STEP > limit {
            return Ok(Err(Missed::Rest(None)));
        }
        let before = self.youtube.asked();
        let answer = ask(&self.youtube);
        let asked = self.youtube.asked() - before;
        match answer {
            Ok(got) => {
                self.failures = 0;
                self.progress.keep(name, asked, &got);
                Ok(Ok(got))
            }
            Err(Trouble::Offline) => Err(Trouble::Offline),
            Err(trouble) => {
                self.progress.asked += asked;
                self.failures += 1;
                tracing::info!(%trouble, "a step of the night failed");
                let rest = matches!(trouble, Trouble::Refused { .. }) || self.failures >= FAILURES;
                Ok(Err(if rest {
                    Missed::Rest(Some(trouble))
                } else {
                    Missed::One(trouble)
                }))
            }
        }
    }

    /// The same step for each of these, until the rest is of no use. Gives what was found, and the last trouble.
    pub fn each<'a, I, T>(
        &mut self,
        items: &'a [I],
        limit: u32,
        name: impl Fn(&I) -> String,
        ask: impl Fn(&YouTube, &I) -> Result<T, Trouble>,
    ) -> Result<Answers<'a, I, T>, Trouble>
    where
        T: Serialize + DeserializeOwned,
    {
        let (mut found, mut last) = (Vec::new(), None);
        self.failures = 0;
        let mut useless = false;
        for item in items {
            // What an earlier start of this night has is used, also after a refusal in this one.
            let limit = if useless { 0 } else { limit };
            match self.step(&name(item), limit, |youtube| ask(youtube, item))? {
                Ok(got) => found.push((item, got)),
                Err(Missed::One(trouble)) => last = Some(trouble),
                Err(Missed::Rest(trouble)) => {
                    last = trouble.or(last);
                    useless = true;
                }
            }
        }
        Ok((found, last))
    }

    pub fn new_videos(
        &mut self,
        channels: &[Channel],
        limit: u32,
    ) -> Result<Vec<(Channel, Vec<Card>)>, Trouble> {
        let (found, _) = self.each(
            channels,
            limit,
            |channel| format!("new {}", channel.id.as_str()),
            |youtube, channel| youtube.new_videos(&channel.id),
        )?;
        Ok(found
            .into_iter()
            .map(|(channel, cards)| (channel.clone(), cards))
            .collect())
    }

    pub fn streams(
        &mut self,
        channels: &[Channel],
        limit: u32,
    ) -> Result<Vec<(Channel, Vec<Card>)>, Trouble> {
        let name = |channel: &Channel| format!("streams {}", channel.id.as_str());
        let (found, _) = self.each(channels, limit, name, |youtube, channel| {
            youtube.finished_streams(&channel.id)
        })?;
        Ok(found
            .into_iter()
            .map(|(channel, cards)| (channel.clone(), cards))
            .collect())
    }

    /// For each neutral search, the channels that stand beside its first result.
    pub fn background(&mut self, limit: u32) -> Result<Vec<Vec<ChannelId>>, Trouble> {
        let (found, _) = self.each(
            &NEUTRAL,
            limit,
            |words| format!("neutral {words}"),
            |youtube, words| {
                let first = youtube
                    .search(words, None, None, None)?
                    .cards
                    .into_iter()
                    .next();
                let Some(first) = first else {
                    return Ok(Vec::new());
                };
                Ok(youtube
                    .related(&first.video.id, None)?
                    .cards
                    .into_iter()
                    .map(|card| card.video.channel.id)
                    .collect())
            },
        )?;
        Ok(found.into_iter().map(|(_, channels)| channels).collect())
    }

    /// The page of a pick. `None` when nobody could look: the pick stays, and nobody knows whether it plays.
    pub fn check(&mut self, video: &VideoId) -> Result<Option<Checked>, Trouble> {
        let step =
            self.step(
                &format!("check {}", video.as_str()),
                REQUESTS,
                |youtube| match youtube.video(video) {
                    Ok(known) => Ok(Checked::There {
                        video: known.video,
                        playable: known.playable,
                    }),
                    Err(Trouble::NotFound) => Ok(Checked::Gone),
                    Err(trouble) => Err(trouble),
                },
            )?;
        Ok(step.ok())
    }
}
