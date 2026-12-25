//! The video that is open: what he sees of it after each message and each press, and what goes away by itself.

use jiff::{SignedDuration, Timestamp, ZonedDateTime};
use trochlea_core::{ChannelId, Trouble, Video, VideoId};

use super::{
    act::{Act, Place},
    sentences::{self, Stuck},
};
use crate::{
    messages::{About, Ask, Control, Cut, Extra, Moment, Part, Picture, Playback},
    words::clock,
};

/// The controls go after so long, while the video plays and nobody touches them.
const TIME_TO_REACH: SignedDuration = SignedDuration::from_secs(4);
/// "Go back" stays for so long.
const TIME_TO_GO_BACK: SignedDuration = SignedDuration::from_secs(10);
/// One small line stays for so long.
const TIME_TO_READ: SignedDuration = SignedDuration::from_secs(8);
/// One press on the arrows.
const TEN: i64 = 10_000;
/// A hand that comes back to where it began wants nothing. So near, in ms for each px of the strip.
const NEAR: f64 = 8.0;

const SPEEDS: [(u16, &str); 6] = [
    (50, "0.5×"),
    (75, "0.75×"),
    (100, "1×"),
    (125, "1.25×"),
    (150, "1.5×"),
    (200, "2×"),
];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Phase {
    /// He pressed Play, and no frame is there yet.
    #[default]
    Opening,
    Playing,
    Paused,
    /// The stream is late.
    Waiting,
    Ended,
}

/// What was skipped, or one small line about something that the video goes on without.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Note {
    pub text: String,
    /// It can be taken back (D40).
    pub back: bool,
}

/// Everything that stands on the screen while a video is open.
#[derive(Clone, Debug, PartialEq)]
pub struct Watched {
    pub video: Video,
    /// The same video opened again is another film.
    pub number: u32,
    /// The picture that the page showed. It waits there until the first frame.
    pub picture: Option<Picture>,
    pub follows: bool,
    pub length_ms: u32,
    /// Where he is, or where his hand is on the strip.
    pub at_ms: u32,
    /// Where he was before his hand took the time.
    pub held_from: Option<u32>,
    pub phase: Phase,
    pub controls: bool,
    pub note: Option<Note>,
    pub cuts: Vec<Cut>,
    pub moments: Vec<Moment>,
    pub caption: Option<String>,
    /// Rows of words: speed, sharpness and captions, whether each is chosen, and what it does.
    pub menu: Option<Vec<Vec<(String, bool, Act)>>>,
    pub stuck: Option<Stuck>,
    /// The picture has the whole screen.
    pub full: bool,
}

/// What is known of the video that is open.
#[derive(Debug)]
pub(super) struct Watching {
    video: Video,
    /// How many videos were opened before this one. The same video opened twice is not the same film.
    number: u32,
    picture: Option<Picture>,
    about: Option<About>,
    length_ms: u32,
    at_ms: u32,
    held: Option<u32>,
    phase: Phase,
    /// Until when the controls stay. `None`: they are not there.
    shown: Option<Timestamp>,
    /// He asked for them himself, while the video still opened.
    asked: bool,
    /// Its first frame was there.
    began: bool,
    note: Option<(Note, Timestamp)>,
    menu: bool,
    lines: Vec<u32>,
    captions: Option<usize>,
    caption: Option<String>,
    trouble: Option<Trouble>,
    /// He tried once although YouTube refused.
    tried: bool,
}

/// What stays from one video to the next.
#[derive(Clone, Copy, Debug)]
pub(super) struct Habits {
    pub speed: u16,
    pub lines: Option<u32>,
    pub full: bool,
}

impl Default for Habits {
    fn default() -> Self {
        Self {
            speed: 100,
            lines: None,
            full: false,
        }
    }
}

const fn part(part: Part) -> &'static str {
    match part {
        Part::Sponsor => "Sponsor skipped",
        Part::OwnAd => "Ad for the channel skipped",
        Part::Reminder => "Reminder skipped",
        Part::Intro => "Intro skipped",
        Part::Credits => "Credits skipped",
        Part::Preview => "Preview skipped",
    }
}

