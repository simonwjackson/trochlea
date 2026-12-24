//! A day begins at 04:00 (D19), and a video belongs to one day of the week (D30).

use jiff::{ToSpan, ZonedDateTime, civil::Date, civil::Weekday};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::video::VideoId;

/// The hour at which a new day begins, in the time zone of the device.
pub const FIRST_HOUR: i8 = 4;

/// One day of picks, named by the date on which it began.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Day(Date);

impl Day {
    /// The day that is running now. At 03:59 it is still yesterday.
    #[must_use]
    pub fn at(now: &ZonedDateTime) -> Self {
        let date = now.date();
        if now.hour() < FIRST_HOUR {
            Self(date.checked_sub(1.day()).unwrap_or(date))
        } else {
            Self(date)
        }
    }

    #[must_use]
    pub const fn from_date(date: Date) -> Self {
        Self(date)
    }

    #[must_use]
    pub const fn date(self) -> Date {
        self.0
    }

    /// Whether a video from an unknown channel may be offered on this day.
    #[must_use]
    pub fn may_offer(self, video: &VideoId) -> bool {
        weekday_of(video) == self.0.weekday()
    }
}

/// The day of the week a video belongs to, worked out from its id, so that nothing has to be stored.
///
/// The SHA-256 of the id, read as one large number, divided by 7. The remainder counts from Monday.
/// This must never change: another calculation would mix up every day.
#[must_use]
pub fn weekday_of(video: &VideoId) -> Weekday {
    let rest = Sha256::digest(video.as_str().as_bytes())
        .iter()
        .fold(0_u16, |rest, byte| (rest * 256 + u16::from(*byte)) % 7);
    match rest {
        0 => Weekday::Monday,
        1 => Weekday::Tuesday,
        2 => Weekday::Wednesday,
        3 => Weekday::Thursday,
        4 => Weekday::Friday,
        5 => Weekday::Saturday,
        _ => Weekday::Sunday,
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use jiff::civil::date;

    #[test]
    fn the_day_begins_at_four() {
        // A fixed offset: a clean system may have no time zone data.
        let zone = jiff::tz::TimeZone::fixed(jiff::tz::offset(-7));
        let at = |hour, minute| {
            let moment = date(2026, 12, 24).at(hour, minute, 0, 0);
            moment.to_zoned_datetime(zone.clone()).unwrap()
        };
        let (before, after) = (at(3, 59), at(4, 0));
        assert_eq!(Day::at(&before).date(), date(2026, 12, 23));
        assert_eq!(Day::at(&after).date(), date(2026, 12, 24));
    }

    #[test]
    fn a_video_belongs_to_the_same_single_day_every_week() {
        let video = VideoId::new("abc-DEF_123").unwrap();
        let days: Vec<_> = (0..14)
            .map(|n| Day::from_date(date(2026, 12, 21).checked_add(n.days()).unwrap()))
            .filter(|day| day.may_offer(&video))
            .collect();
        assert_eq!(days.len(), 2);
        assert_eq!(days[0].date().weekday(), days[1].date().weekday());
    }

    #[test]
    fn all_seven_days_get_their_share() {
        let mut counts = [0_u32; 7];
        for n in 0..7000 {
            let video = VideoId::new(format!("video{n:06}")).unwrap();
            counts[usize::try_from(weekday_of(&video).to_monday_zero_offset()).unwrap()] += 1;
        }
        assert!(counts.iter().all(|n| (850..1150).contains(n)), "{counts:?}");
    }
}
