//! Lists of videos and channels that do not exist, in the taste of `material/day.json`. The pictures are those of the
//! invented day, prepared as the night does it.

use std::{
    fs,
    path::{Path, PathBuf},
    sync::OnceLock,
};

use jiff::{SignedDuration, Timestamp};
use trochlea_core::{Channel, ChannelId, Day, Pick, Playable, Reason, Video, VideoId};
use trochlea_pictures::{Finder, Known};
use trochlea_screens::{
    layout,
    messages::{
        FollowedChannel, LeftOut, Listing, Moment, More, Notice, Offer, Offered, Picture, Refusal,
        RefusedThing, Row, Seen, SettingsNow, Today,
    },
};

use super::now;

/// Title, channel, seconds, and whose picture it borrows. Short and long, one word without a break, and other letters.
const VIDEOS: [(&str, &str, u32, &str); 24] = [
    (
        "How to Draw a Mountain You've Never Seen",
        "The Drafting Floor",
        1865,
        "s02",
    ),
    (
        "Why Do Medieval Babies Look So Old?",
        "Egg and Gold Leaf",
        891,
        "s05",
    ),
    ("How Pie Town Got Its Name", "Ask the Signpost", 513, "s07"),
    (
        "The Women Who Built Dive Bombers | Machines That Mattered",
        "Rivets at Dawn",
        3150,
        "s06",
    ),
    (
        "The Mars Rover Has Holes in Its Wheels",
        "Far From a Garage",
        1127,
        "s09",
    ),
    (
        "Over or Under? The 1891 Patent Settles It",
        "Settled by Patent",
        372,
        "s03",
    ),
    (
        "This Photo Is Over 100 Years Old, and the Colour Is Real",
        "Slow Shutter Club",
        1578,
        "s04",
    ),
    (
        "Auto Polo Was Exactly as Safe as It Looks",
        "Banned by Lunchtime",
        680,
        "s11",
    ),
    (
        "Not Every Bee Makes Honey",
        "Small Hairy Things",
        1196,
        "s08",
    ),
    (
        "People Used to Live in This Elephant",
        "Odd Little Buildings",
        3858,
        "s10",
    ),
    (
        "Lunch on a Space Station, 1970s Style",
        "Eaten Once",
        912,
        "s01",
    ),
    (
        "Why This Plane Flew With a Crooked Wing",
        "Lopsided Aircraft",
        2000,
        "s12",
    ),
    ("Knots", "The Drafting Floor", 184, "s02"),
    (
        "Eleven Ways to Fold a Paper Map, Ranked by a Cartographer Who Has Finally Given Up on All of Them",
        "The Drafting Floor",
        1412,
        "s02",
    ),
    (
        "The Staircase That Nobody Admits to Building",
        "Odd Little Buildings",
        744,
        "s10",
    ),
    (
        "Rindfleischetikettierungsüberwachungsaufgabenübertragungsgesetz",
        "Settled by Patent",
        655,
        "s03",
    ),
    (
        "What a Rivet Sounds Like When It Is About to Fail (Turn It Up)",
        "Rivets at Dawn",
        421,
        "s06",
    ),
    ("Egg Tempera in One Breath", "Egg and Gold Leaf", 58, "s05"),
    ("A Moth With No Mouth", "Small Hairy Things", 1333, "s08"),
    (
        "Four Wheels Are Two Too Many, and Other Things Said at a Race Track in 1912",
        "Banned by Lunchtime",
        5025,
        "s11",
    ),
    (
        "The Sandwich That Went to the Moon and Came Back",
        "Eaten Once",
        960,
        "s01",
    ),
    ("Who Paints the Signs?", "Ask the Signpost", 803, "s07"),
    (
        "One Exposure, Three Hours",
        "Slow Shutter Club",
        2411,
        "s04",
    ),
    (
        "Dust Storms Do Not Sound Like That",
        "Far From a Garage",
        1290,
        "s09",
    ),
];

pub fn channel(name: &str) -> Channel {
    let letters: String = name.chars().filter(char::is_ascii_alphanumeric).collect();
    Channel {
        id: ChannelId::new(format!("UC{letters:-<22.22}")).unwrap(),
        name: name.to_owned(),
    }
}

pub fn video(number: usize) -> Video {
    let (title, by, seconds, _) = VIDEOS[number % VIDEOS.len()];
    Video {
        id: VideoId::new(format!("invented-{number:02}")).unwrap(),
        title: title.to_owned(),
        channel: channel(by),
        seconds: Some(seconds),
        published: None,
        was_live: false,
    }
}

/// The picture that a title borrows, also when the title was shortened.
pub fn still_of(title: &str) -> &'static str {
    VIDEOS
        .iter()
        .find(|(whole, ..)| whole.starts_with(title))
        .map_or("s01", |(.., still)| still)
}

fn known(known: &Known) -> layout::Picture {
    // The layout has the same types, and both can be written as text.
    serde_json::from_value(serde_json::to_value(known).unwrap()).unwrap()
}

