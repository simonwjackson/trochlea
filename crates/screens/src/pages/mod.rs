//! Where he is, and what stands there. It knows no toolkit: it takes a [`Tell`] or a press, and gives a page of words or a
//! list, ready to be laid out.

mod act;
mod first;
mod kept;
mod lists;
mod sayings;
mod sentences;
mod watching;

use std::path::PathBuf;

use jiff::{SignedDuration, Timestamp, ZonedDateTime};
use trochlea_core::{Channel, ChannelId, Trouble, VideoId};

pub use act::{Act, Filter, Place};
pub use first::{Choice, Choices, TWELVE};
use kept::{Kept, Same};
use lists::{Kind, Showing};
pub use sentences::Stuck;
use watching::{Habits, Watching};
pub use watching::{Note as Said, Phase, Watched};

use crate::{
    list::{Content, Name},
    messages::{
        self, Around, Ask, Control, Deed, FollowedChannel, Import, Link, Listing, More, Offer,
        Page, Picture, Refusal, RefusedThing, Row, Search, SettingsNow, Tell, Today,
    },
    say::Saying,
};

/// "Remove" has no undo. The first press turns it into "Remove for good" for so long, and then it is "Remove" again.
const TIME_TO_BE_SURE: SignedDuration = SignedDuration::from_secs(5);
/// One small line stays for so long.
const TIME_TO_READ: SignedDuration = SignedDuration::from_secs(8);

/// What the window shows.
#[derive(Clone, Debug, PartialEq)]
pub enum View {
    Saying(Saying<Act>),
    List {
        content: Box<Content<Act>>,
        /// The row in the light.
        lit: Option<usize>,
    },
    /// The first page, or "More like this". It has a layout of its own.
    Videos(Box<Choices>),
    /// A video is open.
    Watching(Box<Watched>),
    /// The app has not said anything yet. That takes a moment at the start.
    Nothing,
}

/// The page, and what stands around it on every page.
#[derive(Clone, Debug, PartialEq)]
pub struct Shown {
    pub place: Place,
    pub view: View,
    /// There is a way back.
    pub back: bool,
    /// Nothing else works now, so there are no tools.
    pub bare: bool,
    /// One small line above the page.
    pub notice: Option<Notice>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Notice {
    pub text: String,
    pub more: Option<String>,
    pub act: Option<(String, Act)>,
}

impl Same for Row {
    fn same(&self, other: &Self) -> bool {
        self.video.id == other.video.id
    }
}

impl Same for FollowedChannel {
    fn same(&self, other: &Self) -> bool {
        self.channel.id == other.channel.id
    }
}

impl Same for RefusedThing {
    fn same(&self, other: &Self) -> bool {
        match (&self.refusal, &other.refusal) {
            (Refusal::Video(one), Refusal::Video(two)) => one.id == two.id,
            (Refusal::Channel(one), Refusal::Channel(two)) => one.id == two.id,
            _ => false,
        }
    }
}

/// How far a page is.
#[derive(Clone, Debug, Default, PartialEq)]
enum Told {
    #[default]
    Looking,
    There,
    Trouble(Trouble),
}

/// A list with videos, and the light on one of them.
#[derive(Clone, Debug)]
struct Videos {
    told: Told,
    rows: Kept<Row>,
    more: More,
    lit: usize,
}

impl Default for Videos {
    fn default() -> Self {
        Self {
            told: Told::Looking,
            rows: Kept::default(),
            more: More::End,
            lit: 0,
        }
    }
}

impl Videos {
    fn tell(&mut self, listing: Listing, done: &[Deed]) {
        let lit = self.rows.shown().get(self.lit).cloned();
        match listing {
            Listing::Looking if self.told == Told::There => {} // What is there stays until the answer comes.
            Listing::Looking => self.told = Told::Looking,
            Listing::Trouble(trouble) => self.told = Told::Trouble(trouble),
            Listing::Rows { rows, more } => {
                self.told = Told::There;
                self.more = more;
                self.rows
                    .tell(rows, |row| done.iter().any(|deed| is_about(deed, row)));
            }
        }
        // The light stays on its video, wherever that stands now.
        let shown = self.rows.shown();
        let place = lit.and_then(|lit| shown.iter().position(|row| row.same(&lit)));
        self.lit = place.unwrap_or(self.lit).min(shown.len().saturating_sub(1));
    }

