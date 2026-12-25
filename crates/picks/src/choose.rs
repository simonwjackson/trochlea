//! One night, from the followed channels to the finished set.

use std::{collections::BTreeMap, path::Path};

use jiff::ZonedDateTime;
use trochlea_core::{
    Channel, ChannelId, DailySet, Day, Pick, Playable, Trouble, VideoId,
    pick::{TWELVE, UNKNOWN_AT_LEAST},
};
use trochlea_youtube::{Card, YouTube};

use crate::{
    forget::keep_reasons,
    new_page::{NewPage, tonight},
    night::{Answers, Asking, Checked, Limit},
    past::{Past, Watched},
    plan::{self, BESIDE, CHECKS, ENOUGH, HISTORY, REQUESTS, Seed, Why},
    pool::{self, Found, Offer, Standing},
    progress::Progress,
    rank::{Ranking, Strongest},
    reads::Reads,
};

/// Which night it is, and who reads the page.
#[derive(Clone, Debug)]
pub struct Night {
    pub day: Day,
    /// Any moment of that day. Only its time zone counts, so a night that starts late chooses the same.
    pub now: ZonedDateTime,
    pub reads: Reads,
    /// The New page of the night before, so that this one asks only for streams that nobody knows. The first night has an
    /// empty one, and asks more. Keep it until the set of this night is in place: a night that goes on needs it again.
    pub before: NewPage,
}

/// So many of the videos he watched last say how much he watches a channel he follows.
const LATELY: usize = 100;
/// More videos of one channel make it no stronger.
const WATCHED_AT_MOST: usize = 3;

/// Chooses the twelve of a day, and the rest of it for endless mode.
///
/// `progress` is a folder for this night. A killed night goes on from it. It names videos he watched, so delete it
/// when the page is ready, and call [`crate::forget`] when he deletes a video before that.
///
/// # Errors
/// - [`Trouble::Offline`] at once. What the night has so far stays, and the next call goes on from there.
/// - What stopped YouTube, when nothing at all was found. After a refusal half-way the set is made of what there is.
/// - [`Trouble::Changed`] when YouTube answered and none of it could be read. Yesterday's page is better then.
/// - What the library says when it cannot be read.
pub fn choose(
    night: &Night,
    past: &impl Past,
    youtube: &YouTube,
    progress: &Path,
) -> Result<DailySet, Trouble> {
    let mut asking = Asking::new(youtube, Progress::open(progress, night.day));
    let watched = past.watched(HISTORY)?;
    let new = tonight(night, past, &mut asking)?;
    let background = asking.background(REQUESTS)?;

    let mut newest: Vec<_> = new
        .videos
        .iter()
        .map(|(channel, cards)| (channel.clone(), names(cards)))
        .collect();
    if watched.len() + newest.iter().map(|(_, videos)| videos.len()).sum::<usize>() < ENOUGH {
        // A feed has fifteen videos, and that is little for somebody who follows one channel. Its list has a hundred.
        for (channel, cards) in asking.lists(&new.followed, REQUESTS - CHECKS)? {
            add(&mut newest, channel, names(&cards));
        }
    }
    let seeds = plan::seeds(&watched, &newest, &new.turn, BESIDE, night.day);
    // He may delete a video while the night runs. Then nothing more is written about it (D31).
    let gone = |seed: &Seed| match seed.why {
        Why::Watched { .. } => Ok(!past.is_done_with(&seed.video)?),
        Why::Follows { .. } => Ok(false),
    };
    let Answers {
        found: beside,
        trouble,
        ..
    } = asking.each(
        &seeds,
        Limit::Others(REQUESTS - CHECKS),
        |seed| format!("beside {}", seed.video.as_str()),
        |youtube, seed| {
            if gone(seed)? {
                return Err(Trouble::NotFound);
            }
            let cards = youtube.related(&seed.video, None)?.cards;
            if gone(seed)? {
                Err(Trouble::NotFound)
            } else {
                Ok(cards)
            }
        },
    )?;
    if beside.is_empty()
        && let Some(trouble @ Trouble::Changed { .. }) = trouble
    {
        return Err(trouble);
    }

    let found = Found {
        day: night.day,
        reads: &night.reads,
        followed: &standings(&new.followed, &watched),
        new: &new.cards(),
        beside: &beside,
        background: &background,
    };
    let mut ranking = Ranking::new(pool::groups(&found, past)?, found.sources());
    let twelve = twelve(night, &mut ranking, &mut asking)?;
    if twelve.is_empty() {
        // Without a followed channel and without a history there is nothing to start from (D44).
        return Err(trouble.unwrap_or(Trouble::NotFound));
    }
    let more = if past.is_endless()? {
        rest(&mut ranking)
    } else {
        Vec::new()
    };
    let mut set = DailySet {
        day: night.day,
        twelve,
        more,
    };
    keep_reasons(&mut set, |watched| past.is_done_with(watched))?;
    let spent = asking.spent();
    tracing::info!(
        feeds = spent.feeds,
        others = spent.others,
        twelve = set.twelve.len(),
        more = set.more.len(),
        "the day is chosen"
    );
    Ok(set)
}

