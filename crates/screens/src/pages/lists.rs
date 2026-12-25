//! What stands in New, History, Search, on the page of a channel and in a playlist.

use jiff::ZonedDateTime;
use trochlea_core::{Channel, Playable, Trouble, VideoId};

use super::{
    act::{Act, Filter as FilterKind, Place},
    sentences::{Sentence, of_a_page},
};
use crate::{
    layout::shorten,
    list::{Away, Content, Ending, Filter, Follow, Head, Item, Name, Nothing, State, Way},
    messages::{Deed, Length, More, Row, Search, Seen, When},
    pieces::Mark,
    words::{age, clock, day, left, spoken},
};

/// What a row needs to know beside itself.
#[derive(Clone, Copy, Debug)]
pub(super) struct Showing<'a> {
    pub now: &'a ZonedDateTime,
    /// What he did a moment ago, and can still undo.
    pub done: &'a [Deed],
    /// He pressed "Remove" once.
    pub sure: Option<&'a VideoId>,
}

/// Which list it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Kind {
    New,
    History,
    Search,
    Channel,
    Playlist,
}

/// A video from an export may have no channel. Then nothing leads there, and nobody can be followed.
pub(super) fn named(channel: &Channel) -> bool {
    !channel.name.trim().is_empty()
}

pub(super) fn follow(channel: &Channel, follows: bool) -> Follow<Act> {
    let name = &channel.name;
    let (text, label, deed) = if follows {
        (
            "Following",
            format!("Unfollow {name}"),
            Deed::Unfollow(channel.clone()),
        )
    } else {
        (
            "Follow",
            format!("Follow {name}"),
            Deed::Follow(channel.clone()),
        )
    };
    Follow {
        on: follows,
        text: text.to_owned(),
        label,
        act: Act::Do(deed),
    }
}

fn item(row: &Row, kind: Kind, showing: &Showing) -> Item<Act> {
    let Row { video, at, .. } = row;
    let put_away = Deed::PutAway(video.id.clone());
    let state = match row.seen {
        _ if showing.done.contains(&put_away) => State::PutAway,
        Seen::Halfway { place } if kind == Kind::History => State::Halfway(
            video
                .seconds
                .map_or(0.5, |all| f64::from(place) / f64::from(all.max(1)))
                .clamp(0.0, 1.0),
        ),
        Seen::Watched if kind == Kind::History => State::Watched,
        _ => State::Plain,
    };
    let when = match (kind, row.seen) {
        (Kind::History, Seen::Halfway { place }) => video
            .seconds
            .map_or_else(String::new, |all| left(all, place)),
        // An export does not always say when.
        (Kind::History, _) => at.map_or_else(|| "Earlier".to_owned(), |at| day(at, showing.now)),
        (Kind::New, _) => at.map_or_else(String::new, |at| day(at, showing.now)),
        (Kind::Search | Kind::Channel, _) => at.map_or_else(String::new, |at| age(at, showing.now)),
        (Kind::Playlist, _) => String::new(),
    };
    let away = match (kind, state) {
        (Kind::New, State::PutAway) => None,
        (Kind::New, _) => Some(Away {
            text: "Put away".to_owned(),
            sure: false,
            act: Act::Do(put_away.clone()),
        }),
        (Kind::History, _) if showing.sure == Some(&video.id) => Some(Away {
            text: "Remove for good".to_owned(),
            sure: true,
            act: Act::Forget(video.id.clone()),
        }),
        (Kind::History, _) => Some(Away {
            text: "Remove".to_owned(),
            sure: false,
            act: Act::AreYouSure(video.id.clone()),
        }),
        _ => None,
    };
    let title = shorten(&video.title).to_owned();
    Item {
        by: if kind == Kind::Channel {
            String::new()
        } else {
            video.channel.name.clone()
        },
        when,
        play: if state == State::PutAway {
            Way {
                text: "Undo".to_owned(),
                mark: None,
                label: format!("Undo: put away {title}"),
                act: Act::Undo(put_away),
            }
        } else {
            play(row, &title)
        },
        channel: named(&video.channel).then(|| Act::Go(Place::Channel(video.channel.id.clone()))),
        follow: (named(&video.channel) && matches!(kind, Kind::New | Kind::Search))
            .then(|| follow(&video.channel, row.follows)),
        away,
        state,
        picture: row.picture.as_ref().map(|picture| picture.known.clone()),
        title,
    }
}

fn play(row: &Row, title: &str) -> Way<Act> {
    let video = &row.video;
    let length = video.seconds.map(clock);
    if matches!(row.playable, Playable::OnlyInBrowser | Playable::No) {
        return Way {
            text: length.unwrap_or_else(|| "Browser".to_owned()),
            mark: Some(Mark::Away),
            label: format!("Open in the browser: {title}"),
            act: Act::Browser(video.id.clone()),
        };
    }
    let (text, label) = match (row.seen, video.seconds) {
        (Seen::Halfway { place }, _) => (
            clock(place),
            format!("Play from {}: {title}", spoken(place)),
        ),
        (_, Some(all)) => (clock(all), format!("Play, {}: {title}", spoken(all))),
        _ => ("Play".to_owned(), format!("Play: {title}")),
    };
    Way {
        text,
        mark: Some(Mark::Play),
        label,
        act: Act::Watch(video.clone()),
    }
}