    /// The video in the light, when its picture is missing.
    fn wants_picture(&self) -> Option<Ask> {
        let row = self.rows.shown().into_iter().nth(self.lit)?;
        row.picture.is_none().then_some(Ask::Picture(row.video.id))
    }
}

/// Whether a deed took this row out of its list.
fn is_about(deed: &Deed, row: &Row) -> bool {
    match deed {
        Deed::PutAway(video) => *video == row.video.id,
        Deed::Unfollow(channel) => channel.id == row.video.channel.id,
        Deed::Refuse(Refusal::Video(video)) => video.id == row.video.id,
        Deed::Refuse(Refusal::Channel(channel)) => channel.id == row.video.channel.id,
        Deed::Follow(_) | Deed::TakeBack(_) => false,
    }
}

/// Everything that the screens know.
#[derive(Debug)]
pub struct Pages {
    pub around: Around,
    /// From the first page to where he is.
    way: Vec<Place>,
    today: Option<Today>,
    /// The video in the light there, counted through all pages of endless mode.
    today_lit: usize,
    like: Like,
    watching: Option<Watching>,
    /// How many videos were opened.
    films: u32,
    /// How he watches, from one video to the next.
    habits: Habits,
    /// What the app has to hear before the answer to the last press.
    before: Option<Ask>,
    new: Videos,
    history: Videos,
    found: Videos,
    /// What he searched for, or changes now.
    search: Search,
    /// What stands in the line he types in. A search begins when he is done.
    typed: String,
    open: Option<Filter>,
    channel: Option<Opened>,
    playlist: (String, Videos),
    settings: Option<SettingsNow>,
    followed: Result<Kept<FollowedChannel>, Trouble>,
    looks_for: String,
    refused: Result<Kept<RefusedThing>, Trouble>,
    more_refused: bool,
    import: Import,
    library: Option<Trouble>,
    /// Where the damaged files are, until he read it.
    aside: Option<PathBuf>,
    /// What he did here, and can undo until he goes on: until the light moves, or he leaves the page (R2).
    done: Vec<Deed>,
    sure: Option<(VideoId, Timestamp)>,
    not_done: Option<(Trouble, Timestamp)>,
}

/// "More like this".
#[derive(Clone, Debug, Default)]
struct Like {
    of: Option<VideoId>,
    told: Told,
    offers: Vec<Offer>,
    lit: usize,
}

/// The page of a channel.
#[derive(Clone, Debug)]
struct Opened {
    channel: Option<Channel>,
    id: ChannelId,
    follows: bool,
    videos: Videos,
}

impl Default for Pages {
    fn default() -> Self {
        Self {
            around: Around::default(),
            way: vec![Place::Today],
            today: None,
            today_lit: 0,
            like: Like::default(),
            watching: None,
            films: 0,
            habits: Habits::default(),
            before: None,
            new: Videos::default(),
            history: Videos::default(),
            found: Videos {
                told: Told::There,
                ..Videos::default()
            },
            search: Search::default(),
            typed: String::new(),
            open: None,
            channel: None,
            playlist: Default::default(),
            settings: None,
            followed: Ok(Kept::default()),
            looks_for: String::new(),
            refused: Ok(Kept::default()),
            more_refused: false,
            import: Import::NotYet,
            library: None,
            aside: None,
            done: Vec::new(),
            sure: None,
            not_done: None,
        }
    }
}

impl Pages {
    fn place(&self) -> &Place {
        self.way.last().unwrap_or(&Place::Today)
    }

    fn all_videos(&mut self) -> impl Iterator<Item = &mut Videos> {
        let channel = self.channel.as_mut().map(|opened| &mut opened.videos);
        [
            &mut self.new,
            &mut self.history,
            &mut self.found,
            &mut self.playlist.1,
        ]
        .into_iter()
        .chain(channel)
    }

