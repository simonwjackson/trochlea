//! New, History, Search, a channel, "More like this", a playlist, and the pages of Settings.
//!
//! Each list is told as a whole, as far as he went. What came from YouTube stays in the memory while the app runs, so going
//! back to a page asks nobody again.

use std::sync::Arc;

use jiff::{SignedDuration, Timestamp};
use trochlea_core::{Channel, ChannelId, Named, Pick, Playable, Reason, Trouble, Video, VideoId};
use trochlea_library::{Library, PAGE, Refusal as Refused};
use trochlea_picks::{Reads, more_like_this};
use trochlea_screens::messages::{
    FollowedChannel, Length, Link, Listing, More, Page, Refusal, RefusedThing, Row, Search,
    SettingsNow, Tell, When,
};
use trochlea_youtube::{self as youtube, Card, ListId, Listed, Next, YouTube};

use super::Middle;
use crate::{
    album::Album,
    rows::{Dresser, nobody},
};

const TWENTY: usize = PAGE as usize;
/// A list from YouTube is shown again without a new request for so long.
const FRESH: SignedDuration = SignedDuration::from_mins(30);
/// To find a place again after its mark became too old, at most so many pages are read.
const PAGES_AGAIN: usize = 6;

/// How far he went on each page, and the number of the last question. An older answer is dropped.
#[derive(Debug, Default)]
pub(crate) struct Lists {
    last: u64,
    new: Local,
    history: Local,
    refused: Local,
    followed: Local,
    found: Option<FromYouTube>,
    channel: Option<FromYouTube>,
    playlist: Option<FromYouTube>,
    /// He opened a link to the playlist, and waits for it.
    leads: bool,
}

/// A page from the disk.
#[derive(Clone, Copy, Debug, Default)]
struct Local {
    /// 0: he never saw it.
    pages: u32,
    asked: u64,
}

/// What a list from YouTube is about.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum About {
    Search(Search),
    /// Its name comes with the first answer.
    Channel(Channel),
    Playlist {
        id: ListId,
        name: String,
    },
}

#[derive(Debug)]
struct FromYouTube {
    about: About,
    asked: u64,
    at: Timestamp,
    /// The first page of it is there.
    came: bool,
    cards: Vec<Card>,
    next: Option<Next>,
    showing: usize,
    /// How the last "More" went.
    end: End,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum End {
    Quiet,
    Looking,
    Trouble(Trouble),
}

/// An answer of YouTube, and what it says about the list as a whole.
struct Answered {
    about: About,
    listed: Listed,
}

impl About {
    fn ask(&self, youtube: &YouTube, next: Option<&Next>) -> Result<Answered, Trouble> {
        let mut about = self.clone();
        let listed = match &mut about {
            Self::Search(search) => youtube.search(
                &search.words,
                search.when.map(when),
                search.length.map(length),
                next,
            )?,
            Self::Channel(channel) => {
                let page = youtube.channel(&channel.id, next)?;
                if !page.channel.name.is_empty() {
                    *channel = page.channel;
                }
                page.videos
            }
            Self::Playlist { id, name } => {
                let (listed, called) = youtube.playlist_with_name(id, next)?;
                if let Some(called) = called {
                    *name = called;
                }
                listed
            }
        };
        Ok(Answered { about, listed })
    }

    fn is_same(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Search(one), Self::Search(other)) => one == other,
            (Self::Channel(one), Self::Channel(other)) => one.id == other.id,
            (Self::Playlist { id, .. }, Self::Playlist { id: other, .. }) => id == other,
            _ => false,
        }
    }

    /// `leads`: a playlist opens its page with this. Later it only says what stands there.
    fn tell(self, listing: Listing, follows: bool, leads: bool) -> Tell {
        match self {
            Self::Search(search) => Tell::Found(search, listing),
            Self::Channel(channel) => Tell::Channel {
                channel,
                follows,
                videos: listing,
            },
            Self::Playlist { name, .. } if leads => Tell::Link(Link::Playlist {
                title: name,
                videos: listing,
            }),
            Self::Playlist { .. } => Tell::Playlist(listing),
        }
    }
}

const fn when(when: When) -> youtube::When {
    match when {
        When::Today => youtube::When::Today,
        When::ThisWeek => youtube::When::ThisWeek,
        When::ThisMonth => youtube::When::ThisMonth,
        When::ThisYear => youtube::When::ThisYear,
    }
}

const fn length(length: Length) -> youtube::Length {
    match length {
        Length::Under3Minutes => youtube::Length::Under3Minutes,
        Length::From3To20Minutes => youtube::Length::From3To20Minutes,
        Length::Over20Minutes => youtube::Length::Over20Minutes,
    }
}