fn ending(more: &More) -> Option<Ending<Act>> {
    let text = match more {
        More::End => return None,
        More::There => "More",
        More::Looking => "Looking for more",
        More::Trouble(Trouble::Offline) => "No network. Try again",
        More::Trouble(_) => "That did not work. Try again",
    };
    Some(Ending {
        text: text.to_owned(),
        act: Act::More,
    })
}

fn nothing(what: &str, text: &str) -> Nothing<Act> {
    Nothing {
        what: what.to_owned(),
        text: text.to_owned(),
        act: None,
    }
}

/// A list that did not come.
pub(super) fn trouble(trouble: &Trouble, now: &ZonedDateTime) -> Nothing<Act> {
    let Sentence { what, next } = of_a_page(trouble, now);
    let again = !matches!(
        trouble,
        Trouble::Refused { .. } | Trouble::Changed { .. } | Trouble::NotFound
    );
    Nothing {
        act: again.then(|| ("Try again".to_owned(), Act::Again)),
        ..nothing(&what, &next)
    }
}

/// What a list says when it is empty.
pub(super) fn empty(kind: Kind, search: &Search) -> Option<Nothing<Act>> {
    Some(match kind {
        Kind::New => nothing(
            "Nothing new",
            "Your channels brought nothing in the last two weeks.",
        ),
        Kind::History => nothing(
            "Nothing watched yet",
            "What you watch stands here, and where you stopped.",
        ),
        Kind::Channel => nothing("Nothing here", "This channel has no videos."),
        Kind::Playlist => nothing("Nothing here", "This playlist has no videos."),
        Kind::Search => nothing_found(search)?,
    })
}

fn nothing_found(search: &Search) -> Option<Nothing<Act>> {
    if search.words.is_empty() {
        return None;
    }
    let when = search.when.map(|when| match when {
        When::Today => "today",
        When::ThisWeek => "this week",
        When::ThisMonth => "this month",
        When::ThisYear => "this year",
    });
    let length = search.length.map(|length| match length {
        Length::Under3Minutes => "Only under 3 minutes",
        Length::From3To20Minutes => "Only 3 to 20 minutes",
        Length::Over20Minutes => "Only over 20 minutes",
    });
    let (text, act) = match (when, length) {
        (None, None) => ("Other words may help.".to_owned(), None),
        (Some(when), None) => (
            format!("Only videos from {when} were searched."),
            Some(("Search any date", Act::When(None))),
        ),
        (None, Some(length)) => (
            format!("{length} was searched."),
            Some(("Search any length", Act::Length(None))),
        ),
        (Some(when), Some(length)) => (
            format!("{length}, and only {when}, was searched."),
            Some(("Search any length", Act::Length(None))),
        ),
    };
    Some(Nothing {
        act: act.map(|(text, act)| (text.to_owned(), act)),
        ..nothing("Nothing found", &text)
    })
}

/// The two filters of a search.
pub(super) fn filters(search: &Search, open: Option<FilterKind>) -> Vec<Filter<Act>> {
    const WHEN: [(&str, Option<When>); 5] = [
        ("Any date", None),
        ("Today", Some(When::Today)),
        ("This week", Some(When::ThisWeek)),
        ("This month", Some(When::ThisMonth)),
        ("This year", Some(When::ThisYear)),
    ];
    const LENGTH: [(&str, Option<Length>); 4] = [
        ("Any length", None),
        ("Under 3 min", Some(Length::Under3Minutes)),
        ("3 to 20 min", Some(Length::From3To20Minutes)),
        ("Over 20 min", Some(Length::Over20Minutes)),
    ];
    let place = |found: Option<usize>| found.unwrap_or(0);
    vec![
        Filter {
            label: "Date".to_owned(),
            choices: WHEN
                .iter()
                .map(|(text, when)| ((*text).to_owned(), Act::When(*when)))
                .collect(),
            on: place(WHEN.iter().position(|(_, when)| *when == search.when)),
            open: Act::Open(FilterKind::When),
            is_open: open == Some(FilterKind::When),
        },
        Filter {
            label: "Length".to_owned(),
            choices: LENGTH
                .iter()
                .map(|(text, length)| ((*text).to_owned(), Act::Length(*length)))
                .collect(),
            on: place(
                LENGTH
                    .iter()
                    .position(|(_, length)| *length == search.length),
            ),
            open: Act::Open(FilterKind::Length),
            is_open: open == Some(FilterKind::Length),
        },
    ]
}

pub(super) fn head(name: Name) -> Head<Act> {
    Head {
        name,
        follow: None,
        filters: Vec::new(),
    }
}

pub(super) fn content(
    kind: Kind,
    head: Head<Act>,
    rows: &[Row],
    more: &More,
    showing: &Showing,
) -> Content<Act> {
    Content {
        head,
        items: rows.iter().map(|row| item(row, kind, showing)).collect(),
        more: ending(more),
        grouped: matches!(kind, Kind::New | Kind::History),
        nothing: None,
    }
}
