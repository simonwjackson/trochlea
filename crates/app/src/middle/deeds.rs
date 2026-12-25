//! What he does: follow, refuse, put away, take back, delete, change a setting, import.
//!
//! Every deed goes to the library first, and then the pages are told again. When it could not be saved he hears that, and
//! the pages stay as they were.

use std::{
    path::PathBuf,
    sync::{Mutex, MutexGuard, PoisonError},
    time::Duration,
};

use jiff::Timestamp;
use trochlea_core::{ChannelId, Trouble, VideoId};
use trochlea_library::{Imported, Library, Refusal as Refused, Setting as Changed, Undo};
use trochlea_screens::messages::{Deed, Import, LeftOut, Outside, Refusal, Setting, Tell};

use super::Middle;
use crate::rows::nobody;

/// An export with 50,000 videos takes seconds. A slow phone and a slow card take longer.
const IMPORT_AT_MOST: Duration = Duration::from_secs(10 * 60);
/// He looks for the file as long as he likes.
const CHOOSES_AT_MOST: Duration = Duration::from_secs(24 * 60 * 60);

/// A browser that has to start first.
const OPENS_AT_MOST: Duration = Duration::from_secs(60);

/// How to put back what he did since the app started (R2).
#[derive(Debug, Default)]
pub(crate) struct Undos(Vec<(Deed, Undo)>);

impl Undos {
    fn take(&mut self, deed: &Deed) -> Option<Undo> {
        let place = self.0.iter().rposition(|(done, _)| done == deed)?;
        Some(self.0.remove(place).1)
    }

    /// To undo one of these would write the video down again (D31).
    fn forget(&mut self, video: &VideoId) {
        self.0.retain(|(deed, _)| match deed {
            Deed::PutAway(id) => id != video,
            Deed::Refuse(Refusal::Video(one)) | Deed::TakeBack(Refusal::Video(one)) => {
                one.id != *video
            }
            Deed::Follow(_)
            | Deed::Unfollow(_)
            | Deed::Refuse(Refusal::Channel(_))
            | Deed::TakeBack(Refusal::Channel(_)) => true,
        });
    }
}

fn held(undos: &Mutex<Undos>) -> MutexGuard<'_, Undos> {
    undos.lock().unwrap_or_else(PoisonError::into_inner)
}

const fn channel_of(deed: &Deed) -> Option<&trochlea_core::Channel> {
    match deed {
        Deed::Follow(channel)
        | Deed::Unfollow(channel)
        | Deed::Refuse(Refusal::Channel(channel))
        | Deed::TakeBack(Refusal::Channel(channel)) => Some(channel),
        Deed::Refuse(Refusal::Video(_)) | Deed::TakeBack(Refusal::Video(_)) | Deed::PutAway(_) => {
            None
        }
    }
}

fn act(library: &Library, deed: &Deed, now: Timestamp) -> Result<Undo, Trouble> {
    match deed {
        Deed::Follow(channel) => library.follow(channel, now),
        Deed::Unfollow(channel) => library.unfollow(&channel.id),
        Deed::Refuse(Refusal::Video(video)) => library.refuse_video(video, now),
        Deed::Refuse(Refusal::Channel(channel)) => library.refuse_channel(channel, now),
        Deed::TakeBack(refusal) => library.take_back(&as_kept(refusal)),
        Deed::PutAway(video) => library.swipe_away(video),
    }
}

fn as_kept(refusal: &Refusal) -> Refused {
    match refusal {
        Refusal::Channel(channel) => Refused::Channel(channel.clone()),
        Refusal::Video(video) => Refused::Video {
            id: video.id.clone(),
            title: video.title.clone(),
            channel: video.channel.clone(),
        },
    }
}

/// Whether he follows the channel of a deed now, for the pages that name it.
fn follows(library: &Library, deed: &Deed) -> Option<(ChannelId, bool)> {
    let channel = &channel_of(deed)?.id;
    let followed = library.followed().ok()?;
    let follows = followed.iter().any(|one| one.channel.id == *channel);
    Some((channel.clone(), follows))
}

impl Middle {
    pub(crate) fn deed(&mut self, deed: Deed) {
        let Some(library) = self.library.clone() else {
            return;
        };
        if channel_of(&deed).is_some_and(|channel| channel.id == nobody().id) {
            return; // A video from an export whose channel nobody knows.
        }
        if matches!(deed, Deed::Follow(_)) {
            self.he_chooses_whom_to_follow();
        }
        let (undos, now) = (self.undos.clone(), self.world.moment());
        self.in_turn(
            self.asks_library("a deed"),
            move || {
                let undo = act(&library, &deed, now)?;
                let follows = follows(&library, &deed);
                held(&undos).0.push((deed, undo));
                Ok(follows)
            },
            Self::did,
        );
    }

    pub(crate) fn undo(&mut self, deed: Deed) {
        let Some(library) = self.library.clone() else {
            return;
        };
        let undos = self.undos.clone();
        self.in_turn(
            self.asks_library("an undo"),
            move || {
                let undo = held(&undos).take(&deed);
                if let Some(undo) = undo {
                    library.undo(undo)?;
                }
                Ok(follows(&library, &deed))
            },
            Self::did,
        );
    }

    fn did(&mut self, done: Result<Option<(ChannelId, bool)>, Trouble>) {
        match done {
            Ok(follows) => {
                if let Some((channel, follows)) = follows {
                    self.tell(Tell::Follows(channel, follows));
                }
                self.save_new();
                self.renew();
                self.look_for_a_start();
            }
            Err(why) => self.tell(Tell::NotDone(why)),
        }
    }

