//! "More like this": twelve related videos, and then that page ends (D54).

use std::collections::BTreeSet;

use trochlea_core::{Trouble, Video, VideoId, pick::TWELVE};
use trochlea_youtube::YouTube;

use crate::{past::Past, pool::suits, reads::Reads};

/// Pages of 20. The second one is asked for only when the first has too few that suit him.
const PAGES: usize = 2;

/// At most twelve videos that stand beside this one, one for each channel, in YouTube's order.
///
/// They are found the same way as the picks. The day of the week does not count: he asked for them now.
///
/// # Errors
/// See [`Trouble`]. When only the second page fails, the first one is enough.
pub fn more_like_this(
    video: &VideoId,
    reads: &Reads,
    past: &impl Past,
    youtube: &YouTube,
) -> Result<Vec<Video>, Trouble> {
    let followed: BTreeSet<_> = past
        .followed()?
        .into_iter()
        .map(|channel| channel.id)
        .collect();
    let (mut found, mut channels, mut next) = (Vec::<Video>::new(), BTreeSet::new(), None);
    for page in 0..PAGES {
        let listed = match youtube.related(video, next.as_ref()) {
            Ok(listed) => listed,
            Err(trouble) if page == 0 => return Err(trouble),
            Err(_) => break,
        };
        for card in listed.cards {
            let (one, channel) = (&card.video, &card.video.channel.id);
            let fits = followed.contains(channel) || suits(one, card.playable, reads);
            if fits
                && one.id != *video
                && !channels.contains(channel)
                && !past.is_done_with(&one.id)?
                && !past.is_refused(&one.id, channel)?
            {
                channels.insert(channel.clone());
                found.push(card.video);
            }
        }
        next = listed.next;
        if found.len() >= TWELVE || next.is_none() {
            break;
        }
    }
    found.truncate(TWELVE);
    Ok(found)
}