/// The prepared copies of the invented day: made once, and kept beside the build.
pub fn prepared() -> &'static Path {
    static FOLDER: OnceLock<PathBuf> = OnceLock::new();
    FOLDER.get_or_init(|| {
        let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("invented-day-2");
        let done = folder.join("done");
        if done.exists() {
            return folder;
        }
        let stills = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../material/stills");
        let finder = Finder::new().unwrap();
        for number in 1..=12 {
            let name = format!("s{number:02}");
            let out = folder.join(&name);
            fs::create_dir_all(&out).unwrap();
            let found = finder
                .prepare(&stills.join(format!("{name}.jpg")), &out)
                .unwrap();
            fs::write(out.join("known.json"), serde_json::to_vec(&found).unwrap()).unwrap();
        }
        // The moments of the film, and their copies for the night.
        for number in 1..=MOMENTS {
            let from = stills.join(format!("../moments/s02-{number}.jpg"));
            let (lit, night) = moment_files(&folder, number);
            fs::copy(&from, &lit).unwrap();
            let found = finder.prepare_moment(&lit, &night).unwrap();
            let known = serde_json::to_vec(&found).unwrap();
            fs::write(folder.join(format!("moment-{number}.json")), known).unwrap();
        }
        fs::write(done, "").unwrap();
        folder
    })
}

pub fn picture(still: &str) -> Picture {
    let folder = prepared().join(still);
    let found: Known =
        serde_json::from_slice(&fs::read(folder.join("known.json")).unwrap()).unwrap();
    Picture {
        known: known(&found),
        folder,
    }
}

/// Days and hours ago.
pub fn ago(days: i64, hours: i64) -> Timestamp {
    now().timestamp() - SignedDuration::from_hours(24 * days + hours)
}

pub fn row(number: usize, at: Timestamp) -> Row {
    let video = video(number);
    Row {
        picture: Some(picture(still_of(&video.title))),
        at: Some(at),
        playable: Playable::Unknown,
        follows: false,
        seen: Seen::No,
        video,
    }
}

const fn rows(rows: Vec<Row>, more: More) -> Listing {
    Listing::Rows { rows, more }
}

pub fn new() -> Listing {
    const DAYS: [i64; 20] = [0, 0, 1, 1, 1, 3, 3, 3, 4, 4, 5, 5, 5, 6, 6, 7, 7, 9, 9, 13];
    let of = |(number, days): (usize, &i64)| Row {
        follows: true,
        ..row(number, ago(*days, 1))
    };
    rows(DAYS.iter().enumerate().map(of).collect(), More::End)
}

pub fn history() -> Listing {
    const HALF: [(usize, u32, i64); 3] = [(3, 1480, 0), (4, 350, 1), (13, 1200, 2)];
    const WATCHED: [(usize, i64); 15] = [
        (0, 0),
        (1, 1),
        (2, 1),
        (5, 1),
        (6, 3),
        (7, 3),
        (8, 4),
        (9, 4),
        (10, 4),
        (11, 5),
        (12, 5),
        (14, 5),
        (15, 6),
        (16, 8),
        (17, 8),
    ];
    let half = HALF.iter().map(|(number, place, days)| Row {
        seen: Seen::Halfway { place: *place },
        ..row(*number, ago(*days, 2))
    });
    let watched = WATCHED.iter().map(|(number, days)| Row {
        seen: Seen::Watched,
        ..row(*number, ago(*days, 3))
    });
    // An export does not always say when.
    let imported = Row {
        seen: Seen::Watched,
        at: None,
        ..row(18, ago(0, 0))
    };
    rows(half.chain(watched).chain([imported]).collect(), More::There)
}

pub fn found() -> Listing {
    const AGES: [i64; 20] = [
        1500, 800, 3400, 760, 1490, 4400, 790, 270, 1900, 3000, 3010, 380, 2950, 5900, 400, 3700,
        15, 3001, 390, 2200,
    ];
    let of = |(number, days): (usize, &i64)| row(number + 2, ago(*days, 0));
    rows(AGES.iter().enumerate().map(of).collect(), More::There)
}

pub fn of_a_channel() -> Listing {
    const AGES: [i64; 14] = [1, 2, 2, 5, 15, 30, 33, 40, 60, 62, 90, 93, 200, 420];
    let of = |(number, days): (usize, &i64)| {
        let mut row = row(number, ago(*days, 0));
        row.video.channel = channel("The Drafting Floor");
        row
    };
    rows(AGES.iter().enumerate().map(of).collect(), More::There)
}

pub fn settings() -> SettingsNow {
    SettingsNow {
        endless: true,
        quiet: false,
        sponsorblock: true,
        followed: 41,
        refused_channels: 2,
        refused_videos: 5,
        version: "0.1".to_owned(),
    }
}

const CHANNELS: [&str; 24] = [
    "The Drafting Floor",
    "Egg and Gold Leaf",
    "Ask the Signpost",
    "Rivets at Dawn",
    "Far From a Garage",
    "Settled by Patent",
    "Slow Shutter Club",
    "Banned by Lunchtime",
    "Small Hairy Things",
    "Odd Little Buildings",
    "Eaten Once",
    "Lopsided Aircraft",
    "Glue",
    "A Quiet Hour With Somebody Else's Collection of Tin Openers",
    "Bridges, Mostly",
    "Salt and Rust",
    "Unfinished Cathedrals",
    "The Weather in 1816",
    "Left-Handed Tools",
    "Harbour Notes",
    "One Lens",
    "Second-Hand Maps",
    "The Bakery Opposite",
    "Trains That Never Ran",
];

