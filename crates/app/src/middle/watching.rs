//! While a video is open: the player, what the screen shows around the picture, and what happens when it does not play.

use std::{
    io::BufWriter,
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};

use image::{ImageFormat, codecs::jpeg::JpegEncoder};
use jiff::{SignedDuration, Timestamp};
use trochlea_core::{Playable, Trouble, Video, VideoId};
use trochlea_layout::Area;
use trochlea_player::{Command, Event, Extra, InLibrary, Open, Player, Quality, Speed};
use trochlea_screens::messages::{self, About, Control, Cut, Moment, Playback, Tell};
use trochlea_stream::{Occasion, Updated};
use trochlea_youtube::{CaptionTrack, Known, Moments, Part, PartKind, YouTube, captions_for};

use super::{Due, Middle, Word};
use crate::{
    album::Album,
    disk::{self, refused},
    folders::make,
    streams::{Learned, Learning, completed},
};

/// So many pictures out of a video, for the strip to choose from. On a desktop it shows about ten.
const MOMENTS: u32 = 24;
/// The strip is at most 118 px high, and a phone has up to three pixels for each.
const MOMENT_HEIGHT: u32 = 180;
const MOMENTS_AT_MOST: Duration = Duration::from_secs(120);
const JPEG_QUALITY: u8 = 90;
/// GStreamer looks at its plugins when it starts for the first time.
const PLAYER_AT_MOST: Duration = Duration::from_secs(30);
/// A new yt-dlp has 3 MB, and up to three lookups prove it.
const REPAIR_AT_MOST: Duration = Duration::from_secs(5 * 60);
/// A repair is looked for once in this time, however many videos do not play.
const REPAIR_AGAIN: SignedDuration = SignedDuration::from_mins(30);

#[derive(Debug, Default)]
pub(crate) struct Watching {
    pub player: Option<Arc<Player>>,
    getting_ready: bool,
    open: Option<Showing>,
    last: u64,
    /// The last time that somebody looked for a new yt-dlp because videos did not play.
    repaired: Option<Timestamp>,
    /// The link that is followed now, or did not work.
    pub link: Option<String>,
    /// What a link led to: its page, and the second where it begins.
    led: Option<(Known, Option<u32>)>,
}

/// The video that is open.
#[derive(Debug)]
struct Showing {
    number: u64,
    video: Video,
    follows: bool,
    /// Whether parts are skipped. Missing until the library said it, and the video waits for that.
    skips: Option<bool>,
    /// The second of a link, until the first frame is there.
    begins: Option<u32>,
    /// He gave the order, and the player began with it. What it says before that belongs to the video before.
    begun: bool,
    asked_for_page: bool,
    /// The language of the sound, once a stream was found.
    language: Option<Option<String>>,
    known: Option<Known>,
    tracks: Vec<CaptionTrack>,
    moments: Vec<Moment>,
    cuts: Vec<Cut>,
    /// It does not go on, so many tries ago.
    failed: Option<u32>,
    /// It stands still until he presses Play: he paused it, looks at another page, or watches it in the browser. The app
    /// may get it ready meanwhile, and never lets it play.
    waits: bool,
    /// He went to another page since it played.
    away: bool,
}

impl Watching {
    pub const fn is_open(&self) -> bool {
        self.open.is_some()
    }

    pub fn comes_from_a_link(&mut self, known: Known, at_seconds: Option<u32>) {
        self.led = Some((known, at_seconds));
    }

    /// The video that is open, when it still is the one of that number.
    fn one(&mut self, number: u64) -> Option<&mut Showing> {
        self.open.as_mut().filter(|open| open.number == number)
    }
}

impl Showing {
    fn about(&self) -> About {
        About {
            video: self.video.clone(),
            follows: self.follows,
            captions: self.tracks.iter().map(|track| track.name.clone()).collect(),
            moments: self.moments.clone(),
            cuts: self.cuts.clone(),
        }
    }
}

