//! What stands on the first page: up to twelve videos, and in endless mode the next ones (D11, D13). "More like this"
//! looks the same (D54).

use jiff::ZonedDateTime;
use trochlea_core::{Playable, Reason, Video};

use super::{Notice, act::Act, lists::named, sentences};
use crate::{
    layout::{self, shorten},
    messages::{self, Deed, Offer, Offered, Picture, Refusal},
    pieces::Mark,
    words::{clock, day_in_a_sentence, spoken},
};

/// A page has at most this many videos (D11).
pub const TWELVE: usize = 12;

/// A video on the first page.
#[derive(Clone, Debug, PartialEq)]
pub struct Choice {
    /// Its words and what is known of its picture, for the layout.
    pub shape: layout::Shape,
    pub picture: Option<Picture>,
    pub watched: bool,
    /// What stands on the plate: Play, or Undo.
    pub mark: Option<Mark>,
    pub label: String,
    pub act: Act,
    /// "Not for me", and one step further: nothing more from its channel.
    pub refuse: Option<Act>,
    /// He refused the channel too.
    pub whole_channel: bool,
    /// What a screen reader says of the picture.
    pub spoken: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Choices {
    /// The first page, and in endless mode the next ones. None of them is empty.
    pub pages: Vec<Vec<Choice>>,
    /// Counted through all pages.
    pub lit: usize,
    /// What stands under the last page in endless mode.
    pub last: Option<String>,
    /// Nothing plays, so Play has no light.
    pub offline: bool,
}

impl Choices {
    pub fn all(&self) -> impl Iterator<Item = &Choice> {
        self.pages.iter().flatten()
    }
}

/// Why he sees it. It names what led to the video.
fn why(reason: &Reason) -> String {
    match reason {
        Reason::NewFromFollowed => "New from this channel".to_owned(),
        Reason::BesideFollowed { channels } => channels.first().map_or_else(
            || "Because of a channel you follow".to_owned(),
            |name| format!("Because you follow {name}"),
        ),
        Reason::BesideWatched { videos } => videos.first().map_or_else(
            // He deleted all of them from his history, so nothing may say what they were (D31).
            || "Because of something you watched".to_owned(),
            |video| format!("Because you watched {}", shorten(&video.title)),
        ),
    }
}

/// What the layout needs to know of a picture that is not there yet: its shape, and that every part matters alike.
fn unknown() -> layout::Picture {
    layout::Picture {
        size: (1280, 720),
        faces: Vec::new(),
        words: Vec::new(),
        middle: (0.5, 0.5),
        own: layout::Area {
            left: 0.0,
            top: 0.0,
            right: 1.0,
            bottom: 1.0,
        },
        matters: Vec::new(),
    }
}

/// `done`: what he did a moment ago, and can still undo.
fn choice(offer: &Offer, done: &[Deed]) -> Choice {
    let Offer {
        pick,
        picture,
        state,
    } = offer;
    let (video, channel) = (&pick.video, &pick.video.channel);
    let title = shorten(&video.title);
    let of_video = Deed::Refuse(Refusal::Video(video.clone()));
    let of_channel = Deed::Refuse(Refusal::Channel(channel.clone()));
    let whole_channel = done.contains(&of_channel);
    let refused = *state == Offered::Refused || done.contains(&of_video) || whole_channel;
    let browser = matches!(pick.playable, Playable::OnlyInBrowser | Playable::No);
    let known = picture
        .as_ref()
        .map_or_else(unknown, |picture| picture.known.clone());
    let shape = |who: String, why: String, act: String, state: layout::State| layout::Shape {
        title: video.title.clone(),
        who,
        why,
        act,
        refuse: (state != layout::State::Refused).then(|| "Not for me".to_owned()),
        state,
        picture: known.clone(),
    };
    let common = Choice {
        shape: shape(
            channel.name.clone(),
            if *state == Offered::PutAway {
                "You put this away".to_owned()
            } else {
                why(&pick.reason)
            },
            video.seconds.map_or_else(|| "Play".to_owned(), clock),
            layout::State::Plain,
        ),
        picture: picture.clone(),
        watched: matches!(state, Offered::Watched | Offered::PutAway),
        mark: Some(Mark::Play),
        label: video.seconds.map_or_else(
            || format!("Play: {title}"),
            |all| format!("Play, {}: {title}", spoken(all)),
        ),
        act: Act::Watch(video.clone()),
        refuse: Some(Act::Do(of_video.clone())),
        whole_channel: false,
        spoken: format!("{title}, {}", channel.name),
    };
    if refused {
        return Choice {
            shape: shape(
                if named(channel) {
                    format!("Nothing more from {}", channel.name)
                } else {
                    "Not for you".to_owned()
                },
                String::new(),
                "Undo".to_owned(),
                layout::State::Refused,
            ),
            watched: false,
            mark: None,
            label: format!("Undo: not for me, {title}"),
            act: undo(video, done, whole_channel.then_some(of_channel.clone())),
            // One step further than this video.
            refuse: (!whole_channel && named(channel)).then_some(Act::Do(of_channel)),
            whole_channel,
            spoken: format!("{title}, {}, not for you", channel.name),
            ..common
        };
    }
    if browser {
        let length = video.seconds.map_or_else(|| "Browser".to_owned(), clock);
        return Choice {
            shape: shape(
                channel.name.clone(),
                "Opens in the browser".to_owned(),
                length,
                layout::State::Browser,
            ),
            mark: Some(Mark::Away),
            label: format!("Open in the browser: {title}"),
            act: Act::Browser(video.id.clone()),
            ..common
        };
    }
    common
}

/// One step back. What he did long ago is taken back like any refusal, so "Undo" never stands there for nothing.
fn undo(video: &Video, done: &[Deed], channel: Option<Deed>) -> Act {
    let of_video = Deed::Refuse(Refusal::Video(video.clone()));
    match channel {
        Some(deed) => Act::Undo(deed),
        None if done.contains(&of_video) => Act::Undo(of_video),
        None => Act::Do(Deed::TakeBack(Refusal::Video(video.clone()))),
    }
}

/// `endless`: whether a line at the end says that the day has no more.
pub(super) fn choices(
    (twelve, more): (&[Offer], &[Offer]),
    lit: usize,
    done: &[Deed],
    (endless, offline): (bool, bool),
) -> Choices {
    let page = |offers: &[Offer]| -> Vec<Choice> {
        offers.iter().map(|offer| choice(offer, done)).collect()
    };
    let pages: Vec<_> = twelve
        .chunks(TWELVE)
        .chain(more.chunks(TWELVE))
        .map(page)
        .collect();
    let all: usize = pages.iter().map(Vec::len).sum();
    Choices {
        pages,
        lit: lit.min(all.saturating_sub(1)),
        last: endless.then(|| "That was everything for today".to_owned()),
        offline,
    }
}

/// One small line above the first page.
pub(super) fn notice(notice: &messages::Notice, now: &ZonedDateTime) -> Notice {
    let line = |text: &str, more: &str| Notice {
        text: text.to_owned(),
        more: Some(more.to_owned()),
        act: None,
    };
    match notice {
        messages::Notice::Offline => line("No network", "Videos play when it is back"),
        messages::Notice::NextIsBeingChosen => {
            line("Today’s page is almost ready", "This is yesterday’s")
        }
        messages::Notice::NextWaitsForCharger => {
            line("Today’s page waits for the charger", "This is yesterday’s")
        }
        messages::Notice::NextIsReady => Notice {
            text: "Today’s page is ready".to_owned(),
            more: None,
            act: Some(("Show it".to_owned(), Act::ShowToday)),
        },
        messages::Notice::Restored { copy } => line(
            "Your library was damaged",
            &format!("The copy from {} is in use", day_in_a_sentence(*copy, now)),
        ),
        messages::Notice::Trouble(trouble) => {
            let sentences::Sentence { what, next } = sentences::of_a_page(trouble, now);
            line(&what, next.trim_end_matches('.'))
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use trochlea_core::{Channel, ChannelId, Named, Pick, VideoId};

    fn offer(state: Offered, playable: Playable) -> Offer {
        let channel = Channel {
            id: ChannelId::new("UCabcdefghijklmnopqrstuv").unwrap(),
            name: "Odd Little Buildings".to_owned(),
        };
        Offer {
            pick: Pick {
                video: Video {
                    id: VideoId::new("invented-01").unwrap(),
                    title: "People Used to Live in This Elephant".to_owned(),
                    channel,
                    seconds: Some(3858),
                    published: None,
                    was_live: false,
                },
                reason: Reason::NewFromFollowed,
                playable,
            },
            picture: None,
            state,
        }
    }

    fn deeds(offer: &Offer) -> (Deed, Deed) {
        let video = &offer.pick.video;
        (
            Deed::Refuse(Refusal::Video(video.clone())),
            Deed::Refuse(Refusal::Channel(video.channel.clone())),
        )
    }

    #[test]
    fn r2_not_for_me_can_be_undone_step_by_step() {
        let waiting = offer(Offered::Waiting, Playable::Yes);
        let (video, channel) = deeds(&waiting);
        let before = choice(&waiting, &[]);
        assert_eq!(before.refuse, Some(Act::Do(video.clone())));
        assert_eq!(before.shape.refuse.as_deref(), Some("Not for me"));

        // At once, before the app has answered.
        let refused = choice(&waiting, std::slice::from_ref(&video));
        assert_eq!(refused.shape.act, "Undo");
        assert_eq!(refused.act, Act::Undo(video));
        assert_eq!(refused.shape.who, "Nothing more from Odd Little Buildings");
        assert_eq!(refused.refuse, Some(Act::Do(channel.clone())));

        let told = offer(Offered::Refused, Playable::Yes);
        let further = choice(&told, std::slice::from_ref(&channel));
        assert!(further.whole_channel && further.refuse.is_none());
        assert_eq!(further.act, Act::Undo(channel));
    }

    #[test]
    fn r2_a_video_refused_long_ago_can_still_be_taken_back() {
        let told = offer(Offered::Refused, Playable::Yes);
        let video = told.pick.video.clone();
        let deed = Deed::TakeBack(Refusal::Video(video));
        assert_eq!(choice(&told, &[]).act, Act::Do(deed));
    }

    #[test]
    fn d43_a_video_that_he_put_away_stays_dark_and_still_plays() {
        let choice = choice(&offer(Offered::PutAway, Playable::Yes), &[]);
        assert!(choice.watched && choice.shape.why == "You put this away");
        assert!(matches!(choice.act, Act::Watch(_)));
        assert_eq!(choice.shape.refuse.as_deref(), Some("Not for me"));
    }

    #[test]
    fn d49_what_needs_an_account_opens_in_the_browser_and_says_so() {
        let choice = choice(&offer(Offered::Waiting, Playable::OnlyInBrowser), &[]);
        assert_eq!(choice.shape.why, "Opens in the browser");
        assert_eq!(choice.shape.state, layout::State::Browser);
        assert!(matches!(choice.act, Act::Browser(_)));
        assert_eq!(choice.shape.act, "1:04:18");
    }

    #[test]
    fn d31_a_reason_never_names_what_he_deleted() {
        let named = Named {
            id: VideoId::new("invented-02").unwrap(),
            title: "Not Every Bee Makes Honey | Small Hairy Things".to_owned(),
        };
        let watched = |videos| why(&Reason::BesideWatched { videos });
        assert_eq!(
            watched(vec![named]),
            "Because you watched Not Every Bee Makes Honey"
        );
        assert_eq!(watched(Vec::new()), "Because of something you watched");
    }

    #[test]
    fn d13_only_endless_mode_goes_on_and_says_when_the_day_is_over() {
        let offers = vec![offer(Offered::Waiting, Playable::Yes); 40];
        let (twelve, more) = offers.split_at(12);
        let endless = choices((twelve, more), 50, &[], (true, false));
        let sizes: Vec<_> = endless.pages.iter().map(Vec::len).collect();
        assert_eq!(sizes, [12, 12, 12, 4]);
        assert_eq!((endless.lit, endless.last.is_some()), (39, true));
        let day = choices((twelve, &[]), 3, &[], (false, false));
        assert_eq!((day.pages.len(), day.lit, day.last), (1, 3, None));
    }
}