/// Puts new cards behind the old ones. YouTube repeats some when a list changed in the meantime.
fn add(cards: &mut Vec<Card>, more: Vec<Card>) {
    for card in more {
        if cards.iter().all(|old| old.video.id != card.video.id) {
            cards.push(card);
        }
    }
}

/// The next page. When its mark is too old, the list is read again from its first page, until there is more than before.
fn further(
    about: &About,
    youtube: &YouTube,
    next: &Next,
    have: usize,
) -> Result<(Vec<Card>, Option<Next>), Trouble> {
    match about.ask(youtube, Some(next)) {
        Err(Trouble::NotFound) => {}
        answer => return answer.map(|answer| (answer.listed.cards, answer.listed.next)),
    }
    let (mut cards, mut next) = (Vec::new(), None);
    for _ in 0..PAGES_AGAIN {
        let answer = about.ask(youtube, next.as_ref())?;
        add(&mut cards, answer.listed.cards);
        next = answer.listed.next;
        if cards.len() > have || next.is_none() {
            break;
        }
    }
    Ok((cards, next))
}

impl FromYouTube {
    fn shown(&self) -> &[Card] {
        &self.cards[..self.showing.min(self.cards.len())]
    }

    fn more(&self) -> More {
        match &self.end {
            End::Looking => More::Looking,
            End::Trouble(why) => More::Trouble(why.clone()),
            End::Quiet if self.cards.len() > self.showing || self.next.is_some() => More::There,
            End::Quiet => More::End,
        }
    }
}

/// Which of the lists from YouTube.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Slot {
    Found,
    Channel,
    Playlist,
}

impl Slot {
    const ALL: [Self; 3] = [Self::Found, Self::Channel, Self::Playlist];

    const fn of(about: &About) -> Self {
        match about {
            About::Search(_) => Self::Found,
            About::Channel(_) => Self::Channel,
            About::Playlist { .. } => Self::Playlist,
        }
    }
}

impl Lists {
    fn number(&mut self) -> u64 {
        self.last += 1;
        self.last
    }

    /// The list, when it still is the one of that question.
    fn one(&mut self, slot: Slot, asked: u64) -> Option<&mut FromYouTube> {
        self.at(slot).as_mut().filter(|list| list.asked == asked)
    }

    fn at(&mut self, slot: Slot) -> &mut Option<FromYouTube> {
        match slot {
            Slot::Found => &mut self.found,
            Slot::Channel => &mut self.channel,
            Slot::Playlist => &mut self.playlist,
        }
    }
}

/// The library and the pictures, for a thread that makes rows.
struct Shelves {
    library: Arc<Library>,
    album: Arc<Album>,
}

impl Shelves {
    fn dresser(&self) -> Result<Dresser<'_>, Trouble> {
        Dresser::new(&self.library, &self.album)
    }
}

impl Middle {
    fn shelves(&self) -> Option<Shelves> {
        Some(Shelves {
            library: self.library.clone()?,
            album: self.album.clone(),
        })
    }

    pub(crate) fn show(&mut self, page: Page) {
        match page {
            Page::New => self.tell_new(1),
            Page::History => self.tell_history(1),
            Page::Settings => self.tell_settings(),
            Page::Followed => self.tell_followed(),
            Page::Refused => self.tell_refused(1),
            Page::Search(search) if search.words.trim().is_empty() => {}
            Page::Search(search) => self.show_list(About::Search(search)),
            Page::Channel(id) => self.show_channel(id),
            Page::MoreLikeThis(video) => self.show_more_like_this(video),
            // It has no question of its own: a link opens it. He asks again when that link, or its list, did not work.
            Page::Playlist => {
                let about = self.lists.playlist.as_ref().map(|list| list.about.clone());
                match about.filter(|_| self.watching.link.is_none()) {
                    Some(about) => self.show_list(about),
                    None => self.follow_again(),
                }
            }
        }
    }

    pub(crate) fn more(&mut self, page: Page) {
        match page {
            Page::New => self.tell_new(self.lists.new.pages + 1),
            Page::History => self.tell_history(self.lists.history.pages + 1),
            Page::Refused => self.tell_refused(self.lists.refused.pages + 1),
            Page::Search(_) => self.more_of(Slot::Found),
            Page::Channel(_) => self.more_of(Slot::Channel),
            Page::Playlist => self.more_of(Slot::Playlist),
            Page::MoreLikeThis(_) | Page::Settings | Page::Followed => {}
        }
    }

