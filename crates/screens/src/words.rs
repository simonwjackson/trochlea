//! Times, lengths and numbers in words. Every sentence for the user is written in this crate, and nowhere else.

use jiff::{Timestamp, ZonedDateTime, civil::Date, civil::Weekday};

const DAY: i64 = 24 * 60 * 60;

/// `16:32`, or `1:04:18`.
pub(crate) fn clock(seconds: u32) -> String {
    let (hours, minutes, seconds) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
    if hours > 0 {
        format!("{hours}:{minutes:02}:{seconds:02}")
    } else {
        format!("{minutes}:{seconds:02}")
    }
}

/// The same for a screen reader: "1 hour 4 minutes".
pub(crate) fn spoken(seconds: u32) -> String {
    if seconds < 60 {
        return count(seconds, "second", "seconds");
    }
    let (hours, minutes) = (seconds / 3600, seconds / 60 % 60);
    match (hours, minutes) {
        (0, _) => count(minutes, "minute", "minutes"),
        (_, 0) => count(hours, "hour", "hours"),
        _ => format!(
            "{} {}",
            count(hours, "hour", "hours"),
            count(minutes, "minute", "minutes")
        ),
    }
}

/// "8 min left". The last minute is not zero.
pub(crate) fn left(seconds: u32, place: u32) -> String {
    let minutes = seconds.saturating_sub(place).div_ceil(60).max(1);
    if minutes < 60 {
        format!("{minutes} min left")
    } else {
        let (hours, minutes) = (minutes / 60, minutes % 60);
        if minutes == 0 {
            format!("{hours} h left")
        } else {
            format!("{hours} h {minutes} min left")
        }
    }
}

/// "3,208 videos".
pub(crate) fn count(number: u32, one: &str, many: &str) -> String {
    format!(
        "{} {}",
        grouped(number),
        if number == 1 { one } else { many }
    )
}

fn grouped(number: u32) -> String {
    let digits = number.to_string();
    let mut out = String::new();
    for (i, digit) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(digit);
    }
    out
}

const fn weekday(day: Weekday) -> &'static str {
    match day {
        Weekday::Monday => "Monday",
        Weekday::Tuesday => "Tuesday",
        Weekday::Wednesday => "Wednesday",
        Weekday::Thursday => "Thursday",
        Weekday::Friday => "Friday",
        Weekday::Saturday => "Saturday",
        Weekday::Sunday => "Sunday",
    }
}

const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

/// `17 December`, and the year when it is another one.
fn date(day: Date, today: Date) -> String {
    let month = usize::try_from(day.month() - 1)
        .ok()
        .and_then(|month| MONTHS.get(month))
        .copied()
        .unwrap_or_default();
    if day.year() == today.year() {
        format!("{} {month}", day.day())
    } else {
        format!("{} {month} {}", day.day(), day.year())
    }
}

/// The days of a list: "Today", "Yesterday", "Monday", and a date from a week on, because then the name of the day would
/// also mean this week's.
pub(crate) fn day(at: Timestamp, now: &ZonedDateTime) -> String {
    let (day, today) = (
        at.to_zoned_datetime(now.time_zone().clone()).date(),
        now.date(),
    );
    match days_between(day, today) {
        ..=0 => "Today".to_owned(),
        1 => "Yesterday".to_owned(),
        2..=6 => weekday(day.weekday()).to_owned(),
        _ => date(day, today),
    }
}

/// The same inside of a sentence: "today", "Monday", "last week", "2 weeks ago".
pub(crate) fn day_in_a_sentence(at: Timestamp, now: &ZonedDateTime) -> String {
    let (day, today) = (
        at.to_zoned_datetime(now.time_zone().clone()).date(),
        now.date(),
    );
    match days_between(day, today) {
        ..=0 => "today".to_owned(),
        1 => "yesterday".to_owned(),
        2..=6 => weekday(day.weekday()).to_owned(),
        7..=13 => "last week".to_owned(),
        days @ 14..=83 => format!("{} weeks ago", days / 7),
        _ => date(day, today),
    }
}

/// "today", or "21 December".
pub(crate) fn since(at: Timestamp, now: &ZonedDateTime) -> String {
    let (day, today) = (
        at.to_zoned_datetime(now.time_zone().clone()).date(),
        now.date(),
    );
    match days_between(day, today) {
        ..=0 => "today".to_owned(),
        1 => "yesterday".to_owned(),
        _ => date(day, today),
    }
}

