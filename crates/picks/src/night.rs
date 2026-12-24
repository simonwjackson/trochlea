//! Asks YouTube, step by step. Every answer is kept, and a step that has one is not asked again.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize, de::DeserializeOwned};
use trochlea_core::{Channel, ChannelId, Playable, Trouble, Video, VideoId};
use trochlea_youtube::{Card, YouTube};

use crate::{
    plan::{FEEDS, REQUESTS},
    progress::{Progress, Spent},
};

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
/// How many requests one step can take: a search and what stands beside its first video, or a page and then the player
/// alone.
const STEP: u32 = 2;
/// After so many failures one after the other, the rest would fail too.
const FAILURES: u32 = 3;

/// What the page of a pick said.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum Checked {
    There { video: Video, playable: Playable },
    Gone,
}

/// What a step counts for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Limit {
    /// One request each, up to [`FEEDS`].
    Feeds,
    /// All others together, up to this many.
    Others(u32),
    /// Only what is known already.
    Nothing,
}

impl Limit {
    fn leaves_room(self, spent: Spent) -> bool {
        match self {
            Self::Feeds => (spent.feeds as usize) < FEEDS,
            Self::Others(limit) => spent.others + STEP <= limit,
            Self::Nothing => false,
        }
    }

    const fn spent(self, asked: u32) -> Spent {
        match self {
            Self::Feeds => Spent {
                feeds: asked,
                others: 0,
            },
            Self::Others(_) | Self::Nothing => Spent {
                feeds: 0,
                others: asked,
            },
        }
    }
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

/// Channels, each with its newest videos.
pub(crate) type Newest = Vec<(Channel, Vec<Card>)>;

fn of_channels(found: Vec<(&Channel, Vec<Card>)>) -> Newest {
    let owned = found
        .into_iter()
        .map(|(channel, cards)| (channel.clone(), cards));
    owned.collect()
}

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
    pub const fn spent(&self) -> Spent {
        self.progress.spent
    }

    /// One step: from the progress, or from YouTube.
    ///
    /// Without a network nothing else works either, so that ends the night. It goes on later from here.
    fn step<T>(
        &mut self,
        name: &str,
        limit: Limit,
        ask: impl FnOnce(&YouTube) -> Result<T, Trouble>,
    ) -> Result<Result<T, Missed>, Trouble>
    where
        T: Serialize + DeserializeOwned,
    {
        if let Some(known) = self.progress.get(name) {
            return Ok(Ok(known));
        }
        if !limit.leaves_room(self.spent()) {
            return Ok(Err(Missed::Rest(None)));
        }
        let before = self.youtube.asked();
        let answer = ask(&self.youtube);
        let spent = limit.spent(self.youtube.asked() - before);
        match answer {
            Ok(got) => {
                self.failures = 0;
                self.progress.keep(name, spent, &got);
                Ok(Ok(got))
            }
            Err(Trouble::Offline) => Err(Trouble::Offline),
            Err(trouble) => {
                self.progress.count(spent);
                // Something that is not there says nothing about the next one.
                self.failures += u32::from(trouble != Trouble::NotFound);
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
        limit: Limit,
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
            let limit = if useless { Limit::Nothing } else { limit };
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

    /// The feeds of these channels. The second list are those that got no answer.
    pub fn feeds(&mut self, channels: &[Channel]) -> Result<(Newest, Vec<Channel>), Trouble> {
        let name = |channel: &Channel| format!("feed {}", channel.id.as_str());
        let (found, _) = self.each(channels, Limit::Feeds, name, |youtube, channel| {
            match youtube.feed(&channel.id) {
                Ok(cards) => Ok(Some(cards)),
                // A channel without long videos has no feed.
                Err(Trouble::NotFound) => Ok(None),
                Err(trouble) => Err(trouble),
            }
        })?;
        // One channel without a feed is usual. When most have none, YouTube moved them, and none of it is true.
        let without = found.iter().filter(|(_, cards)| cards.is_none()).count();
        let moved = without > 2 && without * 2 > found.len();
        let found: Vec<_> = found
            .into_iter()
            .filter(|(_, cards)| !moved || cards.is_some())
            .collect();
        let answered: BTreeSet<&ChannelId> = found.iter().map(|(channel, _)| &channel.id).collect();
        let silent = channels
            .iter()
            .filter(|channel| !answered.contains(&channel.id));
        let silent = silent.cloned().collect();
        let newest = found
            .into_iter()
            .map(|(channel, cards)| (channel.clone(), cards.unwrap_or_default()));
        Ok((newest.collect(), silent))
    }

    /// The same from the lists of the channels. They have a length, and only a rounded age.
    pub fn lists(&mut self, channels: &[Channel], limit: u32) -> Result<Newest, Trouble> {
        let name = |channel: &Channel| format!("list {}", channel.id.as_str());
        let (found, _) = self.each(channels, Limit::Others(limit), name, |youtube, channel| {
            youtube.newest_in_list(&channel.id)
        })?;
        Ok(of_channels(found))
    }

    pub fn streams(&mut self, channels: &[Channel], limit: u32) -> Result<Newest, Trouble> {
        let name = |channel: &Channel| format!("streams {}", channel.id.as_str());
        let (found, _) = self.each(channels, Limit::Others(limit), name, |youtube, channel| {
            youtube.finished_streams(&channel.id)
        })?;
        Ok(of_channels(found))
    }

    /// For each neutral search, the channels that stand beside its first result.
    pub fn background(&mut self, limit: u32) -> Result<Vec<Vec<ChannelId>>, Trouble> {
        let (found, _) = self.each(
            &NEUTRAL,
            Limit::Others(limit),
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
        let step = self.step(
            &format!("check {}", video.as_str()),
            Limit::Others(REQUESTS),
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
