//! The pages of words, from what the app told.

use jiff::{Timestamp, ZonedDateTime};
use trochlea_core::Trouble;

use super::{
    act::{Act, Place},
    sentences::{Sentence, of_a_page},
};
use crate::{
    messages::{
        Deed, FollowedChannel, Import, LeftOut, Outside, Refusal, RefusedThing, Setting,
        SettingsNow,
    },
    pieces::Mark,
    say::{Choices, Find, Manner, Pair, Saying, Way},
    words::{count, day_in_a_sentence, since},
};

/// A list with more channels than this has a line to type in.
const EASY: usize = 20;

fn pair(what: &str, text: &str) -> Pair<Act> {
    Pair {
        what: what.to_owned(),
        text: Some(text.to_owned()).filter(|text| !text.is_empty()),
        act: None,
        word: None,
        choices: None,
        done: false,
    }
}

fn way(text: &str, act: Act) -> Way<Act> {
    Way {
        text: text.to_owned(),
        mark: None,
        label: None,
        act,
    }
}

fn outside(text: &str, to: Outside) -> Way<Act> {
    Way {
        mark: Some(Mark::Away),
        ..way(text, Act::Outside(to))
    }
}

/// A word that says too little without the thing it belongs to.
fn named(text: &str, name: &str, act: Act) -> Way<Act> {
    Way {
        label: Some(format!("{text}: {name}")),
        ..way(text, act)
    }
}

fn page(name: &str, pairs: Vec<Pair<Act>>) -> Saying<Act> {
    Saying {
        manner: Manner::Page {
            name: name.to_owned(),
        },
        pairs,
    }
}

fn door(pair: Pair<Act>) -> Saying<Act> {
    Saying {
        manner: Manner::Door,
        pairs: vec![pair],
    }
}

/// Nobody followed, and nothing watched (D44).
pub(super) fn start() -> Saying<Act> {
    door(Pair {
        act: Some(way("Import", Act::Go(Place::Import))),
        word: Some(Way {
            mark: Some(Mark::Search),
            ..way("Search", Act::Go(Place::Search))
        }),
        ..pair(
            "Twelve videos a day, chosen from what you follow",
            "You follow nobody yet. Bring your channels from YouTube in a file, or find one by its name.",
        )
    })
}

fn what_is_new() -> Option<Way<Act>> {
    Some(way("See what is new", Act::Go(Place::New)))
}

pub(super) fn being_chosen() -> Saying<Act> {
    door(Pair {
        act: what_is_new(),
        ..pair(
            "Your first twelve are being chosen",
            "That takes about five minutes. Until then, everything that your channels brought in the last two weeks is under New.",
        )
    })
}

pub(super) fn waits_for_the_charger() -> Saying<Act> {
    door(Pair {
        act: what_is_new(),
        ..pair(
            "Your first twelve wait for the charger",
            "They are chosen while this device is charging, and that takes about five minutes. What your channels brought in the last two weeks is already under New.",
        )
    })
}

/// The night ran, and chose nothing.
pub(super) fn nothing_today() -> Saying<Act> {
    door(Pair {
        act: what_is_new(),
        ..pair(
            "There is nothing for today",
            "The next page is chosen in the night. What your channels brought in the last two weeks is under New.",
        )
    })
}

pub(super) fn nothing_like_it() -> Saying<Act> {
    page(
        "More like this",
        vec![pair(
            "Nothing found",
            "YouTube has nothing that belongs to this video.",
        )],
    )
}

/// The first night brought nothing.
pub(super) fn no_first_page(trouble: &Trouble, now: &ZonedDateTime) -> Saying<Act> {
    let Sentence { what, next } = of_a_page(trouble, now);
    door(Pair {
        act: what_is_new(),
        ..pair(
            &what,
            &format!("{next} Your first twelve are chosen as soon as that is over."),
        )
    })
}

