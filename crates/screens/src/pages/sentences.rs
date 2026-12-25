//! What a trouble says to him: what is wrong, and what happens next (D25, R4). No blame, and no words of the program.

use jiff::ZonedDateTime;
use trochlea_core::{Helper, Trouble, Video};

use super::act::Act;
use crate::{
    pieces::Mark,
    watch::Way,
    words::{day_in_a_sentence, time},
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Sentence {
    pub what: String,
    pub next: String,
}

fn sentence(what: &str, next: impl Into<String>) -> Sentence {
    Sentence {
        what: what.to_owned(),
        next: next.into(),
    }
}

/// A page that could not be shown.
pub(crate) fn of_a_page(trouble: &Trouble, now: &ZonedDateTime) -> Sentence {
    match trouble {
        Trouble::Offline => sentence("No network", "This page needs YouTube."),
        Trouble::NotAnswering => sentence(
            "YouTube does not answer",
            "It is down or very slow. Try again in a while.",
        ),
        Trouble::Refused { until } => sentence(
            "YouTube refuses at the moment",
            format!(
                "Nothing is broken. The app waits until {} before it asks again.",
                time(*until, now)
            ),
        ),
        Trouble::Changed { .. } => sentence(
            "YouTube changed something",
            "This page cannot be read any more, and a new version of the app has to learn it.",
        ),
        Trouble::NotFound => sentence(
            "This does not exist any more",
            "YouTube has nothing at this address.",
        ),
        Trouble::OnlyInBrowser => sentence(
            "This only opens in the browser",
            "YouTube asks for an account here, and this app has none.",
        ),
        Trouble::DoesNotPlay { .. } => {
            sentence("This video does not play", "YouTube does not give it out.")
        }
        Trouble::HelperMissing(helper) => sentence(helper_away(*helper), "Everything else works."),
        Trouble::LibraryRestored { copy } => sentence(
            "Your library was damaged",
            format!("The copy from {} is in use.", day_in_a_sentence(*copy, now)),
        ),
        Trouble::LibraryDamaged => sentence(
            "Your library cannot be read",
            "All three copies are damaged, and the app has not touched them.",
        ),
        Trouble::LibraryInUse => sentence(
            "Trochlea is open already",
            "Only one of them may write to your library. Close this window, or the other one.",
        ),
        Trouble::LibraryNewer => sentence(
            "This library belongs to a newer Trochlea",
            "This version cannot read it, and has not touched it. Install the newer one again.",
        ),
        Trouble::NoExport => sentence(
            "This is not an export from YouTube",
            "It holds no channels and no history. Ask Google again, and leave “subscriptions” and “history” switched on.",
        ),
        Trouble::Disk { .. } => sentence(
            "The disk refuses",
            "It may be full, or Trochlea may not write there. Nothing was moved or deleted. When that is mended, start Trochlea again.",
        ),
    }
}

const fn helper_away(helper: Helper) -> &'static str {
    match helper {
        Helper::SponsorBlock => "SponsorBlock does not answer",
        Helper::Ai => "The AI service does not answer",
        Helper::DeArrow => "DeArrow does not answer",
    }
}

/// One small line, for something that he pressed and that was not saved.
pub(crate) fn not_done(trouble: &Trouble, now: &ZonedDateTime) -> Sentence {
    match trouble {
        Trouble::Disk { .. } => sentence("The disk refuses", "What you do now is not kept"),
        other => sentence("That was not saved", of_a_page(other, now).what),
    }
}

/// A video that does not play: what is wrong, what happens next, and what he can do.
#[derive(Clone, Debug, PartialEq)]
pub struct Stuck {
    pub what: String,
    pub next: String,
    pub ways: Vec<Way<Act>>,
}

/// `tried`: he tried once although YouTube refused, and it refused again.
pub(crate) fn of_a_video(
    trouble: &Trouble,
    video: &Video,
    tried: bool,
    now: &ZonedDateTime,
) -> Stuck {
    let browser = Way {
        text: "Open in the browser".to_owned(),
        mark: Some(Mark::Away),
        act: Act::Browser(video.id.clone()),
    };
    let way = |text: &str, act| Way {
        text: text.to_owned(),
        mark: None,
        act,
    };
    let stuck = |what: &str, next: String, ways| Stuck {
        what: what.to_owned(),
        next,
        ways,
    };
    match trouble {
        Trouble::Offline => stuck(
            "No network",
            "The video goes on when it is back.".to_owned(),
            vec![way("Try again", Act::TryAgain)],
        ),
        Trouble::NotAnswering => stuck(
            "YouTube does not answer",
            "It is down or very slow. The app tries again by itself.".to_owned(),
            vec![browser, way("Try again", Act::TryAgain)],
        ),
        Trouble::Refused { until } => {
            let again = if tried { "It refused again. " } else { "" };
            let at = time(*until, now);
            let mut ways = vec![browser];
            if !tried {
                ways.push(way("Try once", Act::TryOnce));
            }
            stuck(
                "YouTube refuses at the moment",
                format!("{again}It is not about this video, and nothing is broken. The app tries again by itself at {at}."),
                ways,
            )
        }
        Trouble::Changed { .. } => stuck(
            "YouTube changed something, and videos do not play",
            "There is no repair yet. The app looks for one by itself, and videos play again as soon as it is there.".to_owned(),
            vec![browser],
        ),
        Trouble::NotFound => stuck(
            "This video is gone",
            "It was deleted, or made private.".to_owned(),
            Vec::new(),
        ),
        Trouble::OnlyInBrowser => stuck(
            "This video only plays in the browser",
            "YouTube asks for an account here, and this app has none.".to_owned(),
            vec![browser],
        ),
        Trouble::DoesNotPlay { why } => stuck(
            "This video does not play here",
            format!("{}.", why.trim_end_matches('.')),
            vec![browser],
        ),
        other => {
            let Sentence { what, next } = of_a_page(other, now);
            stuck(&what, next, vec![browser])
        }
    }
}