/// Captions by hand in every language, and by machine only those of the sound: a video with dubs has a track by machine
/// for each of them, and all but one belong to a sound that nobody hears. The one that fits the sound comes first.
fn tracks(all: &[CaptionTrack], language: Option<&str>) -> Vec<CaptionTrack> {
    let (by_machine, by_hand): (Vec<_>, Vec<_>) =
        all.iter().cloned().partition(|track| track.by_machine);
    let heard = captions_for(&by_machine, language).cloned();
    let mut tracks: Vec<CaptionTrack> = by_hand.into_iter().chain(heard).collect();
    if let Some(best) = captions_for(&tracks, language).cloned() {
        // `false` sorts first.
        tracks.sort_by_key(|track| *track != best);
    }
    tracks
}

const fn as_shown(kind: PartKind) -> messages::Part {
    match kind {
        PartKind::Sponsor => messages::Part::Sponsor,
        PartKind::OwnAd => messages::Part::OwnAd,
        PartKind::Reminder => messages::Part::Reminder,
        PartKind::Intro => messages::Part::Intro,
        PartKind::Credits => messages::Part::Credits,
        PartKind::Preview => messages::Part::Preview,
    }
}

const fn cut(part: &Part) -> Cut {
    Cut {
        from_ms: part.from_ms,
        to_ms: part.to_ms,
        part: as_shown(part.kind),
    }
}

/// What the screen hears of an event. `None` when it is told in another way.
fn heard(event: &Event) -> Option<Playback> {
    Some(match event.clone() {
        Event::Opened {
            length_ms,
            lines,
            now,
        } => Playback::Opened {
            length_ms,
            lines,
            now,
        },
        Event::Playing { at_ms } => Playback::Playing { at_ms },
        Event::Paused { at_ms } => Playback::Paused { at_ms },
        Event::Waiting { at_ms } => Playback::Waiting { at_ms },
        Event::Skipped {
            from_ms,
            to_ms,
            kind,
        } => Playback::Skipped(Cut {
            from_ms,
            to_ms,
            part: as_shown(kind),
        }),
        Event::Caption(text) => Playback::Caption(text),
        Event::Ended => Playback::Ended,
        Event::Without { what, why } => Playback::Without {
            what: match what {
                Extra::Skipping => messages::Extra::Skipping,
                Extra::Captions => messages::Extra::Captions,
                Extra::Saving => messages::Extra::Saving,
                Extra::Quality => messages::Extra::Quality,
            },
            why,
        },
        Event::Trouble(why) => Playback::Trouble(why),
        Event::WillSkip(_) => return None,
    })
}

/// When a video is tried again that did not play. `None`: another try would end the same way.
fn again(why: &Trouble, tries: u32, now: Timestamp) -> Option<Timestamp> {
    let after = |first: u64, most: u64| {
        let seconds = (first << tries.min(6)).min(most);
        now.checked_add(Duration::from_secs(seconds)).ok()
    };
    match why {
        // A second later, because both sides round.
        Trouble::Refused { until } => until.checked_add(Duration::from_secs(1)).ok(),
        Trouble::Offline => after(5, 60),
        Trouble::NotAnswering => after(30, 300),
        // The repair of yt-dlp says when.
        Trouble::Changed { .. } => after(3600, 3600),
        _ => None,
    }
}

impl Middle {
    /// Gets the parts for watching ready before he presses Play.
    pub(crate) fn warm_up(&mut self) {
        self.get_ready();
        let streams = self.streams.clone();
        self.beside(
            self.asks_youtube("yt-dlp").at_most(MOMENTS_AT_MOST),
            move || streams.get().map(drop),
            |_, opened| {
                if let Err(why) = opened {
                    // He hears it when he plays something.
                    tracing::warn!(%why, "yt-dlp does not open");
                }
            },
        );
    }

    fn get_ready(&mut self) {
        let Some(library) = self.library.clone() else {
            return;
        };
        if self.watching.player.is_some() || self.watching.getting_ready {
            return;
        }
        self.watching.getting_ready = true;
        let learned = self.words.clone();
        let sources = Learning {
            streams: self.streams.clone(),
            youtube: self.youtube.clone(),
            learned: Box::new(move |what| {
                let _ = learned.send(Word::Do(Box::new(move |middle| middle.learned(what))));
            }),
        };
        let kept = InLibrary {
            library,
            clock: self.world.clock.clone(),
        };
        let (setup, frames, words) = (
            self.world.player.clone(),
            self.frames.clone(),
            self.words.clone(),
        );
        self.beside(
            self.asks_library("the player").at_most(PLAYER_AT_MOST),
            move || {
                let tell = move |event| {
                    let _ = words.send(Word::Player(event));
                };
                Player::new(setup, Arc::new(sources), Arc::new(kept), frames, tell)
            },
            |middle, player| {
                middle.watching.getting_ready = false;
                match player {
                    Ok(player) => {
                        middle.watching.player = Some(Arc::new(player));
                        middle.play(false);
                    }
                    Err(why) if middle.watching.is_open() => {
                        middle.tell(Tell::Playback(Playback::Trouble(why)));
                    }
                    Err(why) => tracing::error!(%why, "there is no player"),
                }
            },
        );
    }