    /// The file of the New page says nothing about what he did (D43).
    pub(crate) fn save_new(&mut self) {
        let Some(library) = self.library.clone() else {
            return;
        };
        let (shelf, now) = (self.shelf.clone(), self.world.moment());
        self.in_turn(
            self.asks_library("the file of New"),
            move || shelf.renew(&library, now),
            |_, saved| {
                if let Err(why) = saved {
                    tracing::warn!(%why, "the file of New stays as it was");
                }
            },
        );
    }

    /// Out of the history, without a trace (D31). The player goes first, or it would save the place once more.
    pub(crate) fn forget(&mut self, video: VideoId) {
        let Some(library) = self.library.clone() else {
            return;
        };
        self.leave_if_open(&video);
        let (player, undos) = (self.watching.player.clone(), self.undos.clone());
        let (shelf, album, now) = (self.shelf.clone(), self.album.clone(), self.world.moment());
        self.in_turn(
            self.asks_library("forgetting"),
            move || {
                if let Some(player) = player {
                    player.forget(&video);
                }
                shelf.before_forget(&video, &library)?;
                library.forget(&video)?;
                held(&undos).forget(&video);
                shelf.forget(&video)?;
                // The picture of an offer belongs to its page, and stays as long as that does.
                if !shelf.offers(&video) {
                    album.forget(&video)?;
                }
                shelf.renew(&library, now)
            },
            |middle, done| match done {
                Ok(()) => {
                    middle.renew();
                    middle.look_for_a_start();
                }
                Err(why) => middle.tell(Tell::NotDone(why)),
            },
        );
    }

    pub(crate) fn change(&mut self, setting: Setting) {
        let Some(library) = self.library.clone() else {
            return;
        };
        let setting = match setting {
            Setting::Endless(on) => Changed::Endless(on),
            Setting::Quiet(on) => Changed::Quiet(on),
            Setting::SponsorBlock(on) => Changed::SponsorBlock(on),
        };
        self.in_turn(
            self.asks_library("a setting"),
            move || library.change(setting),
            |middle, done| match done {
                Ok(()) => middle.renew(),
                Err(why) => middle.tell(Tell::NotDone(why)),
            },
        );
    }

    // The import (D57).

    pub(crate) fn choose_export(&mut self) {
        let desktop = self.world.desktop.clone();
        self.beside(
            self.asks_library("the file chooser")
                .at_most(CHOOSES_AT_MOST),
            move || desktop.choose_file(),
            |middle, file| match file {
                Ok(Some(file)) => middle.import(file),
                Ok(None) => {}
                Err(_) => middle.tell(Tell::Import(Import::NoChooser)),
            },
        );
    }

    fn import(&mut self, file: PathBuf) {
        let Some(library) = self.library.clone() else {
            return;
        };
        self.tell(Tell::Import(Import::Reading));
        let now = self.world.moment();
        self.beside(
            self.asks_library("the import").at_most(IMPORT_AT_MOST),
            move || library.import(&file, now),
            |middle, imported| match imported {
                Ok(imported) => {
                    middle.tell(Tell::Import(told(imported)));
                    middle.renew();
                    middle.look_for_a_start();
                }
                Err(why) => middle.tell(Tell::Import(Import::Trouble(why))),
            },
        );
    }

    // The library that cannot be read.

    pub(crate) fn begin_again(&mut self) {
        if self.library.is_some() {
            return self.tell(Tell::BeganAgain { folder: None });
        }
        let (folder, now) = (self.world.folders.data.clone(), self.world.moment());
        self.beside(
            self.asks_library("a new beginning"),
            move || Library::begin_again(&folder, now),
            |middle, begun| match begun {
                Ok((library, aside)) => {
                    middle.first.aside.clone_from(&aside);
                    middle.tell(Tell::BeganAgain { folder: aside });
                    middle.opened(Ok((library, None)));
                }
                Err(why) => middle.tell(Tell::Library(why)),
            },
        );
    }

    /// Something that another program shows.
    pub(crate) fn open_outside(&mut self, what: &Outside) {
        if let Outside::Video(video) = what {
            self.watches_it_elsewhere(video);
        }
        let what = match what {
            Outside::Video(video) => {
                format!("https://www.youtube.com/watch?v={}", video.as_str())
            }
            Outside::Takeout => "https://takeout.google.com".to_owned(),
            Outside::Source => env!("CARGO_PKG_REPOSITORY").to_owned(),
            Outside::LibraryFolder => {
                let aside = self.first.aside.as_ref();
                let folder = aside.unwrap_or(&self.world.folders.data);
                folder.display().to_string()
            }
        };
        self.open_with_the_desktop(what);
    }

    pub(crate) fn open_with_the_desktop(&mut self, what: String) {
        let desktop = self.world.desktop.clone();
        self.beside(
            self.asks_library("the desktop").at_most(OPENS_AT_MOST),
            move || desktop.open(&what),
            |middle, opened| {
                if let Err(why) = opened {
                    middle.tell(Tell::NotDone(why));
                }
            },
        );
    }
}

const fn told(imported: Imported) -> Import {
    let left_out = imported.left_out;
    Import::Done {
        channels: imported.channels,
        watched: imported.watched,
        left_out: LeftOut {
            removed: left_out.removed,
            music: left_out.music,
            ads: left_out.ads,
            other: left_out.other,
            refused: left_out.refused,
            broken_files: left_out.broken_files,
        },
    }
}