pub(super) fn settings(now: Option<&SettingsNow>) -> Saying<Act> {
    let Some(now) = now else {
        return page("Settings", Vec::new());
    };
    let switch = |on: bool, setting: fn(bool) -> Setting| {
        Some(Choices {
            all: vec![
                ("Off".to_owned(), Act::Change(setting(false))),
                ("On".to_owned(), Act::Change(setting(true))),
            ],
            on: usize::from(on),
        })
    };
    let refused = match (now.refused_channels, now.refused_videos) {
        (0, 0) => "Nothing yet.".to_owned(),
        (0, 1) => "1 video is never offered.".to_owned(),
        (1, 0) => "1 channel is never offered.".to_owned(),
        (channels, 0) => format!(
            "{} are never offered.",
            count(channels, "channel", "channels")
        ),
        (0, videos) => format!("{} are never offered.", count(videos, "video", "videos")),
        (channels, videos) => format!(
            "{} and {} are never offered.",
            count(channels, "channel", "channels"),
            count(videos, "video", "videos")
        ),
    };
    let followed = match now.followed {
        0 => "None yet.".to_owned(),
        some => format!("{}.", count(some, "channel", "channels")),
    };
    page(
        "Settings",
        vec![
            Pair {
                choices: switch(now.endless, Setting::Endless),
                ..pair(
                    "Endless mode",
                    "After the twelve the page goes on, until the day has no more.",
                )
            },
            Pair {
                choices: switch(now.quiet, Setting::Quiet),
                ..pair(
                    "Quiet mode",
                    "New, Search and channels show words, with one picture in the light.",
                )
            },
            Pair {
                choices: switch(now.sponsorblock, Setting::SponsorBlock),
                ..pair(
                    "Skip sponsors",
                    "Also intros, credits and previews. People mark them at SponsorBlock.",
                )
            },
            Pair {
                word: Some(named(
                    "Show",
                    "Channels you follow",
                    Act::Go(Place::Followed),
                )),
                ..pair("Channels you follow", &followed)
            },
            Pair {
                word: Some(named("Show", "Not for me", Act::Go(Place::Refused))),
                ..pair("Not for me", &refused)
            },
            Pair {
                word: Some(way("Import", Act::Go(Place::Import))),
                ..pair(
                    "Channels and history from YouTube",
                    "In a file, without an account.",
                )
            },
            Pair {
                word: Some(outside("Source", Outside::Source)),
                ..pair(
                    &format!("Trochlea {}", now.version),
                    "Free software, GPL 3 or later. It reports nothing to anybody.",
                )
            },
        ],
    )
}

pub(super) fn import(import: &Import, now: &ZonedDateTime) -> Saying<Act> {
    let pairs = match import {
        Import::NotYet => vec![
            Pair {
                word: Some(outside("Open the page", Outside::Takeout)),
                ..pair(
                    "Ask Google for a copy",
                    "At takeout.google.com choose only YouTube, and in it subscriptions and history.",
                )
            },
            pair(
                "Wait for the file",
                "Google writes to you when it is ready. That can take hours.",
            ),
            Pair {
                act: Some(way("Choose", Act::ChooseExport)),
                ..pair(
                    "Choose the file",
                    "The app reads it here. You do not sign in, and nothing leaves this device.",
                )
            },
        ],
        Import::Reading => vec![pair(
            "Reading the file",
            "A long history takes a minute. You can go on, and it reads on.",
        )],
        Import::Done {
            channels,
            watched,
            left_out,
        } => done(*channels, *watched, left_out),
        Import::NoChooser => vec![Pair {
            act: Some(way("Try again", Act::ChooseExport)),
            ..pair(
                "This desktop opens no window to choose a file",
                "Trochlea asks the desktop for it, and nothing answers. The part that does this is called xdg-desktop-portal. Install the one for your desktop, and try again.",
            )
        }],
        Import::Trouble(trouble) => {
            let Sentence { what, next } = of_a_page(trouble, now);
            vec![Pair {
                act: Some(way("Choose another", Act::ChooseExport)),
                ..pair(&what, &next)
            }]
        }
    };
    page("Import", pairs)
}