/// `19:24`.
pub(crate) fn time(at: Timestamp, now: &ZonedDateTime) -> String {
    let at = at.to_zoned_datetime(now.time_zone().clone());
    format!("{:02}:{:02}", at.hour(), at.minute())
}

fn days_between(day: Date, today: Date) -> i64 {
    day.duration_until(today).as_secs() / DAY
}

/// How old a video is: "2 weeks", "9 months". Cards of YouTube say no more than that, and `at` is the latest moment that
/// fits what they say, with 28 days for a month and 365 for a year.
pub(crate) fn age(at: Timestamp, now: &ZonedDateTime) -> String {
    let days = now.timestamp().duration_since(at).as_secs() / DAY;
    let of =
        |number: i64, one: &str, many: &str| count(u32::try_from(number).unwrap_or(0), one, many);
    match days {
        ..=0 => "Today".to_owned(),
        1..=6 => of(days, "day", "days"),
        7..=27 => of(days / 7, "week", "weeks"),
        28..=364 => of((days / 28).min(11), "month", "months"),
        _ => of(days / 365, "year", "years"),
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use jiff::{SignedDuration, civil, tz};

    /// A Thursday. A fixed offset, because a clean system may have no time zone data.
    fn now() -> ZonedDateTime {
        civil::date(2026, 12, 24)
            .at(7, 10, 0, 0)
            .to_zoned_datetime(tz::TimeZone::fixed(tz::offset(-7)))
            .unwrap()
    }

    fn before(days: i64) -> Timestamp {
        now().timestamp() - SignedDuration::from_hours(24 * days)
    }

    #[test]
    fn a_length_reads_like_a_clock() {
        assert_eq!([59, 992, 3858].map(clock), ["0:59", "16:32", "1:04:18"]);
        assert_eq!(
            [59, 992, 3600, 3858].map(spoken),
            ["59 seconds", "16 minutes", "1 hour", "1 hour 4 minutes"]
        );
    }

    #[test]
    fn d56_what_is_left_of_a_video_is_never_nothing() {
        assert_eq!(left(992, 515), "8 min left");
        assert_eq!(left(992, 991), "1 min left");
        assert_eq!(left(7200, 0), "2 h left");
        assert_eq!(left(7260, 0), "2 h 1 min left");
    }

    #[test]
    fn a_day_has_its_name_for_a_week() {
        let days = [0, 1, 3, 6, 7, 9].map(|days| day(before(days), &now()));
        assert_eq!(
            days,
            [
                "Today",
                "Yesterday",
                "Monday",
                "Friday",
                "17 December",
                "15 December"
            ]
        );
        assert_eq!(day(before(400), &now()), "19 November 2025");
    }

    #[test]
    fn a_day_ends_at_midnight_and_not_after_24_hours() {
        let last_night = now().timestamp() - SignedDuration::from_hours(8);
        assert_eq!(day(last_night, &now()), "Yesterday");
    }

    #[test]
    fn a_day_in_a_sentence_is_written_small() {
        let days = [0, 1, 3, 8, 15, 77, 90].map(|days| day_in_a_sentence(before(days), &now()));
        assert_eq!(
            days,
            [
                "today",
                "yesterday",
                "Monday",
                "last week",
                "2 weeks ago",
                "11 weeks ago",
                "25 September"
            ]
        );
    }

    #[test]
    fn an_age_says_what_the_card_said() {
        // "2 weeks ago", "9 months ago" and "4 years ago", at their latest.
        let ages = [0, 1, 14, 9 * 28, 4 * 365, 364].map(|days| age(before(days), &now()));
        assert_eq!(
            ages,
            [
                "Today",
                "1 day",
                "2 weeks",
                "9 months",
                "4 years",
                "11 months"
            ]
        );
    }

    #[test]
    fn large_numbers_have_groups() {
        assert_eq!(count(3208, "video", "videos"), "3,208 videos");
        assert_eq!(count(1, "channel", "channels"), "1 channel");
        assert_eq!(count(1_234_567, "", "x"), "1,234,567 x");
    }
}