    // He opens a video, and leaves it.

    pub(crate) fn watch(&mut self, video: Video) {
        let Some(library) = self.library.clone() else {
            return;
        };
        self.leave_folder();
        self.due.remove(&Due::TryAgain);
        self.watching.last += 1;
        let number = self.watching.last;
        let led = self.watching.led.take();
        let led = led.filter(|(known, _)| known.video.id == video.id);
        let (known, begins) = led.map_or((None, None), |(known, at)| (Some(known), at));
        let playable = known.as_ref().map(|known| known.playable);
        let showing = Showing {
            number,
            video: known
                .as_ref()
                .map_or_else(|| video.clone(), |known| completed(&video, known)),
            follows: false,
            skips: None,
            begins,
            begun: false,
            asked_for_page: known.is_some(),
            language: None,
            known: None,
            tracks: Vec::new(),
            moments: Vec::new(),
            cuts: Vec::new(),
            failed: None,
            waits: false,
            away: false,
        };
        self.tell(Tell::About(showing.about()));
        self.watching.open = Some(showing);
        if let Some(known) = known {
            self.got_page(number, known);
        }
        // Its page said so already. A lookup would find the same, and costs more.
        let no_use = match playable {
            Some(Playable::OnlyInBrowser) => Some(Trouble::OnlyInBrowser),
            Some(Playable::No) => Some(Trouble::DoesNotPlay {
                why: "YouTube does not give it out".to_owned(),
            }),
            _ => None,
        };
        if let Some(why) = no_use {
            if let Some(player) = &self.watching.player {
                player.send(Command::Stop);
            }
            return self.tell(Tell::Playback(Playback::Trouble(why)));
        }
        let channel = video.channel.id;
        self.in_turn(
            self.asks_library("a video"),
            move || {
                let followed = library.followed()?;
                let follows = followed.iter().any(|one| one.channel.id == channel);
                Ok((follows, library.settings()?.sponsorblock))
            },
            move |middle, answer| {
                let Some(open) = middle.watching.one(number) else {
                    return;
                };
                // Without the library it plays all the same, and the player says what is not saved.
                let (follows, skips) = answer.unwrap_or((false, true));
                open.follows = follows;
                open.skips = Some(skips);
                let about = open.about();
                middle.tell(Tell::About(about));
                middle.play(false);
                middle.get_ready();
            },
        );
    }

    /// Gives the video that is open to the player, as soon as everything for it is there.
    fn play(&mut self, once_more: bool) {
        let Watching { player, open, .. } = &mut self.watching;
        let (Some(player), Some(open)) = (player, open) else {
            return;
        };
        let Some(skip) = open.skips else { return };
        open.begun = false;
        player.open(Open {
            video: open.video.clone(),
            from_ms: open.begins.map(|seconds| seconds.saturating_mul(1000)),
            skip,
            once_more,
        });
        if open.waits {
            // He was faster than the player.
            player.send(Command::Pause);
        }
    }

    /// He goes from a video to another page. The window has paused it already, when it played.
    pub(crate) fn goes_to_a_page(&mut self) {
        let Some(open) = self.watching.open.as_mut().filter(|open| !open.away) else {
            return;
        };
        (open.waits, open.away) = (true, true);
        // That page may name the video, so the player saves the place first.
        self.what_he_watched(None);
    }

    /// He opens this video in the browser, because it does not play here.
    pub(crate) fn watches_it_elsewhere(&mut self, video: &VideoId) {
        let open = self.watching.open.as_mut();
        if let Some(open) = open.filter(|open| open.video.id == *video) {
            open.waits = true;
        }
    }