fn done(channels: u32, watched: u32, left_out: &LeftOut) -> Vec<Pair<Act>> {
    let what = match (channels, watched) {
        (0, watched) => format!("{} count as watched", count(watched, "video", "videos")),
        (channels, 0) => format!("You follow {}", count(channels, "channel", "channels")),
        (channels, watched) => format!(
            "You follow {}, and {} count as watched",
            count(channels, "channel", "channels"),
            count(watched, "video", "videos")
        ),
    };
    let mut pairs = vec![Pair {
        act: what_is_new(),
        ..pair(
            &what,
            if watched > 0 {
                "What you have watched is never offered again."
            } else {
                ""
            },
        )
    }];
    let LeftOut {
        removed,
        music,
        ads,
        other,
        refused,
        broken_files,
    } = *left_out;
    let parts = [
        (
            removed,
            "video that no longer exists",
            "videos that no longer exist",
        ),
        (music, "song", "songs"),
        (ads, "ad", "ads"),
        (other, "thing that is no video", "things that are no videos"),
        (
            refused,
            "channel that is not for you",
            "channels that are not for you",
        ),
    ];
    let mut said: Vec<String> = parts
        .into_iter()
        .filter(|(number, ..)| *number > 0)
        .map(|(number, one, many)| count(number, one, many))
        .collect();
    if let Some(last) = said.pop() {
        let text = if said.is_empty() {
            format!("{last}.")
        } else {
            format!("{}, and {last}.", said.join(", "))
        };
        pairs.push(pair("Left out", &text));
    }
    if broken_files > 0 {
        pairs.push(pair(
            "A part of the export is broken",
            "What came before the break is here. Ask Google for a new copy to get the rest.",
        ));
    }
    pairs
}

/// The library does not open, and nothing else works.
pub(super) fn no_library(trouble: &Trouble, now: &ZonedDateTime) -> Saying<Act> {
    let Sentence { what, next } = of_a_page(trouble, now);
    if *trouble != Trouble::LibraryDamaged {
        return page(&what, vec![pair("What you can do", &next)]);
    }
    page(
        "Your library cannot be read",
        vec![
            Pair {
                word: Some(way("Open the folder", Act::Outside(Outside::LibraryFolder))),
                ..pair(
                    "All three copies are damaged",
                    "The app has not touched them. Somebody may still save something.",
                )
            },
            Pair {
                act: Some(way("Begin again", Act::BeginAgain)),
                ..pair(
                    "Begin again",
                    "The app then forgets the channels that you follow, what you watched and where you stopped, what was not for you, and your settings. The damaged files are kept, in a folder of their own.",
                )
            },
            pair(
                "What can come back",
                "An import from YouTube brings channels and history, up to the day of the export. The rest is lost.",
            ),
        ],
    )
}

/// The library is new and empty. The damaged files still hold what he did, and nothing that he deletes here reaches them
/// (D31), so he hears where they are.
pub(super) fn began_again(folder: &std::path::Path) -> Saying<Act> {
    page(
        "Your library is empty now",
        vec![
            Pair {
                word: Some(way("Open the folder", Act::Outside(Outside::LibraryFolder))),
                ..pair(
                    "The damaged files are kept",
                    &format!(
                        "They are in {}. They still hold what you did. What you delete in the app from now on stays in them, until you delete the folder.",
                        folder.display()
                    ),
                )
            },
            Pair {
                act: Some(way("Go on", Act::Go(Place::Today))),
                ..pair(
                    "What can come back",
                    "An import from YouTube brings channels and history, up to the day of the export.",
                )
            },
        ],
    )
}