    /// What the app told. Sometimes the page then needs something more.
    pub fn tell(&mut self, tell: Tell, now: &ZonedDateTime) -> Option<Ask> {
        let done = self.done.clone();
        match tell {
            Tell::Around(around) => self.around = around,
            Tell::Today(today) => self.first_page(today),
            Tell::MoreLikeThis { video, offers } => self.more_like(&video, offers),
            Tell::New(listing) => self.new.tell(listing, &done),
            Tell::History(listing) => self.history.tell(listing, &done),
            Tell::Found(search, listing) if search == self.search => {
                self.found.tell(listing, &done);
            }
            Tell::Channel {
                channel,
                follows,
                videos,
            } => {
                if let Some(opened) = self
                    .channel
                    .as_mut()
                    .filter(|opened| opened.id == channel.id)
                {
                    opened.channel = Some(channel);
                    opened.follows = follows;
                    opened.videos.tell(videos, &done);
                }
            }
            Tell::Settings(settings) => self.settings = Some(settings),
            Tell::Followed(followed) => match (followed, &mut self.followed) {
                (Ok(told), Ok(list)) => list.tell(told, |followed| {
                    done.contains(&Deed::Unfollow(followed.channel.clone()))
                }),
                (Ok(told), list) => {
                    let mut kept = Kept::default();
                    kept.tell(told, |_| false);
                    *list = Ok(kept);
                }
                (Err(trouble), list) => *list = Err(trouble),
            },
            Tell::Refused { things, more } => {
                self.more_refused = more;
                match (things, &mut self.refused) {
                    (Ok(told), Ok(list)) => list.tell(told, |thing| {
                        done.contains(&Deed::TakeBack(thing.refusal.clone()))
                    }),
                    (Ok(told), list) => {
                        let mut kept = Kept::default();
                        kept.tell(told, |_| false);
                        *list = Ok(kept);
                    }
                    (Err(trouble), list) => *list = Err(trouble),
                }
            }
            Tell::Import(import) => self.import = import,
            Tell::Library(trouble) => self.library = Some(trouble),
            Tell::BeganAgain { folder } => {
                self.library = None;
                self.aside = folder;
            }
            Tell::Link(link) => return self.follow_link(link),
            Tell::Playlist(videos) => self.playlist.1.tell(videos, &done),
            Tell::Follows(channel, follows) => self.follows(&channel, follows),
            Tell::Picture(video, picture) => self.picture(&video, &picture),
            Tell::NotDone(trouble) => {
                self.not_done = Some((trouble, now.timestamp() + TIME_TO_READ));
                self.done.pop();
            }
            Tell::About(about) => {
                if let Some(watching) = &mut self.watching {
                    watching.about(about);
                }
            }
            Tell::Playback(playback) => {
                if let Some(watching) = &mut self.watching {
                    watching.told(playback, now.timestamp());
                }
            }
            Tell::Found(..) => {}
        }
        self.wants_picture()
    }

    fn follow_link(&mut self, link: Link) -> Option<Ask> {
        match link {
            Link::Video(video) => self.go(Place::Watching(Box::new(video))),
            Link::Channel(id) => self.go(Place::Channel(id)),
            Link::Playlist { title, videos } => {
                let done = self.done.clone();
                self.playlist.0 = title;
                self.playlist.1.tell(videos, &done);
                self.go(Place::Playlist)
            }
        }
    }

    fn follows(&mut self, id: &ChannelId, follows: bool) {
        for videos in self.all_videos() {
            videos.rows.change(|row| {
                if row.video.channel.id == *id {
                    row.follows = follows;
                }
            });
        }
        if let Some(opened) = self.channel.as_mut().filter(|opened| opened.id == *id) {
            opened.follows = follows;
        }
        if let Some(watching) = self.watching.as_mut().filter(|open| open.is_from(id)) {
            watching.follows(follows);
        }
    }

    /// The light stays on its video as long as the day is the same one.
    fn first_page(&mut self, today: Today) {
        let pages = |today: &Today| match today {
            Today::Page {
                day, twelve, more, ..
            } => {
                let all = twelve.iter().chain(more);
                let ids: Vec<_> = all.map(|offer| offer.pick.video.id.clone()).collect();
                Some((*day, ids))
            }
            _ => None,
        };
        let before = self.today.as_ref().and_then(pages);
        let lit = before.zip(pages(&today)).and_then(|(before, now)| {
            let lit = before.1.get(self.today_lit)?;
            (before.0 == now.0).then(|| now.1.iter().position(|id| id == lit))?
        });
        self.today_lit = lit.unwrap_or(0);
        self.today = Some(today);
    }

    fn more_like(&mut self, video: &VideoId, offers: Result<Vec<Offer>, Trouble>) {
        let asked = self
            .way
            .iter()
            .any(|place| matches!(place, Place::MoreLikeThis(of) if of.id == *video));
        if !asked {
            return;
        }
        match offers {
            Ok(offers) => {
                self.like.told = Told::There;
                self.like.offers = offers;
            }
            Err(trouble) => self.like.told = Told::Trouble(trouble),
        }
    }

