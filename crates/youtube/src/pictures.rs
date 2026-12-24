//! Pictures come from other servers than the answers. They need no queue, only a limit of four at a time.

use std::sync::PoisonError;

use trochlea_core::{Trouble, VideoId};

use crate::{
    net::{NetTrouble, Request},
    youtube::{Shared, YouTube, changed},
};

const AT_ONCE: u32 = 4;
/// The largest first. Old videos have only the later ones. The second has black bars above and below.
const THUMBNAILS: [&str; 3] = ["hq720", "hqdefault", "mqdefault"];

/// One of the four places. It is free again when this is dropped.
struct Place<'a>(&'a Shared);

impl<'a> Place<'a> {
    fn take(shared: &'a Shared) -> Self {
        let (taken, freed) = &shared.pictures;
        let taken = taken.lock().unwrap_or_else(PoisonError::into_inner);
        let mut taken = freed
            .wait_while(taken, |taken| *taken >= AT_ONCE)
            .unwrap_or_else(PoisonError::into_inner);
        *taken += 1;
        Self(shared)
    }
}

impl Drop for Place<'_> {
    fn drop(&mut self) {
        let (taken, freed) = &self.0.pictures;
        *taken.lock().unwrap_or_else(PoisonError::into_inner) -= 1;
        freed.notify_one();
    }
}

impl YouTube {
    /// The picture of a video as JPEG, in the largest size it has.
    ///
    /// # Errors
    /// [`Trouble::NotFound`] when it has none. See [`Trouble`] for the others.
    pub fn thumbnail(&self, id: &VideoId) -> Result<Vec<u8>, Trouble> {
        for name in THUMBNAILS {
            match self.picture(&format!(
                "https://i.ytimg.com/vi/{}/{name}.jpg",
                id.as_str()
            )) {
                Err(Trouble::NotFound) => {}
                other => return other,
            }
        }
        Err(Trouble::NotFound)
    }

    /// One picture from a picture server: a thumbnail, or a sheet of moments.
    ///
    /// # Errors
    /// [`Trouble::NotFound`] when there is none. See [`Trouble`] for the others.
    pub fn picture(&self, address: &str) -> Result<Vec<u8>, Trouble> {
        let place = Place::take(&self.shared);
        let answer = self.shared.net.send(Request::get(address));
        drop(place);
        match answer {
            // A missing picture comes with a grey one, so only the status counts.
            Ok(answer) if answer.status == 404 => Err(Trouble::NotFound),
            Ok(answer) if answer.status == 200 => Ok(answer.body),
            Ok(answer) if answer.status >= 500 => Err(Trouble::NotAnswering),
            Ok(answer) => Err(changed("picture", &format!("status {}", answer.status))),
            Err(NetTrouble::Offline) => Err(Trouble::Offline),
            Err(NetTrouble::NoAnswer) => Err(Trouble::NotAnswering),
        }
    }
}