    pub(crate) fn control(&mut self, control: Control) {
        if let Some(open) = &mut self.watching.open {
            match control {
                Control::Play | Control::TryOnce => (open.waits, open.away) = (false, false),
                Control::Pause => open.waits = true,
                _ => {}
            }
        }
        let send = match control {
            Control::Stop => return self.leave(),
            Control::TryOnce => {
                self.due.remove(&Due::TryAgain);
                return self.play(true);
            }
            Control::Play => {
                self.due.remove(&Due::TryAgain);
                Command::Play
            }
            Control::Pause => Command::Pause,
            Control::Jump { to_ms } => Command::Jump { to_ms },
            Control::Speed(percent) => Command::Speed(Speed::percent(percent)),
            Control::Quality(lines) => {
                Command::Quality(lines.map_or_else(Quality::default, |lines| Quality { lines }))
            }
            Control::Captions(place) => {
                let open = self.watching.open.as_ref();
                Command::Captions(place.and_then(|place| open?.tracks.get(place).cloned()))
            }
            Control::GoBack => Command::GoBack,
            Control::SoundOnly(only) => Command::SoundOnly(only),
        };
        if let Some(player) = &self.watching.player {
            player.send(send);
        }
    }

    /// He leaves the video. What he did with it shows on the pages.
    fn leave(&mut self) {
        self.due.remove(&Due::TryAgain);
        self.leave_folder();
        self.watching.open = None;
        self.what_he_watched(Some(Command::Stop));
    }

    /// He deletes the video that is open. The player ends it, and saves nothing.
    pub(crate) fn leave_if_open(&mut self, video: &VideoId) {
        let is_open = |open: &Showing| open.video.id == *video;
        if self.watching.open.as_ref().is_some_and(is_open) {
            self.due.remove(&Due::TryAgain);
            self.leave_folder();
            self.watching.open = None;
        }
    }

    /// The pages are told again when the player has saved the place.
    fn what_he_watched(&mut self, last: Option<Command>) {
        let player = self.watching.player.clone();
        self.in_turn(
            self.asks_library("the place"),
            move || {
                if let Some(player) = player {
                    if let Some(last) = last {
                        player.send(last);
                    }
                    player.finish();
                }
                Ok(())
            },
            |middle, _| {
                middle.save_new();
                middle.renew();
                middle.look_for_a_start();
            },
        );
    }

    // What the player says.

    pub(crate) fn player_says(&mut self, event: Event) {
        let Some(open) = &mut self.watching.open else {
            return;
        };
        if !open.begun {
            // The first thing that it says of a new video.
            if !matches!(event, Event::Waiting { .. }) {
                return;
            }
            open.begun = true;
        }
        if let Some(playback) = heard(&event) {
            (self.tell)(Tell::Playback(playback));
        }
        match event {
            Event::Opened { .. } => {
                open.failed = None;
                open.begins = None;
            }
            Event::WillSkip(parts) => {
                open.cuts = parts.iter().map(cut).collect();
                let about = open.about();
                self.tell(Tell::About(about));
            }
            Event::Ended => self.what_he_watched(None),
            Event::Trouble(why) => {
                let tries = open.failed.map_or(0, |tries| tries + 1);
                open.failed = Some(tries);
                self.does_not_play(&why, tries);
            }
            _ => {}
        }
    }

    fn does_not_play(&mut self, why: &Trouble, tries: u32) {
        self.what_he_watched(None);
        if let Some(again) = again(why, tries, self.world.moment()) {
            self.due.insert(Due::TryAgain, again);
        }
        if matches!(why, Trouble::Changed { .. }) {
            self.look_for_a_repair();
        }
    }

    /// The video that did not go on. When he does something else meanwhile, it gets ready and waits for him.
    pub(crate) fn try_again(&mut self) {
        let Watching { player, open, .. } = &self.watching;
        let (Some(player), Some(open)) = (player, open) else {
            return;
        };
        if open.failed.is_some() {
            player.send(Command::Play);
            if open.waits {
                player.send(Command::Pause);
            }
        }
    }