    /// The videos of the page where he is, when that is no list.
    fn offers(&self) -> Option<(&[Offer], &[Offer], usize)> {
        match (self.place(), &self.today) {
            (Place::Today, Some(Today::Page { twelve, more, .. })) => {
                Some((twelve.as_slice(), more.as_slice(), self.today_lit))
            }
            (Place::MoreLikeThis(_), _) => Some((
                self.like.offers.as_slice(),
                Default::default(),
                self.like.lit,
            )),
            _ => None,
        }
    }

    /// The picture of a video, when some page showed it.
    fn known_picture(&mut self, id: &VideoId) -> Option<Picture> {
        let first = match &self.today {
            Some(Today::Page { twelve, more, .. }) => Some(twelve.iter().chain(more)),
            _ => None,
        };
        let mut offers = first.into_iter().flatten().chain(&self.like.offers);
        let offer = offers.find(|offer| offer.pick.video.id == *id);
        if let Some(picture) = offer.and_then(|offer| offer.picture.clone()) {
            return Some(picture);
        }
        self.all_videos()
            .flat_map(|videos| videos.rows.shown())
            .find(|row| row.video.id == *id)?
            .picture
    }

    fn picture(&mut self, id: &VideoId, picture: &Picture) {
        if let Some(watching) = self.watching.as_mut().filter(|open| open.has(id)) {
            watching.picture(picture);
        }
        let first = match &mut self.today {
            Some(Today::Page { twelve, more, .. }) => Some(twelve.iter_mut().chain(more)),
            _ => None,
        };
        let offers = first.into_iter().flatten().chain(&mut self.like.offers);
        for offer in offers.filter(|offer| offer.pick.video.id == *id) {
            offer.picture = Some(picture.clone());
        }
        for videos in self.all_videos() {
            videos.rows.change(|row| {
                if row.video.id == *id {
                    row.picture = Some(picture.clone());
                }
            });
        }
    }

    fn videos(&self) -> Option<&Videos> {
        match self.place() {
            Place::New => Some(&self.new),
            Place::History => Some(&self.history),
            Place::Search => Some(&self.found),
            Place::Channel(_) => self.channel.as_ref().map(|opened| &opened.videos),
            Place::Playlist => Some(&self.playlist.1),
            _ => None,
        }
    }

    fn videos_mut(&mut self) -> Option<&mut Videos> {
        match self.place().clone() {
            Place::New => Some(&mut self.new),
            Place::History => Some(&mut self.history),
            Place::Search => Some(&mut self.found),
            Place::Channel(_) => self.channel.as_mut().map(|opened| &mut opened.videos),
            Place::Playlist => Some(&mut self.playlist.1),
            _ => None,
        }
    }

    fn wants_picture(&self) -> Option<Ask> {
        if let Some((twelve, more, lit)) = self.offers() {
            let offer = twelve.iter().chain(more).nth(lit)?;
            let missing = offer.picture.is_none();
            return missing.then(|| Ask::Picture(offer.pick.video.id.clone()));
        }
        self.videos().and_then(Videos::wants_picture)
    }

    /// The light goes to a row, or to a video of the first page. It asks for the picture when that is missing.
    pub fn light(&mut self, row: usize) -> Option<Ask> {
        if let Some((twelve, more, lit)) = self.offers() {
            let row = row.min((twelve.len() + more.len()).saturating_sub(1));
            if row == lit {
                return None;
            }
            self.settle();
            if *self.place() == Place::Today {
                self.today_lit = row;
            } else {
                self.like.lit = row;
            }
            return self.wants_picture();
        }
        self.settle();
        let videos = self.videos_mut()?;
        videos.lit = row.min(videos.rows.shown().len().saturating_sub(1));
        videos.wants_picture()
    }

    /// He swiped a row away. Only New has something to put away (D43).
    pub fn swipe(&mut self, row: usize) -> Option<Ask> {
        if *self.place() != Place::New {
            return None;
        }
        self.light(row);
        let video = self.new.rows.shown().get(row)?.video.id.clone();
        let deed = Deed::PutAway(video);
        self.done.push(deed.clone());
        Some(Ask::Do(deed))
    }