impl Watching {
    pub fn open(video: Video, picture: Option<Picture>, number: u32) -> Self {
        Self {
            number,
            length_ms: video.seconds.unwrap_or(0).saturating_mul(1000),
            video,
            picture,
            about: None,
            at_ms: 0,
            held: None,
            phase: Phase::Opening,
            // Until the first frame is there he sees what is coming, and the way back. They only go while it plays.
            shown: Some(Timestamp::UNIX_EPOCH),
            asked: false,
            began: false,
            note: None,
            menu: false,
            lines: Vec::new(),
            captions: None,
            caption: None,
            trouble: None,
            tried: false,
        }
    }

    pub fn is(&self, video: &Video) -> bool {
        self.has(&video.id)
    }

    pub fn has(&self, id: &VideoId) -> bool {
        self.video.id == *id
    }

    pub fn is_from(&self, channel: &ChannelId) -> bool {
        self.video.channel.id == *channel
    }

    /// It plays, or would when the stream came.
    pub const fn runs(&self) -> bool {
        self.trouble.is_none()
            && matches!(self.phase, Phase::Playing | Phase::Waiting | Phase::Opening)
    }

    pub fn about(&mut self, about: About) {
        if about.video.id != self.video.id {
            return;
        }
        if let Some(seconds) = about.video.seconds
            && self.phase == Phase::Opening
        {
            self.length_ms = seconds.saturating_mul(1000);
        }
        self.video = about.video.clone();
        self.about = Some(about);
    }

    pub fn follows(&mut self, follows: bool) {
        if let Some(about) = &mut self.about {
            about.follows = follows;
        }
    }

    pub fn picture(&mut self, picture: &Picture) {
        self.picture = Some(picture.clone());
    }

    /// The player said something.
    pub fn told(&mut self, playback: Playback, now: Timestamp) {
        if !matches!(playback, Playback::Trouble(_) | Playback::Without { .. }) {
            self.trouble = None;
        }
        match playback {
            Playback::Opened {
                length_ms, lines, ..
            } => {
                self.length_ms = length_ms;
                self.lines = lines;
                self.tried = false;
                self.begins(now);
            }
            Playback::Playing { at_ms } => self.goes(Phase::Playing, at_ms, now),
            Playback::Paused { at_ms } => self.goes(Phase::Paused, at_ms, now),
            Playback::Waiting { at_ms } => self.goes(Phase::Waiting, at_ms, now),
            Playback::Skipped(cut) => {
                self.at_ms = cut.to_ms;
                self.note = Some((
                    Note {
                        text: part(cut.part).to_owned(),
                        back: true,
                    },
                    now + TIME_TO_GO_BACK,
                ));
            }
            Playback::Caption(text) => self.caption = text,
            Playback::Ended => {
                self.phase = Phase::Ended;
                self.at_ms = self.length_ms;
                self.caption = None;
                self.note = None;
                self.menu = false;
                self.held = None;
                self.shown = Some(now);
            }
            Playback::Without { what, why } => {
                self.note = Some((
                    Note {
                        text: without(what, &why),
                        back: false,
                    },
                    now + TIME_TO_READ,
                ));
            }
            Playback::Trouble(why) => {
                self.trouble = Some(why);
                self.held = None;
                self.menu = false;
                self.note = None;
                self.caption = None;
            }
        }
    }

    /// The first frame is there. Nothing lies on the picture then, unless he asked for it.
    fn begins(&mut self, now: Timestamp) {
        if !self.began {
            self.began = true;
            self.phase = Phase::Playing;
            self.shown = self.asked.then_some(now + TIME_TO_REACH);
        }
    }

    fn goes(&mut self, phase: Phase, at_ms: u32, now: Timestamp) {
        self.at_ms = at_ms;
        match phase {
            Phase::Playing if !self.began => self.begins(now),
            // It waits for its first bytes. For him that is still the opening.
            Phase::Waiting if !self.began => {}
            _ => {
                if phase == Phase::Playing && self.phase != Phase::Playing && self.shown.is_some() {
                    self.shown = Some(now + TIME_TO_REACH);
                }
                self.phase = phase;
            }
        }
    }