    /// yt-dlp finds nothing. A newer one may, or the one before it (D25).
    fn look_for_a_repair(&mut self) {
        let now = self.world.moment();
        let looked = |at: Timestamp| now.duration_since(at).abs() < REPAIR_AGAIN;
        if self.watching.repaired.is_some_and(looked) {
            return;
        }
        self.watching.repaired = Some(now);
        let Some(open) = self.watching.open.as_ref() else {
            return;
        };
        // A video that is surely there. The one that he wants may be the only one that does not play.
        let trial = self
            .shelf
            .one_that_plays()
            .unwrap_or_else(|| open.video.id.clone());
        let (streams, releases) = (self.streams.clone(), self.world.releases.clone());
        self.beside(
            self.asks_youtube("a repair").at_most(REPAIR_AT_MOST),
            move || {
                streams
                    .get()?
                    .update(&*releases, Occasion::LookupsFail, &trial)
            },
            |middle, updated| match updated {
                Ok(Updated::Newer(version) | Updated::WentBack(version)) => {
                    tracing::info!(%version, "another yt-dlp is in use");
                    middle.try_again();
                }
                Ok(other) => tracing::info!(?other, "there is no repair yet"),
                Err(why) => tracing::warn!(%why, "nobody could look for a repair"),
            },
        );
    }

    // What the page of the video says.

    fn learned(&mut self, what: Learned) {
        let (id, page, language) = match what {
            Learned::Page(id, known) => (id, Some(*known), None),
            Learned::Stream(id, language) => (id, None, Some(language)),
        };
        let Some(open) = self
            .watching
            .open
            .as_mut()
            .filter(|open| open.video.id == id)
        else {
            return;
        };
        let number = open.number;
        if let Some(language) = language {
            open.language = Some(language);
            if let Some(known) = &open.known {
                open.tracks = tracks(&known.captions, open.language.clone().flatten().as_deref());
                let about = open.about();
                self.tell(Tell::About(about));
            } else if !std::mem::replace(&mut open.asked_for_page, true) {
                self.ask_for_page(number, id);
            }
        } else if let Some(known) = page {
            open.asked_for_page = true;
            self.got_page(number, known);
        }
    }

    /// Only after the lookup, because the video itself comes first.
    fn ask_for_page(&mut self, number: u64, video: VideoId) {
        let youtube = self.youtube.clone();
        self.beside(
            self.asks_youtube("the page of a video"),
            move || youtube.video(&video),
            move |middle, known| match known {
                Ok(known) => middle.got_page(number, known),
                // The video plays without its captions and its moments.
                Err(why) => tracing::warn!(%why, "the page of the video did not come"),
            },
        );
    }

    fn got_page(&mut self, number: u64, known: Known) {
        let Some(open) = self.watching.one(number) else {
            return;
        };
        open.video = completed(&open.video, &known);
        let language = open.language.clone().flatten();
        open.tracks = tracks(&known.captions, language.as_deref());
        let seconds = open.video.seconds.unwrap_or(0);
        let moments = known
            .moments
            .as_deref()
            .and_then(|description| Moments::read(description, seconds));
        open.known = Some(known);
        let about = open.about();
        self.tell(Tell::About(about));
        if let Some(moments) = moments {
            self.get_moments(number, moments);
        }
    }

    // The strip.

    fn folder_of(&self, number: u64) -> PathBuf {
        // Without the id: a killed app leaves this folder, and it must not say what he watched.
        self.world.folders.watching().join(number.to_string())
    }

    fn leave_folder(&self) {
        if let Some(open) = &self.watching.open
            && let Err(why) = disk::remove(&self.folder_of(open.number))
        {
            tracing::warn!(%why, "the moments of a video stay until the next start");
        }
    }

    fn get_moments(&mut self, number: u64, moments: Moments) {
        let (youtube, album, folder) = (
            self.youtube.clone(),
            self.album.clone(),
            self.folder_of(number),
        );
        self.beside(
            self.asks_youtube("moments").at_most(MOMENTS_AT_MOST),
            move || strip(&moments, &youtube, &album, &folder),
            move |middle, moments| {
                let Some(open) = middle.watching.one(number) else {
                    // He left before they came.
                    let _ = disk::remove(&middle.folder_of(number));
                    return;
                };
                match moments {
                    Ok(moments) => {
                        open.moments = moments;
                        let about = open.about();
                        middle.tell(Tell::About(about));
                    }
                    Err(why) => tracing::warn!(%why, "the strip has no pictures"),
                }
            },
        );
    }
}

