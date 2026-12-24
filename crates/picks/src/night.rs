//! Asks YouTube, step by step. Every answer is kept, and a step that has one is not asked again.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize, de::DeserializeOwned};
use trochlea_core::{Channel, ChannelId, Playable, Trouble, Video, VideoId};
use trochlea_youtube::{Card, Signal, YouTube};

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
    /// One request each: two feeds for each of [`FEEDS`] channels.
    Feeds,
    /// All others together, up to this many.
    Others(u32),
    /// Only what is known already.
    Nothing,
}

impl Limit {
    fn leaves_room(self, spent: Spent) -> bool {
        match self {
            Self::Feeds => (spent.feeds as usize) < 2 * FEEDS,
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

/// What was found for each thing that was asked about.
#[derive(Debug)]
pub(crate) struct Answers<'a, I, T> {
    pub found: Vec<(&'a I, T)>,
    /// Why others are missing, the last reason.
    pub trouble: Option<Trouble>,
    /// The rest was not asked, because it would have failed too.
    pub gave_up: bool,
}

/// Channels, each with its newest videos.
pub(crate) type Newest = Vec<(Channel, Vec<Card>)>;

/// Channels, each with what the feed of its streams shows.
pub(crate) type Signals = Vec<(Channel, Vec<Signal>)>;

/// What the feeds of the followed channels brought.
#[derive(Debug)]
pub(crate) struct Feeds {
    pub found: Newest,
    /// These got no answer.
    pub silent: Vec<Channel>,
    /// The server is down, so other feeds would not answer either.
    pub down: bool,
}

/// A missing feed is an answer: this channel has nothing of the kind.
fn when_there<T>(entries: Result<Vec<T>, Trouble>) -> Result<Option<Vec<T>>, Trouble> {
    match entries {
        Ok(entries) => Ok(Some(entries)),
        Err(Trouble::NotFound) => Ok(None),
        Err(trouble) => Err(trouble),
    }
}

fn silent<T>(channels: &[Channel], found: &[(&Channel, T)]) -> Vec<Channel> {
    let answered: BTreeSet<&ChannelId> = found.iter().map(|(channel, _)| &channel.id).collect();
    let silent = channels
        .iter()
        .filter(|channel| !answered.contains(&channel.id));
    silent.cloned().collect()
}

fn of_channels<T>(found: Vec<(&Channel, T)>) -> Vec<(Channel, T)> {
    let owned = found
        .into_iter()
        .map(|(channel, what)| (channel.clone(), what));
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
        Ok(Answers {
            found,
            trouble: last,
            gave_up: useless,
        })
    }

    /// The feeds of these channels.
    pub fn feeds(&mut self, channels: &[Channel]) -> Result<Feeds, Trouble> {
        let name = |channel: &Channel| format!("feed {}", channel.id.as_str());
        let answers = self.each(channels, Limit::Feeds, name, |youtube, channel| {
            when_there(youtube.feed(&channel.id))
        })?;
        let down = answers.gave_up;
        // One channel without a feed is usual. When most have none, YouTube moved them, and none of it is true.
        let without = answers
            .found
            .iter()
            .filter(|(_, cards)| cards.is_none())
            .count();
        let moved = without > 2 && without * 2 > answers.found.len();
        let found = answers
            .found
            .into_iter()
            .filter(|(_, cards)| !moved || cards.is_some());
        let found: Vec<_> = found
            .map(|(channel, cards)| (channel, cards.unwrap_or_default()))
            .collect();
        let silent = silent(channels, &found);
        Ok(Feeds {
            found: of_channels(found),
            silent,
            down,
        })
    }

    /// The feeds of the streams of these channels, and which channels did not answer. A channel that never streamed has
    /// an empty one.
    pub fn stream_feeds(
        &mut self,
        channels: &[Channel],
    ) -> Result<(Signals, Vec<Channel>), Trouble> {
        let name = |channel: &Channel| format!("signal {}", channel.id.as_str());
        let answers = self.each(channels, Limit::Feeds, name, |youtube, channel| {
            Ok(when_there(youtube.stream_feed(&channel.id))?.unwrap_or_default())
        })?;
        let silent = silent(channels, &answers.found);
        Ok((of_channels(answers.found), silent))
    }

    /// The same from the lists of the channels. They have a length, and only a rounded age.
    pub fn lists(&mut self, channels: &[Channel], limit: u32) -> Result<Newest, Trouble> {
        let name = |channel: &Channel| format!("list {}", channel.id.as_str());
        let answers = self.each(channels, Limit::Others(limit), name, |youtube, channel| {
            youtube.newest_in_list(&channel.id)
        })?;
        Ok(of_channels(answers.found))
    }

    /// For each neutral search, the channels that stand beside its first result.
    pub fn background(&mut self, limit: u32) -> Result<Vec<Vec<ChannelId>>, Trouble> {
        let answers = self.each(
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
        Ok(answers
            .found
            .into_iter()
            .map(|(_, channels)| channels)
            .collect())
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