    /// He touched something, so everything stays a little longer.
    pub fn touched(&mut self, now: Timestamp) {
        if self.shown.is_some() {
            self.shown = Some(now + TIME_TO_REACH);
        }
    }

    /// The controls come, also without a tap: a mouse that moves has no other way to ask.
    pub fn show(&mut self, now: Timestamp) {
        self.asked = true;
        self.shown = Some(now + TIME_TO_REACH);
    }

    /// A tap on the picture.
    pub fn tap(&mut self, now: Timestamp) {
        if self.menu {
            self.menu = false;
            self.show(now);
        } else if self.controls(now) && self.phase == Phase::Playing {
            self.shown = None;
        } else {
            self.show(now);
        }
    }

    /// Whether the controls are there. They only go while the video plays: everything else needs them.
    fn controls(&self, now: Timestamp) -> bool {
        let stays = self.phase != Phase::Playing || self.menu || self.held.is_some();
        self.shown.is_some_and(|until| stays || until > now)
    }

    /// The hand is on the strip.
    pub fn holds(&mut self, at_ms: u32) {
        self.held = Some(at_ms.min(self.length_ms));
    }

    /// It lets go. `px`: how many ms one px of the strip has.
    pub fn lets_go(&mut self, px: f64, now: Timestamp) -> Option<Ask> {
        let to_ms = self.held.take()?;
        self.show(now);
        if f64::from(to_ms.abs_diff(self.at_ms)) < NEAR * px {
            return None;
        }
        Some(self.jump(to_ms))
    }

    /// He changed his mind.
    pub fn drops(&mut self) {
        self.held = None;
    }

    fn jump(&mut self, to_ms: u32) -> Ask {
        let to_ms = to_ms.min(self.length_ms);
        self.at_ms = to_ms;
        if self.phase == Phase::Ended {
            self.phase = Phase::Paused;
        }
        Ask::Control(Control::Jump { to_ms })
    }

    pub fn ten_seconds(&mut self, on: bool, now: Timestamp) -> Ask {
        self.touched(now);
        let to = i64::from(self.at_ms) + if on { TEN } else { -TEN };
        self.jump(u32::try_from(to.max(0)).unwrap_or(u32::MAX))
    }

    /// The key in the middle.
    pub fn play_or_pause(&mut self, now: Timestamp) -> Ask {
        self.touched(now);
        let control = match self.phase {
            Phase::Playing | Phase::Waiting | Phase::Opening => {
                self.phase = Phase::Paused;
                Control::Pause
            }
            Phase::Paused => {
                self.phase = Phase::Playing;
                Control::Play
            }
            Phase::Ended => {
                // From the beginning (R7).
                self.at_ms = 0;
                self.phase = Phase::Playing;
                Control::Play
            }
        };
        Ask::Control(control)
    }

    pub fn wait(&mut self) {
        self.phase = Phase::Paused;
    }

    pub fn go_back(&mut self) -> Ask {
        self.note = None;
        Ask::Control(Control::GoBack)
    }

    /// The controls stay until a frame is there, as at the first time.
    fn opens_again(&mut self) {
        self.phase = Phase::Opening;
        self.began = false;
        self.asked = false;
        self.shown = Some(Timestamp::UNIX_EPOCH);
    }

    pub fn try_once(&mut self) -> Ask {
        self.tried = true;
        self.trouble = None;
        self.opens_again();
        Ask::Control(Control::TryOnce)
    }

    pub fn try_again(&mut self) -> Ask {
        self.trouble = None;
        self.opens_again();
        Ask::Control(Control::Play)
    }

    pub fn menu(&mut self, now: Timestamp) {
        self.menu = !self.menu;
        self.show(now);
    }

    pub const fn chose_captions(&mut self, track: Option<usize>) {
        self.captions = track;
    }

    /// Something goes by itself. True when it looks different now.
    pub fn tick(&mut self, now: Timestamp) -> bool {
        let note = self.note.take_if(|(_, until)| *until <= now).is_some();
        let gone = self.shown.is_some() && !self.controls(now);
        if gone {
            self.shown = None;
        }
        note || gone
    }