    /// He goes on to something else, so nothing waits for an undo any more.
    fn settle(&mut self) {
        self.sure = None;
        if self.done.is_empty() {
            return;
        }
        self.done.clear();
        self.all_videos().for_each(|videos| {
            videos.rows.settle();
            videos.lit = videos.lit.min(videos.rows.shown().len().saturating_sub(1));
        });
        if let Ok(followed) = &mut self.followed {
            followed.settle();
        }
        if let Ok(refused) = &mut self.refused {
            refused.settle();
        }
    }

    /// Time passed. True when the page looks different now.
    pub fn tick(&mut self, now: Timestamp) -> bool {
        let sure = self.sure.take_if(|(_, until)| *until <= now);
        let read = self.not_done.take_if(|(_, until)| *until <= now);
        let watching = self.open_here().is_some_and(|watching| watching.tick(now));
        sure.is_some() || read.is_some() || watching
    }

    /// When [`Pages::tick`] has something to do.
    #[must_use]
    pub fn next_tick(&self) -> Option<Timestamp> {
        let sure = self.sure.iter().map(|(_, until)| *until);
        let here = matches!(self.place(), Place::Watching(_));
        let watching = self.watching.as_ref().filter(|_| here);
        sure.chain(self.not_done.iter().map(|(_, until)| *until))
            .chain(watching.and_then(Watching::next_tick))
            .min()
    }

    /// What the app hears before the answer to the last press: a video that waits, or ends.
    pub fn before(&mut self) -> Option<Ask> {
        self.before.take()
    }

    fn go(&mut self, place: Place) -> Option<Ask> {
        self.settle();
        self.leave_video();
        self.aside = None;
        self.open = None;
        if matches!(place, Place::Watching(_)) {
            // The next video takes the place of the one before it, and begins anew.
            self.watching = None;
            self.before = None;
        }
        self.make(&place);
        match place {
            Place::Today => self.way.truncate(1),
            // The tools are always there, so they lead to a place and not deeper.
            Place::New | Place::History | Place::Search | Place::Settings => {
                self.way.truncate(1);
                self.way.push(place);
            }
            deeper if *self.place() == deeper => {}
            deeper => self.way.push(deeper),
        }
        self.end_video();
        // The videos of a playlist come with their link.
        match self.place() {
            Place::Watching(video) => Some(Ask::Watch((**video).clone())),
            place => page_of(place, &self.search)
                .filter(|page| *page != Page::Playlist)
                .map(Ask::Show),
        }
    }

    /// Makes a page empty that shows something else until now. True when it did.
    fn make(&mut self, place: &Place) -> bool {
        match place {
            Place::Channel(id) if self.channel.as_ref().is_none_or(|opened| opened.id != *id) => {
                self.channel = Some(Opened {
                    channel: self.known_channel(id),
                    id: id.clone(),
                    follows: false,
                    videos: Videos::default(),
                });
                true
            }
            Place::MoreLikeThis(video) if self.like.of.as_ref() != Some(&video.id) => {
                self.like = Like {
                    of: Some(video.id.clone()),
                    ..Like::default()
                };
                true
            }
            Place::Watching(video) if self.watching.as_ref().is_none_or(|open| !open.is(video)) => {
                let picture = self.known_picture(&video.id);
                self.films += 1;
                self.watching = Some(Watching::open((**video).clone(), picture, self.films));
                true
            }
            _ => false,
        }
    }

    /// The video that is open, when he looks at it.
    fn open_here(&mut self) -> Option<&mut Watching> {
        let here = matches!(self.place(), Place::Watching(_));
        self.watching.as_mut().filter(|_| here)
    }

    /// He goes from a video to another page: it waits at its place.
    fn leave_video(&mut self) {
        self.habits.full = false;
        if let Some(watching) = self.open_here()
            && watching.runs()
        {
            watching.wait();
            self.before = Some(Ask::Control(Control::Pause));
        }
    }

    /// No way leads back to the video, so it ends.
    fn end_video(&mut self) {
        let Some(watching) = &self.watching else {
            return;
        };
        let mut way = self.way.iter();
        if !way.any(|place| matches!(place, Place::Watching(video) if watching.is(video))) {
            self.watching = None;
            self.before = Some(Ask::Control(Control::Stop));
        }
    }