    /// Everything that he saw in a list, as it is now.
    pub(crate) fn renew_lists(&mut self) {
        let Lists {
            new,
            history,
            refused,
            followed,
            ..
        } = self.lists;
        if new.pages > 0 {
            self.tell_new(new.pages);
        }
        if history.pages > 0 {
            self.tell_history(history.pages);
        }
        if refused.pages > 0 {
            self.tell_refused(refused.pages);
        }
        if followed.pages > 0 {
            self.tell_followed();
        }
        for slot in Slot::ALL {
            self.renew_list(slot);
        }
    }

    // From YouTube.

    /// What stands in a list now. The page of a playlist opens with its name, and only a link has one. So he is led there
    /// until its videos came, or did not.
    fn tell_list(&mut self, about: About, listing: Listing, follows: bool) {
        let mut leads = false;
        if matches!(about, About::Playlist { .. }) {
            leads = self.lists.leads;
            self.lists.leads &= listing == Listing::Looking;
        }
        self.tell(about.tell(listing, follows, leads));
    }

    /// He went somewhere else. A playlist that is still on its way does not take him back.
    pub(crate) const fn goes_on_from_the_link(&mut self) {
        self.lists.leads = false;
    }

    pub(crate) fn show_list(&mut self, about: About) {
        let (slot, now) = (Slot::of(&about), self.world.moment());
        if slot == Slot::Playlist {
            self.lists.leads = true;
        }
        let fresh = self.lists.at(slot).as_ref().is_some_and(|list| {
            list.about.is_same(&about)
                && !list.cards.is_empty()
                && now.duration_since(list.at).abs() < FRESH
        });
        if fresh {
            return self.renew_list(slot);
        }
        let asked = self.lists.number();
        *self.lists.at(slot) = Some(FromYouTube {
            about: about.clone(),
            asked,
            at: now,
            came: false,
            cards: Vec::new(),
            next: None,
            showing: TWENTY,
            end: End::Quiet,
        });
        self.tell_list(about.clone(), Listing::Looking, false);
        let youtube = self.youtube.clone();
        self.beside(
            self.asks_youtube("a list"),
            move || about.ask(&youtube, None),
            move |middle, answer| {
                middle.heard_from_the_network(&answer);
                // `None`: he searched for something else since then.
                let Some(list) = middle.lists.one(slot, asked) else {
                    return;
                };
                match answer {
                    Ok(Answered { about, listed }) => {
                        list.came = true;
                        list.about = about;
                        list.next = listed.next;
                        add(&mut list.cards, listed.cards);
                        middle.renew_list(slot);
                    }
                    Err(why) => {
                        let about = list.about.clone();
                        middle.tell_list(about, Listing::Trouble(why), false);
                    }
                }
            },
        );
    }

    fn more_of(&mut self, slot: Slot) {
        let Some(list) = self.lists.at(slot).as_mut() else {
            return;
        };
        if list.end == End::Looking {
            return;
        }
        list.end = End::Quiet;
        let next = list.next.clone();
        let enough = list.cards.len() >= list.showing + TWENTY;
        let Some(next) = next.filter(|_| !enough) else {
            list.showing += TWENTY;
            return self.renew_list(slot);
        };
        list.end = End::Looking;
        let (about, asked, have) = (list.about.clone(), list.asked, list.cards.len());
        self.renew_list(slot);
        let youtube = self.youtube.clone();
        self.beside(
            self.asks_youtube("more of a list"),
            move || further(&about, &youtube, &next, have),
            move |middle, answer| {
                middle.heard_from_the_network(&answer);
                let Some(list) = middle.lists.one(slot, asked) else {
                    return;
                };
                match answer {
                    Ok((cards, next)) => {
                        list.end = End::Quiet;
                        list.next = next;
                        add(&mut list.cards, cards);
                        // Only what is left came. The next press gets the rest.
                        if list.cards.len() > list.showing {
                            list.showing += TWENTY;
                        }
                    }
                    Err(why) => list.end = End::Trouble(why),
                }
                middle.renew_list(slot);
            },
        );
    }