/// Some followed by hand on different days, and the rest by one import.
pub fn followed(count: usize) -> Vec<FollowedChannel> {
    const BY_HAND: [i64; 8] = [0, 3, 8, 14, 26, 33, 45, 71];
    let import = ago(82, 0);
    (CHANNELS.iter().take(count).enumerate())
        .map(|(i, name)| FollowedChannel {
            channel: channel(name),
            since: BY_HAND.get(i).map_or(import, |days| ago(*days, 1)),
        })
        .collect()
}

pub fn refused(count: usize) -> Vec<RefusedThing> {
    const DAYS: [i64; 16] = [0, 1, 1, 3, 9, 10, 15, 22, 29, 36, 43, 50, 57, 64, 71, 78];
    (DAYS.iter().take(count).enumerate())
        .map(|(i, days)| {
            let video = video(i + 7);
            RefusedThing {
                refusal: if i % 4 == 1 {
                    Refusal::Channel(video.channel)
                } else {
                    Refusal::Video(video)
                },
                // What was refused before the library kept the time has none.
                at: (i != 15).then(|| ago(*days, 1)),
            }
        })
        .collect()
}

pub const LEFT_OUT: LeftOut = LeftOut {
    removed: 212,
    music: 340,
    ads: 96,
    other: 0,
    refused: 1,
    broken_files: 0,
};

/// Whom each of the first twelve is like, as in `material/day.json`. Two come from channels that he follows.
const LIKE: [&str; 12] = [
    "Lopsided Aircraft",
    "Slow Shutter Club",
    "Odd Little Buildings",
    "Lopsided Aircraft",
    "Small Hairy Things",
    "",
    "Egg and Gold Leaf",
    "Odd Little Buildings",
    "Far From a Garage",
    "",
    "Far From a Garage",
    "Ask the Signpost",
];

pub fn offer(number: usize) -> Offer {
    let video = video(number);
    let like = LIKE[number % 12];
    Offer {
        picture: Some(picture(still_of(&video.title))),
        pick: Pick {
            reason: if like.is_empty() {
                Reason::NewFromFollowed
            } else {
                Reason::BesideFollowed {
                    channels: vec![like.to_owned()],
                }
            },
            playable: Playable::Yes,
            video,
        },
        state: Offered::Waiting,
    }
}

/// The invented day. Numbers count from 1, as in the guide.
#[derive(Clone, Debug)]
pub struct Morning {
    pub twelve: Vec<Offer>,
    pub more: Vec<Offer>,
    pub notice: Option<Notice>,
}

impl Morning {
    pub fn new(count: usize) -> Self {
        Self {
            twelve: (0..count).map(offer).collect(),
            more: Vec::new(),
            notice: None,
        }
    }

    /// He watched the eighth and the eleventh already.
    pub fn usual() -> Self {
        Self::new(12)
            .is(8, Offered::Watched)
            .is(11, Offered::Watched)
    }

    pub fn is(mut self, number: usize, state: Offered) -> Self {
        self.twelve[number - 1].state = state;
        self
    }

    pub fn only_in_the_browser(mut self, number: usize) -> Self {
        self.twelve[number - 1].pick.playable = Playable::OnlyInBrowser;
        self
    }

    pub fn endless(mut self, more: usize) -> Self {
        self.more = (12..12 + more).map(offer).collect();
        self
    }

    pub fn says(mut self, notice: Notice) -> Self {
        self.notice = Some(notice);
        self
    }

    pub fn page(self) -> Today {
        let Self {
            twelve,
            more,
            notice,
        } = self;
        Today::Page {
            day: Day::at(&now()),
            twelve,
            more,
            notice,
        }
    }
}

/// So many moments are known of the film that plays.
pub const MOMENTS: u32 = 13;

fn moment_files(folder: &Path, number: u32) -> (PathBuf, PathBuf) {
    (
        folder.join(format!("moment-{number}.jpg")),
        folder.join(format!("moment-{number}-night.jpg")),
    )
}

/// The moments of the film, for a video of so many ms. Each stands in the middle of its part.
pub fn moments(length_ms: u32) -> Vec<Moment> {
    let folder = prepared();
    (1..=MOMENTS)
        .map(|number| {
            let known = fs::read(folder.join(format!("moment-{number}.json"))).unwrap();
            let known: trochlea_pictures::MomentKnown = serde_json::from_slice(&known).unwrap();
            let (picture, night) = moment_files(folder, number);
            Moment {
                at_ms: length_ms / MOMENTS * (number - 1) + length_ms / MOMENTS / 2,
                picture,
                night,
                face: known.face.map(|face| {
                    serde_json::from_value(serde_json::to_value(face).unwrap()).unwrap()
                }),
                contrast: known.contrast,
                look: known.look,
            }
        })
        .collect()
}