    fn back(&mut self) -> Option<Ask> {
        self.settle();
        self.open = None;
        // The whole screen first, and then the video.
        if std::mem::take(&mut self.habits.full) || self.way.len() < 2 {
            return None;
        }
        self.way.pop();
        self.end_video();
        // A page deeper in was the same kind of page about something else.
        let place = self.place().clone();
        if !self.make(&place) {
            return None;
        }
        match place {
            Place::Watching(video) => {
                self.before = None;
                Some(Ask::Watch(*video))
            }
            place => page_of(&place, &self.search).map(Ask::Show),
        }
    }

    /// A channel that some list already named, so that its page has a name at once.
    fn known_channel(&mut self, id: &ChannelId) -> Option<Channel> {
        self.all_videos()
            .flat_map(|videos| videos.rows.shown())
            .map(|row| row.video.channel)
            .find(|channel| channel.id == *id)
    }

    /// He pressed something. The app hears what comes out of it.
    pub fn press(&mut self, act: Act, now: &ZonedDateTime) -> Option<Ask> {
        match act {
            Act::Go(place) => return self.go(place),
            Act::Back => return self.back(),
            Act::Watch(video) => return self.go(Place::Watching(Box::new(video))),
            Act::Browser(video) => return Some(Ask::Open(crate::messages::Outside::Video(video))),
            Act::Do(deed) => {
                // In a list of names he may do the same to several, one after the other.
                if !matches!(self.place(), Place::Followed | Place::Refused) {
                    self.settle();
                }
                self.done.push(deed.clone());
                return Some(Ask::Do(deed));
            }
            Act::Undo(deed) => {
                self.done.retain(|done| *done != deed);
                return Some(Ask::Undo(deed));
            }
            Act::AreYouSure(video) => {
                self.sure = Some((video, now.timestamp() + TIME_TO_BE_SURE));
            }
            Act::Forget(video) => {
                self.sure = None;
                return Some(Ask::Forget(video));
            }
            Act::More => return page_of(self.place(), &self.search).map(Ask::More),
            Act::ShowToday => return Some(Ask::ShowToday),
            Act::Again => return page_of(self.place(), &self.search).map(Ask::Show),
            Act::Open(filter) => self.open = (self.open != Some(filter)).then_some(filter),
            Act::When(when) => {
                self.search.when = when;
                return self.search_again();
            }
            Act::Length(length) => {
                self.search.length = length;
                return self.search_again();
            }
            Act::Change(setting) => return Some(Ask::Change(setting)),
            Act::ChooseExport => return Some(Ask::ChooseExport),
            Act::BeginAgain => return Some(Ask::BeginAgain),
            Act::Outside(outside) => return Some(Ask::Open(outside)),
            Act::PlayOrPause
            | Act::TenSeconds(_)
            | Act::GoBack
            | Act::TryOnce
            | Act::TryAgain
            | Act::Menu
            | Act::Full
            | Act::Control(_) => return self.press_while_watching(act, now.timestamp()),
        }
        None
    }

    fn press_while_watching(&mut self, act: Act, now: Timestamp) -> Option<Ask> {
        if act == Act::Full {
            self.habits.full = !self.habits.full;
        }
        if let Act::Control(control) = &act {
            match control {
                Control::Speed(speed) => self.habits.speed = *speed,
                Control::Quality(lines) => self.habits.lines = *lines,
                _ => {}
            }
        }
        let watching = self.open_here()?;
        watching.touched(now);
        match act {
            Act::PlayOrPause => Some(watching.play_or_pause(now)),
            Act::TenSeconds(on) => Some(watching.ten_seconds(on, now)),
            Act::GoBack => Some(watching.go_back()),
            Act::TryOnce => Some(watching.try_once()),
            Act::TryAgain => Some(watching.try_again()),
            Act::Menu => {
                watching.menu(now);
                None
            }
            Act::Control(control) => {
                if let Control::Captions(track) = control {
                    watching.chose_captions(track);
                }
                Some(Ask::Control(control))
            }
            _ => None,
        }
    }

    /// A tap on the picture of the video.
    pub fn tap_video(&mut self, now: Timestamp) {
        if let Some(watching) = self.open_here() {
            watching.tap(now);
        }
    }

    /// The mouse moved over the video.
    pub fn point_at_video(&mut self, now: Timestamp) {
        if let Some(watching) = self.open_here() {
            watching.show(now);
        }
    }