    /// Tells a list again, with what he did since then.
    fn renew_list(&mut self, slot: Slot) {
        let Some(shelves) = self.shelves() else {
            return;
        };
        // One that is still on its way comes by itself.
        let Some(list) = self.lists.at(slot).as_ref().filter(|list| list.came) else {
            return;
        };
        let (asked, about, cards) = (list.asked, list.about.clone(), list.shown().to_vec());
        self.in_turn(
            self.asks_library("the rows of a list"),
            move || {
                let dresser = shelves.dresser()?;
                let follows = match &about {
                    About::Channel(channel) => dresser.follows(&channel.id),
                    _ => false,
                };
                Ok((follows, dresser.quiet, dresser.rows(&cards)?))
            },
            move |middle, rows| {
                let Some(list) = middle.lists.one(slot, asked) else {
                    return;
                };
                let (about, more) = (list.about.clone(), list.more());
                match rows {
                    Ok((follows, quiet, rows)) => {
                        middle.want_pictures(&rows, quiet);
                        middle.tell_list(about, Listing::Rows { rows, more }, follows);
                    }
                    Err(why) => middle.tell_list(about, Listing::Trouble(why), false),
                }
            },
        );
    }

    /// The light asks for its own picture. In quiet mode no other is shown.
    fn want_pictures(&self, rows: &[Row], quiet: bool) {
        if !quiet {
            let without = rows.iter().filter(|row| row.picture.is_none());
            let without = without.map(|row| row.video.id.clone());
            self.painters.want(without.collect());
        }
    }

    fn show_channel(&mut self, id: ChannelId) {
        let is_nobody = id == nobody().id;
        let channel = Channel {
            name: String::new(),
            id,
        };
        if is_nobody {
            // From an export that does not name the channel. YouTube does not know it either.
            return self.tell_list(
                About::Channel(channel),
                Listing::Trouble(Trouble::NotFound),
                false,
            );
        }
        self.show_list(About::Channel(channel));
    }

    /// Twelve videos beside this one, and then it ends (D54).
    fn show_more_like_this(&mut self, video: VideoId) {
        let Some(shelves) = self.shelves() else {
            return;
        };
        let (youtube, reads) = (
            self.youtube.clone(),
            Reads::of_language(&self.world.language),
        );
        let beside = video.clone();
        self.beside(
            self.asks_youtube("more like this"),
            move || {
                let found = more_like_this(&beside, &reads, &*shelves.library, &youtube)?;
                // The title is not known here, and the page says at its top which video it belongs to.
                let named = Named {
                    id: beside,
                    title: String::new(),
                };
                let picks = found.into_iter().map(|video| Pick {
                    video,
                    reason: Reason::BesideWatched {
                        videos: vec![named.clone()],
                    },
                    playable: Playable::Unknown,
                });
                shelves.dresser()?.offers(picks.collect())
            },
            move |middle, offers| {
                middle.heard_from_the_network(&offers);
                if let Ok(offers) = &offers {
                    let without = offers.iter().filter(|offer| offer.picture.is_none());
                    let without = without.map(|offer| offer.pick.video.id.clone());
                    middle.painters.want(without.collect());
                }
                let video = video.clone();
                middle.tell(Tell::MoreLikeThis { video, offers });
            },
        );
    }

    // From the disk.

    fn tell_new(&mut self, pages: u32) {
        let (Some(shelves), asked) = (self.shelves(), self.lists.number()) else {
            return;
        };
        self.lists.new = Local { pages, asked };
        let (shelf, now) = (self.shelf.clone(), self.world.moment());
        self.in_turn(
            self.asks_library("New"),
            move || {
                let cards = shelf.new_page(&shelves.library, now)?.cards;
                let shown = &cards[..cards.len().min(pages as usize * TWENTY)];
                let dresser = shelves.dresser()?;
                let more = shown.len() < cards.len();
                Ok((dresser.rows(shown)?, more, dresser.quiet))
            },
            move |middle, new| {
                if middle.lists.new.asked != asked {
                    return;
                }
                let listing = match new {
                    // Before the first night has looked, "nothing new" would be wrong.
                    Ok((rows, ..)) if rows.is_empty() && middle.looks_for_the_first_time() => {
                        Listing::Looking
                    }
                    Ok((rows, more, quiet)) => {
                        middle.want_pictures(&rows, quiet);
                        Listing::Rows {
                            rows,
                            more: there(more),
                        }
                    }
                    Err(why) => Listing::Trouble(why),
                };
                middle.tell(Tell::New(listing));
            },
        );
    }

    fn tell_history(&mut self, pages: u32) {
        let (Some(shelves), asked) = (self.shelves(), self.lists.number()) else {
            return;
        };
        self.lists.history = Local { pages, asked };
        self.in_turn(
            self.asks_library("History"),
            move || {
                let (seen, more) = all_pages(pages, |page| {
                    let page = shelves.library.history(page)?;
                    Ok((page.items, page.more))
                })?;
                let dresser = shelves.dresser()?;
                let rows: Vec<Row> = seen
                    .into_iter()
                    .map(|seen| dresser.of_history(seen))
                    .collect();
                Ok((rows, more))
            },
            move |middle, history| {
                if middle.lists.history.asked != asked {
                    return;
                }
                let listing = history.map_or_else(Listing::Trouble, |(rows, more)| Listing::Rows {
                    rows,
                    more: there(more),
                });
                middle.tell(Tell::History(listing));
            },
        );
    }