    pub fn next_tick(&self) -> Option<Timestamp> {
        let plays = self.phase == Phase::Playing && !self.menu && self.held.is_none();
        let controls = self.shown.filter(|_| plays);
        let note = self.note.as_ref().map(|(_, until)| *until);
        controls.into_iter().chain(note).min()
    }

    pub fn shown(&self, habits: &Habits, now: &ZonedDateTime) -> Watched {
        let about = self.about.as_ref();
        let stuck = self
            .trouble
            .as_ref()
            .map(|why| sentences::of_a_video(why, &self.video, self.tried, now));
        Watched {
            video: self.video.clone(),
            number: self.number,
            picture: self.picture.clone(),
            follows: about.is_some_and(|about| about.follows),
            length_ms: self.length_ms,
            at_ms: self.held.unwrap_or(self.at_ms),
            held_from: self.held.map(|_| self.at_ms),
            phase: self.phase,
            controls: self.controls(now.timestamp()),
            note: self.note.as_ref().map(|(note, _)| note.clone()),
            cuts: about.map(|about| about.cuts.clone()).unwrap_or_default(),
            moments: about.map(|about| about.moments.clone()).unwrap_or_default(),
            caption: self.caption.clone(),
            menu: (self.menu && stuck.is_none()).then(|| self.choices(habits)),
            stuck,
            full: habits.full,
        }
    }

    fn choices(&self, habits: &Habits) -> Vec<Vec<(String, bool, Act)>> {
        let speeds = SPEEDS.iter().map(|(speed, text)| {
            (
                (*text).to_owned(),
                *speed == habits.speed,
                Act::Control(Control::Speed(*speed)),
            )
        });
        let sharp = |lines: Option<u32>| Act::Control(Control::Quality(lines));
        let auto = ("Auto".to_owned(), habits.lines.is_none(), sharp(None));
        let lines = self.lines.iter().map(|lines| {
            (
                format!("{lines}p"),
                habits.lines == Some(*lines),
                sharp(Some(*lines)),
            )
        });
        let track = |track: Option<usize>| Act::Control(Control::Captions(track));
        let none = (
            "No captions".to_owned(),
            self.captions.is_none(),
            track(None),
        );
        let names = self.about.iter().flat_map(|about| &about.captions);
        let names = names
            .enumerate()
            .map(|(i, name)| (name.clone(), self.captions == Some(i), track(Some(i))));
        let mut rows: Vec<Vec<_>> = vec![
            speeds.collect(),
            std::iter::once(auto).chain(lines).collect(),
            std::iter::once(none).chain(names).collect(),
        ];
        // A row with one word is no choice.
        rows.retain(|row| row.len() > 1);
        rows
    }
}

/// The video goes on without it (R4).
fn without(what: Extra, why: &Trouble) -> String {
    match what {
        Extra::Skipping => "SponsorBlock does not answer, so nothing is skipped",
        Extra::Captions => "The captions did not come",
        Extra::Saving if matches!(why, Trouble::Disk { .. }) => {
            "The disk refuses, so your place is not kept"
        }
        Extra::Saving => "Your place is not kept",
        Extra::Quality => "This sharpness did not come",
    }
    .to_owned()
}

impl Watched {
    /// The screen has to stay on.
    #[must_use]
    pub fn plays(&self) -> bool {
        self.stuck.is_none() && matches!(self.phase, Phase::Playing | Phase::Waiting)
    }

    /// `9:52`
    #[must_use]
    pub fn now_text(&self) -> String {
        clock(self.at_ms / 1000)
    }

    #[must_use]
    pub fn length_text(&self) -> String {
        clock(self.length_ms / 1000)
    }

    /// Where the words beside the title lead.
    #[must_use]
    pub fn like(&self) -> Act {
        Act::Go(Place::MoreLikeThis(Box::new(self.video.clone())))
    }
}

#[cfg(test)]
#[path = "watching_tests.rs"]
mod tests;