    /// His hand is on the strip, at this moment of the video. `None`: he took it away without a wish.
    pub fn hold(&mut self, at_ms: Option<u32>) {
        if let Some(watching) = self.open_here() {
            match at_ms {
                Some(at_ms) => watching.holds(at_ms),
                None => watching.drops(),
            }
        }
    }

    /// His hand leaves the strip. `px`: how many ms of the video one px of the strip has.
    pub fn let_go(&mut self, px: f64, now: Timestamp) -> Option<Ask> {
        self.open_here()?.lets_go(px, now)
    }

    /// He changed the line that he types in.
    pub fn typed(&mut self, text: &str) {
        match self.place() {
            Place::Search => text.clone_into(&mut self.typed),
            Place::Followed => text.clone_into(&mut self.looks_for),
            _ => {}
        }
    }

    /// He is done typing. Only then YouTube is asked, because it hears one request every two seconds.
    pub fn enter(&mut self) -> Option<Ask> {
        if *self.place() != Place::Search {
            return None;
        }
        let words = self.typed.trim().to_owned();
        if words == self.search.words {
            return None;
        }
        self.search.words = words;
        self.search_again()
    }

    fn search_again(&mut self) -> Option<Ask> {
        self.open = None;
        if self.search.words.is_empty() {
            self.found = Videos {
                told: Told::There,
                ..Videos::default()
            };
            return None;
        }
        self.found = Videos::default();
        Some(Ask::Show(Page::Search(self.search.clone())))
    }

    /// What the window shows now.
    #[must_use]
    pub fn shown(&self, now: &ZonedDateTime) -> Shown {
        let alone = match (&self.library, &self.aside) {
            (Some(trouble), _) => Some(sayings::no_library(trouble, now)),
            (_, Some(folder)) => Some(sayings::began_again(folder)),
            _ => None,
        };
        if let Some(saying) = alone {
            return Shown {
                place: Place::Today,
                view: View::Saying(saying),
                back: false,
                bare: true,
                notice: None,
            };
        }
        // A video has the window for itself, with keys of its own.
        let watching = matches!(self.place(), Place::Watching(_));
        Shown {
            place: self.place().clone(),
            view: self.view(now),
            back: self.way.len() > 1 && !watching,
            bare: watching,
            notice: self.notice(now).filter(|_| !watching),
        }
    }

    /// One line. What he just did comes before what the day says.
    fn notice(&self, now: &ZonedDateTime) -> Option<Notice> {
        if let Some((trouble, _)) = &self.not_done {
            let sentences::Sentence { what, next } = sentences::not_done(trouble, now);
            return Some(Notice {
                text: what,
                more: Some(next),
                act: None,
            });
        }
        match (self.place(), &self.today) {
            (
                Place::Today,
                Some(Today::Page {
                    notice: Some(notice),
                    ..
                }),
            ) => Some(first::notice(notice, now)),
            (Place::MoreLikeThis(video), _) => Some(Notice {
                text: format!("More like {}", crate::layout::shorten(&video.title)),
                more: None,
                act: None,
            }),
            _ => None,
        }
    }

    fn choices(&self, endless: bool) -> View {
        let Some((twelve, more, lit)) = self.offers() else {
            return View::Nothing;
        };
        let offline = matches!(
            &self.today,
            Some(Today::Page {
                notice: Some(messages::Notice::Offline),
                ..
            })
        );
        let choices = first::choices((twelve, more), lit, &self.done, (endless, offline));
        if choices.pages.is_empty() {
            return View::Nothing;
        }
        View::Videos(Box::new(choices))
    }

