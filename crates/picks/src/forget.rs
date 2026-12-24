//! A video that he deletes from his history leaves no trace in what a night wrote either (D31).

use std::path::Path;

use trochlea_core::{DailySet, Reason, Trouble, VideoId};

use crate::progress;

/// Takes a video out of the folder of a night and out of a finished set. Call it right after the library's `forget`.
///
/// It may be called again at any time, and while [`crate::choose`] runs. A night that runs asks the library before it
/// names a video, so it names no deleted one either. The set is the caller's, so the caller saves it.
///
/// When the video is itself one of the twelve, it stays there. It is on the page because YouTube placed it beside
/// something, which says nothing about him, and the page stays the same all day (D11).
///
/// # Errors
/// [`Trouble::Disk`] when a trace may be left. The same call again finishes the work.
pub fn forget(video: &VideoId, progress: &Path, set: Option<&mut DailySet>) -> Result<(), Trouble> {
    if let Some(set) = set {
        keep_reasons(set, |named| Ok(named != video))?;
    }
    progress::forget(progress, video)
}

/// Leaves only those videos in the reasons that may still be named.
pub(crate) fn keep_reasons(
    set: &mut DailySet,
    may_stay: impl Fn(&VideoId) -> Result<bool, Trouble>,
) -> Result<(), Trouble> {
    for pick in set.twelve.iter_mut().chain(&mut set.more) {
        if let Reason::BesideWatched { videos } = &mut pick.reason {
            let mut stay = Vec::with_capacity(videos.len());
            for named in videos.drain(..) {
                if may_stay(&named.id)? {
                    stay.push(named);
                }
            }
            *videos = stay;
        }
    }
    Ok(())
}