    fn tell_followed(&mut self) {
        let Some(library) = self.library.clone() else {
            return;
        };
        self.lists.followed.pages = 1;
        self.in_turn(
            self.asks_library("the channels he follows"),
            move || library.followed(),
            |middle, followed| {
                let channels = followed.map(|followed| {
                    let channel = |one: trochlea_library::Followed| FollowedChannel {
                        channel: one.channel,
                        since: one.since,
                    };
                    followed.into_iter().map(channel).collect()
                });
                middle.tell(Tell::Followed(channels));
            },
        );
    }

    fn tell_refused(&mut self, pages: u32) {
        let (Some(library), asked) = (self.library.clone(), self.lists.number()) else {
            return;
        };
        self.lists.refused = Local { pages, asked };
        self.in_turn(
            self.asks_library("what he refused"),
            move || {
                all_pages(pages, |page| {
                    let page = library.refused(page)?;
                    Ok((page.items, page.more))
                })
            },
            move |middle, refused| {
                if middle.lists.refused.asked != asked {
                    return;
                }
                let (things, more) = match refused {
                    Ok((refused, more)) => {
                        let thing = |one: trochlea_library::Refused| RefusedThing {
                            refusal: as_shown(one.refusal),
                            at: one.at,
                        };
                        (Ok(refused.into_iter().map(thing).collect()), more)
                    }
                    Err(why) => (Err(why), false),
                };
                middle.tell(Tell::Refused { things, more });
            },
        );
    }

    /// Also at the start, because a setting changes how pages look.
    pub(crate) fn tell_settings(&mut self) {
        let Some(library) = self.library.clone() else {
            return;
        };
        self.in_turn(
            self.asks_library("Settings"),
            move || {
                let now = library.settings()?;
                let (refused, _) = all_pages(u32::MAX, |page| {
                    let page = library.refused(page)?;
                    Ok((page.items, page.more))
                })?;
                let is_channel =
                    |one: &&trochlea_library::Refused| matches!(one.refusal, Refused::Channel(_));
                let channels = refused.iter().filter(is_channel).count();
                let number = |count: usize| u32::try_from(count).unwrap_or(u32::MAX);
                Ok(SettingsNow {
                    endless: now.endless,
                    quiet: now.quiet,
                    sponsorblock: now.sponsorblock,
                    followed: number(library.followed()?.len()),
                    refused_channels: number(channels),
                    refused_videos: number(refused.len() - channels),
                    version: env!("CARGO_PKG_VERSION").to_owned(),
                })
            },
            |middle, settings| match settings {
                Ok(settings) => middle.tell(Tell::Settings(settings)),
                Err(why) => middle.tell(Tell::NotDone(why)),
            },
        );
    }
}

const fn there(more: bool) -> More {
    if more { More::There } else { More::End }
}

/// The first pages of something that comes twenty at a time, and whether there are more.
fn all_pages<T>(
    pages: u32,
    page: impl Fn(u32) -> Result<(Vec<T>, bool), Trouble>,
) -> Result<(Vec<T>, bool), Trouble> {
    let mut all = Vec::new();
    for number in 0..pages {
        let (items, more) = page(number)?;
        all.extend(items);
        if !more {
            return Ok((all, false));
        }
    }
    Ok((all, true))
}

/// The library keeps less of a refused video than a video has. What is missing is not shown there.
fn as_shown(refusal: Refused) -> Refusal {
    match refusal {
        Refused::Channel(channel) => Refusal::Channel(channel),
        Refused::Video { id, title, channel } => Refusal::Video(Video {
            id,
            title,
            channel,
            seconds: None,
            published: None,
            was_live: false,
        }),
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn pages_end_where_nothing_is_left() {
        let page = |number: u32| Ok((vec![number; 20], number < 2));
        let (all, more) = all_pages(2, page).unwrap();
        assert_eq!((all.len(), more), (40, true));
        let (all, more) = all_pages(9, page).unwrap();
        assert_eq!((all.len(), more), (60, false));
        assert_eq!(
            all_pages::<u32>(3, |_| Err(Trouble::NotFound)),
            Err(Trouble::NotFound)
        );
    }
}