    fn view(&self, now: &ZonedDateTime) -> View {
        let done = &self.done;
        let saying = match self.place() {
            Place::Today => return self.first(now),
            Place::New => return self.list(Kind::New, lists::head(Name::Page("New".into())), now),
            Place::History => {
                return self.list(
                    Kind::History,
                    lists::head(Name::Page("History".into())),
                    now,
                );
            }
            Place::Search => {
                let mut head = lists::head(Name::Field {
                    typed: self.typed.clone(),
                    hint: "Search YouTube".into(),
                });
                head.filters = lists::filters(&self.search, self.open);
                return self.list(Kind::Search, head, now);
            }
            Place::Channel(_) => return self.list(Kind::Channel, self.channel_head(), now),
            Place::MoreLikeThis(_) => match &self.like.told {
                Told::There if self.like.offers.is_empty() => sayings::nothing_like_it(),
                Told::There | Told::Looking => return self.choices(false),
                Told::Trouble(trouble) => sayings::trouble("More like this", trouble, now),
            },
            Place::Watching(_) => {
                return self.watching.as_ref().map_or(View::Nothing, |watching| {
                    View::Watching(Box::new(watching.shown(&self.habits, now)))
                });
            }
            Place::Playlist => {
                let head = lists::head(Name::Page(self.playlist.0.clone()));
                return self.list(Kind::Playlist, head, now);
            }
            Place::Settings => sayings::settings(self.settings.as_ref()),
            Place::Import => sayings::import(&self.import, now),
            Place::Followed => match &self.followed {
                Ok(list) => sayings::followed(&list.shown(), done, &self.looks_for, now),
                Err(trouble) => sayings::trouble("Channels you follow", trouble, now),
            },
            Place::Refused => match &self.refused {
                Ok(list) => sayings::refused(&list.shown(), done, self.more_refused, now),
                Err(trouble) => sayings::trouble("Not for me", trouble, now),
            },
        };
        View::Saying(saying)
    }

    fn channel_head(&self) -> crate::list::Head<Act> {
        let opened = self.channel.as_ref();
        let channel = opened.and_then(|opened| opened.channel.as_ref());
        let mut head = lists::head(Name::Page(
            channel.map_or_else(String::new, |channel| channel.name.clone()),
        ));
        head.follow = opened
            .zip(channel)
            .map(|(opened, channel)| lists::follow(channel, opened.follows));
        head
    }

    fn first(&self, now: &ZonedDateTime) -> View {
        match &self.today {
            None => View::Nothing,
            Some(Today::Page { twelve, more, .. }) if twelve.is_empty() && more.is_empty() => {
                View::Saying(sayings::nothing_today())
            }
            Some(Today::Page { more, .. }) => {
                let on = self.settings.as_ref().is_some_and(|now| now.endless);
                self.choices(on || !more.is_empty())
            }
            Some(Today::NothingToStartFrom) => View::Saying(sayings::start()),
            Some(Today::BeingChosen) => View::Saying(sayings::being_chosen()),
            Some(Today::WaitsForCharger) => View::Saying(sayings::waits_for_the_charger()),
            Some(Today::Trouble(trouble)) => View::Saying(sayings::no_first_page(trouble, now)),
        }
    }

    fn list(&self, kind: Kind, head: crate::list::Head<Act>, now: &ZonedDateTime) -> View {
        let videos = self.videos();
        let rows = videos.map(|videos| videos.rows.shown()).unwrap_or_default();
        let showing = Showing {
            now,
            done: &self.done,
            sure: self.sure.as_ref().map(|(video, _)| video),
        };
        let more = videos.map_or(&More::End, |videos| &videos.more);
        let mut content = lists::content(kind, head, &rows, more, &showing);
        content.nothing = match videos.map(|videos| &videos.told) {
            Some(Told::Trouble(trouble)) => {
                content.items.clear();
                Some(lists::trouble(trouble, now))
            }
            Some(Told::There) => lists::empty(kind, &self.search),
            _ => None,
        };
        let lit = videos
            .filter(|_| !content.items.is_empty())
            .map(|videos| videos.lit);
        View::List {
            content: Box::new(content),
            lit,
        }
    }

    /// The picture of the video in the light: where its files are.
    #[must_use]
    pub fn lit_picture(&self) -> Option<Picture> {
        let videos = self.videos()?;
        videos.rows.shown().into_iter().nth(videos.lit)?.picture
    }
}

/// Which question belongs to a place.
fn page_of(place: &Place, search: &Search) -> Option<Page> {
    match place {
        Place::New => Some(Page::New),
        Place::History => Some(Page::History),
        Place::Search => (!search.words.is_empty()).then(|| Page::Search(search.clone())),
        Place::Channel(id) => Some(Page::Channel(id.clone())),
        Place::MoreLikeThis(video) => Some(Page::MoreLikeThis(video.id.clone())),
        Place::Settings => Some(Page::Settings),
        Place::Followed => Some(Page::Followed),
        Place::Refused => Some(Page::Refused),
        Place::Playlist => Some(Page::Playlist),
        Place::Today | Place::Import | Place::Watching(_) => None,
    }
}