/// Cuts the moments out of their sheets, and prepares them.
fn strip(
    moments: &Moments,
    youtube: &YouTube,
    album: &Album,
    folder: &Path,
) -> Result<Vec<Moment>, Trouble> {
    make(folder)?;
    let finder = album.finder()?;
    let mut strip: Vec<Moment> = Vec::new();
    let mut sheet: Option<(String, image::DynamicImage)> = None;
    for moment in moments.strip(MOMENTS, MOMENT_HEIGHT) {
        // A short video has fewer pictures than the strip wants.
        if strip.last().is_some_and(|last| last.at_ms == moment.at_ms) {
            continue;
        }
        if sheet
            .as_ref()
            .is_none_or(|(address, _)| *address != moment.sheet)
        {
            let bytes = youtube.picture(&moment.sheet)?;
            let read = image::load_from_memory_with_format(&bytes, ImageFormat::Jpeg);
            let read = read.map_err(|_| Trouble::Changed {
                what: "moments: a sheet is no JPEG".to_owned(),
            })?;
            sheet = Some((moment.sheet.clone(), read));
        }
        let Some((_, whole)) = &sheet else { continue };
        let (x, y, width, height) = moment.area((whole.width(), whole.height()));
        let picture = folder.join(format!("{:03}.jpg", strip.len()));
        let night = folder.join(format!("{:03}-night.jpg", strip.len()));
        let file = std::fs::File::create(&picture).map_err(|why| refused(&why))?;
        whole
            .crop_imm(x, y, width, height)
            .to_rgb8()
            .write_with_encoder(JpegEncoder::new_with_quality(
                BufWriter::new(file),
                JPEG_QUALITY,
            ))
            .map_err(|why| refused(&why))?;
        let known = finder.prepare_moment(&picture, &night)?;
        strip.push(Moment {
            at_ms: moment.at_ms,
            picture,
            night,
            face: known.face.map(as_drawn),
            contrast: known.contrast,
            look: known.look,
        });
    }
    album.rest();
    Ok(strip)
}

/// The two crates have the same place in a picture, and neither knows the other.
const fn as_drawn(area: trochlea_pictures::Area) -> Area {
    Area {
        left: area.left,
        top: area.top,
        right: area.right,
        bottom: area.bottom,
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn track(language: &str, by_machine: bool) -> CaptionTrack {
        CaptionTrack {
            language: language.to_owned(),
            name: language.to_owned(),
            by_machine,
            address: String::new(),
        }
    }

    #[test]
    fn only_the_machine_captions_of_the_sound_are_offered() {
        let all = [
            track("de", true),
            track("en", true),
            track("fr", false),
            track("en-GB", false),
        ];
        let names = |language| {
            let tracks = tracks(&all, language);
            tracks
                .into_iter()
                .map(|track| track.name)
                .collect::<Vec<_>>()
        };
        assert_eq!(names(Some("en-US")), ["en-GB", "fr", "en"]);
        assert_eq!(names(Some("de")), ["de", "fr", "en-GB"]);
        assert_eq!(names(Some("ja")), ["fr", "en-GB"], "none that fits");
    }

    #[test]
    fn d25_a_refusal_is_tried_again_when_it_ends_and_never_before() {
        let now = Timestamp::UNIX_EPOCH;
        let until = now + SignedDuration::from_mins(15);
        for tries in [0, 7] {
            let next = again(&Trouble::Refused { until }, tries, now).unwrap();
            assert!(next > until && next < until + SignedDuration::from_secs(5));
        }
        let away = |why: &Trouble, tries| {
            again(why, tries, now).map(|next| next.duration_since(now).as_secs())
        };
        assert_eq!(away(&Trouble::Offline, 0), Some(5));
        assert_eq!(away(&Trouble::Offline, 40), Some(60));
        assert_eq!(away(&Trouble::NotAnswering, 9), Some(300));
        for never in [
            Trouble::OnlyInBrowser,
            Trouble::NotFound,
            Trouble::DoesNotPlay { why: String::new() },
        ] {
            assert_eq!(away(&never, 0), None);
        }
    }
}