/// Something he undid or did a moment ago stays in its place, with a way back (R2).
fn just_done(what: &str, text: &str, deed: Deed) -> Pair<Act> {
    Pair {
        word: Some(named("Undo", what, Act::Undo(deed))),
        done: true,
        ..pair(what, text)
    }
}

pub(super) fn followed(
    channels: &[FollowedChannel],
    done: &[Deed],
    typed: &str,
    now: &ZonedDateTime,
) -> Saying<Act> {
    const NAME: &str = "Channels you follow";
    if channels.is_empty() {
        return page(
            NAME,
            vec![Pair {
                word: Some(way("Import", Act::Go(Place::Import))),
                ..pair(
                    "None yet",
                    "Follow a channel at any of its videos, or bring yours from YouTube.",
                )
            }],
        );
    }
    let looked_for = typed.trim().to_lowercase();
    let fits =
        |channel: &&FollowedChannel| channel.channel.name.to_lowercase().contains(&looked_for);
    let mut pairs: Vec<_> = channels
        .iter()
        .filter(fits)
        .map(|followed| {
            let channel = &followed.channel;
            let deed = Deed::Unfollow(channel.clone());
            if done.contains(&deed) {
                return just_done(&channel.name, "You no longer follow this channel", deed);
            }
            Pair {
                word: Some(named("Unfollow", &channel.name, Act::Do(deed))),
                ..pair(
                    &channel.name,
                    &followed_since(followed.since, channels, now),
                )
            }
        })
        .collect();
    if pairs.is_empty() {
        pairs.push(pair(&format!("No channel with “{}”", typed.trim()), ""));
    }
    Saying {
        manner: Manner::List {
            name: NAME.to_owned(),
            find: (channels.len() > EASY).then(|| Find {
                hint: "Find a channel".to_owned(),
                typed: typed.to_owned(),
            }),
        },
        pairs,
    }
}

/// Channels that he follows since the very same moment came together, and only an import brings several.
fn followed_since(at: Timestamp, all: &[FollowedChannel], now: &ZonedDateTime) -> String {
    let together = all.iter().filter(|other| other.since == at).count() > 1;
    let day = since(at, now);
    if together {
        format!("Since the import, {day}")
    } else {
        format!("Since {day}")
    }
}

pub(super) fn refused(
    things: &[RefusedThing],
    done: &[Deed],
    more: bool,
    now: &ZonedDateTime,
) -> Saying<Act> {
    const NAME: &str = "Not for me";
    if things.is_empty() {
        return page(
            NAME,
            vec![pair(
                "Nothing here",
                "When you press “Not for me” at a video, you find it here and can take it back.",
            )],
        );
    }
    let mut pairs: Vec<_> = things
        .iter()
        .map(|thing| {
            let deed = Deed::TakeBack(thing.refusal.clone());
            let (what, whose) = match &thing.refusal {
                Refusal::Video(video) => (&video.title, video.channel.name.as_str()),
                Refusal::Channel(channel) => (&channel.name, "The whole channel"),
            };
            if done.contains(&deed) {
                return just_done(what, "May be offered again", deed);
            }
            let text = thing.at.map_or_else(
                || whose.to_owned(),
                |at| format!("{whose}, {}", day_in_a_sentence(at, now)),
            );
            Pair {
                word: Some(named("Take back", what, Act::Do(deed))),
                ..pair(what, &text)
            }
        })
        .collect();
    if more {
        pairs.push(Pair {
            word: Some(way("More", Act::More)),
            ..pair("", "")
        });
    }
    Saying {
        manner: Manner::List {
            name: NAME.to_owned(),
            find: None,
        },
        pairs,
    }
}

/// A list of words that did not come.
pub(super) fn trouble(name: &str, trouble: &Trouble, now: &ZonedDateTime) -> Saying<Act> {
    let Sentence { what, next } = of_a_page(trouble, now);
    page(
        name,
        vec![Pair {
            word: Some(way("Try again", Act::Again)),
            ..pair(&what, &next)
        }],
    )
}
