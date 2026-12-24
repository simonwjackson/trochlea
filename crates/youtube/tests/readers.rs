//! Every reader against the invented answers in `tests/material`. No network.
#![allow(clippy::unwrap_used, clippy::panic)]

use std::{
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};

use jiff::Timestamp;
use tempfile::TempDir;
use trochlea_core::{ChannelId, Helper, Playable, Trouble, VideoId};
use trochlea_youtube::{
    Answer, HandClock, Length, ListId, Meaning, Net, NetTrouble, PartKind, Recorded, Request, When,
    YouTube, usable_parts,
};

fn material() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/material")
}

fn now() -> Timestamp {
    "2026-12-23T19:00:00Z".parse().unwrap()
}

/// What the network does to one address, in front of the recorded answers.
#[derive(Clone, Copy, Debug)]
enum Says {
    Status(u16),
    SentAway,
    Body(&'static str),
    Nothing(NetTrouble),
}

/// The recorded answers, with trouble at chosen addresses, and a list of what was asked.
struct Troubled {
    recorded: Recorded,
    at: Vec<(&'static str, Says)>,
    asked: Arc<Mutex<Vec<Request>>>,
}

impl Net for Troubled {
    fn send(&self, request: Request) -> Result<Answer, NetTrouble> {
        self.asked.lock().unwrap().push(request.clone());
        let says = self
            .at
            .iter()
            .find(|(address, _)| request.url.contains(address))
            .map(|(_, says)| *says);
        let answer = |status, headers, body: &str| {
            Ok(Answer {
                status,
                headers,
                body: body.as_bytes().to_vec(),
            })
        };
        match says {
            None => self.recorded.send(request),
            Some(Says::Status(status)) => answer(status, Vec::new(), ""),
            Some(Says::SentAway) => answer(
                302,
                vec![(
                    "Location".to_owned(),
                    "https://www.google.com/sorry/index?continue=x".to_owned(),
                )],
                "",
            ),
            Some(Says::Body(body)) => answer(200, Vec::new(), body),
            Some(Says::Nothing(trouble)) => Err(trouble),
        }
    }
}

struct Setup {
    youtube: YouTube,
    asked: Arc<Mutex<Vec<Request>>>,
    _folder: TempDir,
}

fn with(at: Vec<(&'static str, Says)>) -> Setup {
    let folder = tempfile::tempdir().unwrap();
    let asked = Arc::<Mutex<Vec<Request>>>::default();
    let net = Troubled {
        recorded: Recorded::open(&material()).unwrap(),
        at,
        asked: asked.clone(),
    };
    let youtube = YouTube::new(
        net,
        Arc::new(HandClock::at(now())),
        &folder.path().join("visitor.json"),
    );
    Setup {
        youtube,
        asked,
        _folder: folder,
    }
}

fn youtube() -> Setup {
    with(vec![])
}

fn kiln() -> ChannelId {
    ChannelId::new("UCinventedchannel0000002").unwrap()
}

fn clock_video() -> VideoId {
    VideoId::new("inv0001cloc").unwrap()
}

#[test]
fn a_search_has_twenty_videos_and_a_second_page_with_others() {
    let at = youtube();
    let (when, length) = (Some(When::ThisYear), Some(Length::Over20Minutes));
    let first = at
        .youtube
        .search("how clocks are repaired", when, length, None)
        .unwrap();
    assert_eq!(first.cards.len(), 20);
    let one = &first.cards[0];
    assert_eq!(
        (one.video.id.as_str(), one.video.seconds),
        ("inv0001cloc", Some(25 * 60 + 3))
    );
    assert_eq!(one.video.channel.id.as_str(), "UCinventedchannel0000001");
    let second = at
        .youtube
        .search("how clocks are repaired", when, length, first.next.as_ref())
        .unwrap();
    assert!(!second.cards.is_empty());
    assert!(second.cards.iter().all(|card| {
        first
            .cards
            .iter()
            .all(|other| other.video.id != card.video.id)
    }));
}

#[test]
fn nothing_found_is_an_empty_list_and_no_trouble() {
    let at = youtube();
    let found = at
        .youtube
        .search(
            "plorfnagle trimbuxt",
            Some(When::Today),
            Some(Length::Over20Minutes),
            None,
        )
        .unwrap();
    assert_eq!((found.cards.len(), found.next), (0, None));
}

#[test]
fn a_channel_page_names_the_channel_and_goes_on_with_its_list() {
    let at = youtube();
    let page = at.youtube.channel(&kiln(), None).unwrap();
    assert_eq!(
        (page.channel.name.as_str(), page.followers.as_deref()),
        ("The Quiet Kiln", Some("312K subscribers"))
    );
    assert_eq!(page.videos.cards.len(), 30);
    let members: Vec<_> = page
        .videos
        .cards
        .iter()
        .filter(|card| card.playable == Playable::OnlyInBrowser)
        .collect();
    assert_eq!(
        members.len(),
        1,
        "a members-only video says so on its card, and stays (D49)"
    );
    assert!(
        page.videos
            .cards
            .iter()
            .all(|card| card.video.channel == page.channel),
        "also a video of two channels"
    );

    // The answer holds other marks of a next page, for the sort buttons and the "About" panel.
    let next = at
        .youtube
        .channel(&kiln(), page.videos.next.as_ref())
        .unwrap();
    assert!(!next.videos.cards.is_empty());
    assert_eq!(next.channel, page.channel);
}

#[test]
fn what_does_not_exist_is_not_found() {
    let at = youtube();
    let nobody = ChannelId::new("UCinventedchannel9999999").unwrap();
    let missing = with(vec![(
        "/browse",
        Says::Body(r#"{"alerts":[{"alertRenderer":{"type":"ERROR"}}]}"#),
    )]);
    assert_eq!(
        missing.youtube.channel(&nobody, None).unwrap_err(),
        Trouble::NotFound
    );
    let no_list = ListId::new("PLinventedmissing").unwrap();
    assert_eq!(
        at.youtube.playlist(&no_list, None).unwrap_err(),
        Trouble::NotFound
    );
    assert_eq!(
        at.youtube
            .meaning("https://www.youtube.com/@nobody-invented")
            .unwrap_err(),
        Trouble::NotFound
    );
}

#[test]
fn a_feed_has_the_second_and_no_length() {
    let at = youtube();
    let new = at.youtube.new_videos(&kiln()).unwrap();
    assert_eq!(new.len(), 15);
    assert_eq!(new[0].video.title, "What a cracked pot tells you");
    assert_eq!(
        new[0].video.published,
        Some("2026-12-23T09:00:07Z".parse().unwrap())
    );
    assert_eq!(new[0].video.seconds, None);
    assert_eq!(new[0].video.channel.name, "The Quiet Kiln");
}

#[test]
fn when_the_feeds_are_down_the_list_answers_and_the_feeds_rest() {
    let at = with(vec![("/feeds/", Says::Status(503))]);
    let new = at.youtube.new_videos(&kiln()).unwrap();
    assert!(new.len() > 15, "a list has more than a feed: {}", new.len());
    assert_eq!(new[0].video.published, None, "the age on a card is rounded");
    let between = new[0].came_out.unwrap();
    assert!(between.earliest < between.latest && between.latest < now());
    at.youtube.new_videos(&kiln()).unwrap();
    let feeds = at
        .asked
        .lock()
        .unwrap()
        .iter()
        .filter(|request| request.url.contains("/feeds/"))
        .count();
    assert_eq!(
        feeds, 1,
        "the second channel does not ask a server that is down"
    );
}

#[test]
fn a_feed_alone_is_one_request_and_says_what_is_missing() {
    let at = youtube();
    assert_eq!(at.youtube.feed(&kiln()).unwrap().len(), 15);
    let down = with(vec![("/feeds/", Says::Status(503))]);
    for _ in 0..2 {
        // One failure says nothing about the next channel. Whoever asks many decides when to stop.
        assert_eq!(
            down.youtube.feed(&kiln()).unwrap_err(),
            Trouble::NotAnswering
        );
    }
    assert_eq!(down.youtube.asked(), 2);
    assert!(down.youtube.newest_in_list(&kiln()).unwrap().len() > 15);
    let none = with(vec![("/feeds/", Says::Status(404))]);
    assert_eq!(none.youtube.feed(&kiln()).unwrap_err(), Trouble::NotFound);
    assert_eq!(
        none.youtube.stream_feed(&kiln()).unwrap_err(),
        Trouble::NotFound
    );
    let sent = &none.asked.lock().unwrap()[1].url;
    assert!(
        sent.ends_with("playlist_id=UULVinventedchannel0000002"),
        "{sent}"
    );
}

#[test]
fn d15_related_videos_leave_shorts_out_and_know_a_finished_stream() {
    let at = youtube();
    let beside = at.youtube.related(&clock_video(), None).unwrap();
    assert_eq!(beside.cards.len(), 20, "the Short between them is no card");
    assert!(
        beside
            .cards
            .iter()
            .all(|card| card.video.channel.id.as_str().starts_with("UC"))
    );
    assert!(
        beside
            .cards
            .iter()
            .filter(|card| card.video.was_live)
            .count()
            < 5
    );
    let second = at
        .youtube
        .related(&clock_video(), beside.next.as_ref())
        .unwrap();
    assert!(!second.cards.is_empty());
}

#[test]
fn a_playlist_goes_on_with_its_other_kind_of_mark() {
    let at = youtube();
    let list = at
        .youtube
        .playlist(&ListId::new("UULFinventedchannel0000002").unwrap(), None)
        .unwrap();
    assert!(list.next.is_some());
    assert_eq!(list.cards[0].video.channel.id, kiln());
}

#[test]
fn d46_a_playlist_has_a_name() {
    let id = ListId::new("PLinventedlist000000000000000000001").unwrap();
    let (listed, name) = youtube().youtube.playlist_with_name(&id, None).unwrap();
    assert!(!listed.cards.is_empty());
    assert_eq!(name.as_deref(), Some("Slow repairs"));
}

#[test]
fn links_with_a_name_are_asked_for() {
    let at = youtube();
    assert_eq!(
        at.youtube
            .meaning("https://www.youtube.com/@thequietkiln-invented")
            .unwrap(),
        Meaning::Channel(kiln())
    );
    assert_eq!(
        at.youtube
            .meaning("youtube.com/user/quietkilninvented?x=1")
            .unwrap(),
        Meaning::Channel(kiln())
    );
    let short = VideoId::new("invs001reel").unwrap();
    assert!(at.youtube.is_short(&short).unwrap());
    assert!(!at.youtube.is_short(&clock_video()).unwrap());
}

#[test]
fn d40_parts_come_by_a_piece_of_a_hash_and_overlaps_are_joined() {
    let at = youtube();
    let parts = at.youtube.parts_to_skip(&clock_video()).unwrap();
    let kinds: Vec<_> = parts.iter().map(|part| part.kind).collect();
    assert_eq!(
        kinds,
        [
            PartKind::Intro,
            PartKind::Sponsor,
            PartKind::OwnAd,
            PartKind::Credits
        ]
    );
    let sent = at.asked.lock().unwrap()[0].url.clone();
    assert!(
        !sent.contains("inv0001cloc"),
        "the service must not learn the video"
    );

    let usable = usable_parts(&parts, 597);
    let spans: Vec<_> = usable
        .iter()
        .map(|part| (part.from_ms, part.to_ms))
        .collect();
    assert_eq!(spans, [(0, 5310), (57_979, 101_000), (570_200, 597_221)]);
    assert!(
        usable_parts(&parts, 640).is_empty(),
        "marked for another cut of the video"
    );
}

#[test]
fn r4_without_sponsorblock_the_trouble_has_its_name() {
    let at = with(vec![(
        "sponsor.ajay.app",
        Says::Nothing(NetTrouble::NoAnswer),
    )]);
    let missing = Trouble::HelperMissing(Helper::SponsorBlock);
    assert_eq!(
        at.youtube.parts_to_skip(&clock_video()).unwrap_err(),
        missing
    );
}

#[test]
fn a_thumbnail_is_the_largest_that_exists() {
    let at = youtube();
    let large = at.youtube.thumbnail(&clock_video()).unwrap();
    assert_eq!(
        large,
        std::fs::read(material().join("thumbnail/hq720.jpg")).unwrap()
    );
    let old = with(vec![("/hq720.jpg", Says::Status(404))]);
    let smaller = old.youtube.thumbnail(&clock_video()).unwrap();
    assert_eq!(
        smaller,
        std::fs::read(material().join("thumbnail/hqdefault.jpg")).unwrap()
    );
    let none = with(vec![("i.ytimg.com", Says::Status(404))]);
    assert_eq!(
        none.youtube.thumbnail(&clock_video()).unwrap_err(),
        Trouble::NotFound
    );
}

#[test]
fn the_first_visitor_id_is_kept_and_sent_from_then_on() {
    let at = with(vec![(
        "/browse",
        Says::Body(
            r#"{"responseContext":{"visitorData":"invented-visitor"},"alerts":[{"alertRenderer":{"type":"ERROR"}}]}"#,
        ),
    )]);
    at.youtube.channel(&kiln(), None).unwrap_err();
    at.youtube.related(&clock_video(), None).unwrap();
    let asked = at.asked.lock().unwrap();
    let visitor = |request: &Request| {
        request
            .headers
            .iter()
            .any(|(name, value)| *name == "X-Goog-Visitor-Id" && value == "invented-visitor")
    };
    let sent: Vec<_> = asked.iter().map(visitor).collect();
    assert_eq!(
        sent,
        [false, false, true],
        "the version, the channel, then the related videos"
    );
    let body = asked[2].body.clone().unwrap();
    assert!(
        body.contains(r#""visitorData":"invented-visitor""#) && body.contains(r#""hl":"en""#),
        "{body}"
    );
}

#[test]
fn a_refusal_is_one_in_each_of_its_shapes() {
    for says in [Says::Status(429), Says::SentAway] {
        let at = with(vec![("/next", says)]);
        let refused = at.youtube.related(&clock_video(), None).unwrap_err();
        assert!(
            matches!(refused, Trouble::Refused { .. }),
            "{says:?}: {refused:?}"
        );
        let before = at.youtube.asked();
        assert_eq!(
            at.youtube.related(&clock_video(), None).unwrap_err(),
            refused
        );
        assert_eq!(at.youtube.asked(), before, "nobody asks again");
        assert_eq!(
            at.youtube
                .search("how clocks are repaired", None, None, None)
                .err(),
            Some(Trouble::NotAnswering),
            "others go on"
        );
    }
}

#[test]
fn a_server_that_is_down_is_not_a_missing_network() {
    let down = with(vec![("/next", Says::Status(500))]);
    assert_eq!(
        down.youtube.related(&clock_video(), None).unwrap_err(),
        Trouble::NotAnswering
    );
    let slow = with(vec![("/next", Says::Nothing(NetTrouble::NoAnswer))]);
    assert_eq!(
        slow.youtube.related(&clock_video(), None).unwrap_err(),
        Trouble::NotAnswering
    );
    let offline = with(vec![("youtube.com", Says::Nothing(NetTrouble::Offline))]);
    assert_eq!(
        offline.youtube.related(&clock_video(), None).unwrap_err(),
        Trouble::Offline
    );
}

#[test]
fn missing_cards_are_a_change_and_not_an_empty_day() {
    let no_cards = r#"{"contents":{"twoColumnWatchNextResults":{"secondaryResults":{"results":[{"somethingNew":{}}]}}}}"#;
    for (address, body) in [("/next", no_cards), ("/next", "{}"), ("/next", "<html>")] {
        let at = with(vec![(address, Says::Body(body))]);
        let trouble = at.youtube.related(&clock_video(), None).unwrap_err();
        assert!(
            matches!(trouble, Trouble::Changed { .. }),
            "{body}: {trouble:?}"
        );
    }
    let at = with(vec![("/search", Says::Body("{\"contents\":{}}"))]);
    assert!(matches!(
        at.youtube.search("x", None, None, None),
        Err(Trouble::Changed { .. })
    ));
    let at = with(vec![("/browse", Says::Body("{\"contents\":{}}"))]);
    assert!(matches!(
        at.youtube.channel(&kiln(), None),
        Err(Trouble::Changed { .. })
    ));
}