/// Puts more videos of a channel behind those that are known.
fn add(
    newest: &mut Vec<(Channel, Vec<(VideoId, String)>)>,
    channel: Channel,
    more: Vec<(VideoId, String)>,
) {
    match newest.iter_mut().find(|(known, _)| known.id == channel.id) {
        Some((_, videos)) => {
            for video in more {
                if videos.iter().all(|known| known.0 != video.0) {
                    videos.push(video);
                }
            }
        }
        None => newest.push((channel, more)),
    }
}

fn names(cards: &[Card]) -> Vec<(VideoId, String)> {
    cards
        .iter()
        .map(|card| (card.video.id.clone(), card.video.title.clone()))
        .collect()
}

/// How much he watched lately of each channel he follows. What an export says counts as one video, however much it is
/// (D53).
fn standings(followed: &[Channel], watched: &[Watched]) -> BTreeMap<ChannelId, Standing> {
    let mut counts = BTreeMap::<&ChannelId, usize>::new();
    for (video, channel) in watched
        .iter()
        .take(LATELY)
        .filter_map(|video| Some((video, &video.channel.as_ref()?.id)))
    {
        let count = counts.entry(channel).or_default();
        *count = if video.here {
            *count + 1
        } else {
            (*count).max(1)
        };
    }
    let standing = |channel: &Channel| {
        let count = counts
            .get(&channel.id)
            .copied()
            .unwrap_or_default()
            .min(WATCHED_AT_MOST);
        Standing::Followed {
            watched: u32::try_from(count).unwrap_or_default(),
        }
    };
    followed
        .iter()
        .map(|channel| (channel.id.clone(), standing(channel)))
        .collect()
}

/// The strongest first, one for each channel, and at least four from channels he does not follow (D11).
fn twelve(night: &Night, ranking: &mut Ranking, asking: &mut Asking) -> Result<Vec<Pick>, Trouble> {
    let (mut twelve, mut unknown) = (Vec::new(), 0);
    while twelve.len() < TWELVE {
        let kept_for_unknown = UNKNOWN_AT_LEAST.saturating_sub(unknown);
        // When the unknown ones run out, followed channels take the places: a full page is better than an empty place.
        let only_unknown = TWELVE - twelve.len() <= kept_for_unknown && ranking.has_unknown();
        let Some(strongest) = ranking.strongest(only_unknown) else {
            break;
        };
        let place = strongest.place;
        match look(night, &strongest, asking)? {
            Some(pick) => {
                tracing::debug!(place = twelve.len() + 1, votes = strongest.strength, standing = ?strongest.standing, video = pick.video.id.as_str(), "picked");
                unknown += usize::from(matches!(strongest.standing, Standing::Unknown(_)));
                twelve.push(pick);
                ranking.take(place);
            }
            None => ranking.leave_out(place),
        }
    }
    Ok(twelve)
}

/// Reads the page of a video. Nothing when it does not play, or is not what its card said.
fn look(
    night: &Night,
    strongest: &Strongest,
    asking: &mut Asking,
) -> Result<Option<Pick>, Trouble> {
    let Offer {
        video,
        playable,
        reason,
        unsure,
        ..
    } = strongest.offer.clone();
    let (video, playable) = match asking.check(&video.id)? {
        Some(Checked::Gone) => return Ok(None),
        // The title of the card stays: the page may have it in another language.
        Some(Checked::There {
            video: page,
            playable,
        }) => (
            trochlea_core::Video {
                title: video.title,
                ..page
            },
            playable,
        ),
        // Nobody could look. It stays, and its card is all that is known.
        None => (video, playable),
    };
    let fits = match strongest.standing {
        Standing::Unknown(_) => pool::suits(&video, playable, &night.reads),
        Standing::Followed { .. } => {
            playable != Playable::No
                && unsure.is_none_or(|unsure| {
                    let exactly = video.published.map(|at| pool::is_in(unsure.window, at));
                    exactly.unwrap_or(unsure.likely)
                })
        }
    };
    Ok(fits.then_some(Pick {
        video,
        reason,
        playable,
    }))
}

/// Everything else of the day, in order (D13). Nobody looked at these pages: the player finds out.
fn rest(ranking: &mut Ranking) -> Vec<Pick> {
    let mut more = Vec::new();
    loop {
        while let Some(Strongest { place, offer, .. }) = ranking.strongest(false) {
            if offer.unsure.is_none_or(|unsure| unsure.likely) {
                more.push(Pick {
                    video: offer.video,
                    reason: offer.reason,
                    playable: offer.playable,
                });
            }
            ranking.take(place);
        }
        if !ranking.again() {
            return more;
        }
    }
}
