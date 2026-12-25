//! From the import to the third morning, as an invented person lives it: the real parts, no network and no screen.

use std::collections::BTreeSet;

use crate::common::{
    FOLLOWS, Phone, Since, Window, a_minute, at, export, ids,
    invented::{Special, channel, number, parts, published, special},
    outside::Says,
    page_of, rows_of, watched_before,
};
use jiff::SignedDuration;
use trochlea_app::{
    night::{Alone, alone},
    timer::Wakes,
};
use trochlea_core::{ChannelId, Reason, Trouble, VideoId};
use trochlea_screens::messages::{
    Ask, Control, Deed, Import, Listing, Notice, Offer, Offered, Page, Playback, Refusal, Row,
    Seen, Tell, Today,
};

fn follows(offer: &Offer) -> bool {
    FOLLOWS.contains(&number(&offer.pick.video.channel.id))
}

/// D11, D15, D16: twelve, one for each channel, at least four from unknown ones, and nothing that he knows.
fn keeps_the_promises(twelve: &[Offer], known: &BTreeSet<VideoId>) {
    assert_eq!(twelve.len(), 12);
    let channels: BTreeSet<_> = twelve
        .iter()
        .map(|offer| &offer.pick.video.channel.id)
        .collect();
    assert_eq!(channels.len(), 12, "one for each channel");
    let unknown = twelve.iter().filter(|offer| !follows(offer)).count();
    assert!(
        unknown >= 4,
        "{unknown} from channels that he does not follow"
    );
    assert_eq!(ids(twelve).intersection(known).count(), 0, "he knows it");
    for offer in twelve {
        assert!(
            offer.picture.is_some(),
            "its picture was made before the page"
        );
        let special = special(offer.pick.video.id.as_str());
        assert!(
            !matches!(special, Special::Gone | Special::Live),
            "{special:?}"
        );
    }
}

/// What followed channels published in these hours, and what plays of it.
fn new_between(from: jiff::Timestamp, to: jiff::Timestamp) -> BTreeSet<VideoId> {
    let all = FOLLOWS
        .iter()
        .flat_map(|of| (0..200).map(move |n| (*of, n)));
    all.filter(|(of, n)| (from..to).contains(&published(*of, *n)))
        .map(|(of, n)| crate::common::invented::video(of, n))
        .collect()
}

/// What he did with the page of the first day.
struct Evening {
    watched: VideoId,
    halfway: VideoId,
    refused: VideoId,
    refused_channel: ChannelId,
    put_away: VideoId,
}

#[test]
fn three_days_of_an_invented_person() {
    let phone = Phone::new(at(23, 19));
    *phone.outside.pictures.lock().unwrap() = true;
    let known: BTreeSet<_> = watched_before().collect();
    let (window, first) = the_first_evening(&phone);
    keeps_the_promises(&first, &known);
    let evening = he_uses_the_page(&window, &first);
    phone.close(window);
    let asked = a_night_with_the_app_closed(&phone);

    let mut dealt_with = known;
    dealt_with.extend([&evening.watched, &evening.refused, &evening.put_away].map(Clone::clone));
    let (window, second) = the_second_morning(&phone, &evening);
    assert_eq!(
        phone.outside.asked().len(),
        asked,
        "the page was finished in the night"
    );
    keeps_the_promises(&second, &dealt_with);
    let from_refused = |offer: &Offer| offer.pick.video.channel.id == evening.refused_channel;
    assert!(!second.iter().any(from_refused));

    let third = a_night_with_the_app_open(&phone, &window);
    keeps_the_promises(&third, &dealt_with);
    assert_ne!(ids(&second), ids(&third));
    window.app.close();
}

/// Nobody is followed, so nothing is asked and nothing is chosen (D44). Then he imports his channels (D57), and the first
/// twelve are chosen while he looks at New (D52).
fn the_first_evening(phone: &Phone) -> (Window, Vec<Offer>) {
    let window = phone.open();
    window.wait("the start", Since(0), |tell| {
        matches!(tell, Tell::Today(Today::NothingToStartFrom)).then_some(())
    });
    assert_eq!(phone.outside.asked().len(), 0, "nobody was asked");

    *phone.around.file.lock().unwrap() = Some(export(phone));
    let imported = window.ask("the import", Ask::ChooseExport, |tell| match tell {
        Tell::Import(Import::Done {
            channels, watched, ..
        }) => Some((*channels, *watched)),
        _ => None,
    });
    assert_eq!(imported, (8, 30));
    window.app.ask(Ask::Show(Page::New));
    let first = window.day(23);
    let chosen = window.place_of(|tell| matches!(tell, Tell::Today(Today::BeingChosen)));
    let new = window.place_of(|tell| rows_of(tell).is_some_and(|rows| !rows.is_empty()));
    let page = window.place_of(|tell| page_of(tell, 23).is_some());
    assert!(chosen < new && new < page, "{chosen} {new} {page}");
    (window, first)
}

/// One watched, one half-watched, one refused, one channel refused, one put away. The page stays the same (D11).
fn he_uses_the_page(window: &Window, first: &[Offer]) -> Evening {
    let unknown: Vec<&Offer> = first.iter().filter(|offer| !follows(offer)).collect();
    let [a, b, c, d, ..] = unknown[..] else {
        panic!("four of unknown channels")
    };
    let e = first.iter().find(|offer| follows(offer)).unwrap();
    window.watch_to(&a_minute(&a.pick.video), 52_000);
    window.watch_to(&a_minute(&b.pick.video), 20_000);
    for deed in [
        Deed::Refuse(Refusal::Video(c.pick.video.clone())),
        Deed::Refuse(Refusal::Channel(d.pick.video.channel.clone())),
        Deed::PutAway(e.pick.video.id.clone()),
    ] {
        window.app.ask(Ask::Do(deed));
    }
    window.settled();
    let now = window.last(|tell| page_of(tell, 23)).unwrap();
    assert_eq!(ids(&now), ids(first));
    let state = |wanted: &Offer| {
        let same = |offer: &&Offer| offer.pick.video.id == wanted.pick.video.id;
        now.iter().find(same).unwrap().state
    };
    assert_eq!(state(a), Offered::Watched);
    assert_eq!(state(b), Offered::Waiting);
    for refused in [c, d] {
        assert_eq!(state(refused), Offered::Refused);
    }
    assert_eq!(state(e), Offered::PutAway, "he put away the news (D43)");
    let history = window.rows("the history", Page::History);
    let half = &history[0];
    assert_eq!(half.video.id, b.pick.video.id, "half-watched on top (D56)");
    assert!(
        matches!(half.seen, Seen::Halfway { place: 19..=30 }),
        "{:?}",
        half.seen
    );
    assert_eq!(history[1].video.id, a.pick.video.id);
    assert_eq!(history[1].seen, Seen::Watched);
    Evening {
        watched: a.pick.video.id.clone(),
        halfway: b.pick.video.id.clone(),
        refused: c.pick.video.id.clone(),
        refused_channel: d.pick.video.channel.id.clone(),
        put_away: e.pick.video.id.clone(),
    }
}

/// It waits for four in the morning and for the charger, and works once (D48). Gives how often YouTube was asked.
fn a_night_with_the_app_closed(phone: &Phone) -> usize {
    phone.clock.set(at(24, 3));
    assert_eq!(alone(&phone.world(), || ()), Alone::NotNow, "before four");
    phone.clock.set(at(24, 4));
    let without_a_charger = alone(&phone.world(), || ());
    assert_eq!(without_a_charger, Alone::NotNow);
    *phone.cable.0.lock().unwrap() = true;
    let before = phone.outside.asked().len();
    assert_eq!(alone(&phone.world(), || ()), Alone::Done);
    let asked = phone.outside.asked().len();
    assert!(asked > before);
    let again = alone(&phone.world(), || ());
    assert_eq!(again, Alone::NotNow, "once for each day");
    assert_eq!(phone.outside.asked().len(), asked);
    *phone.cable.0.lock().unwrap() = false;
    asked
}

/// The page is there, and New has what came out since yesterday morning (D30, D43), the newest first.
fn the_second_morning(phone: &Phone, evening: &Evening) -> (Window, Vec<Offer>) {
    phone.clock.set(at(24, 7));
    let window = phone.open();
    let second = window.day(24);
    window.settled();
    let new = window.rows("New", Page::New);
    let shown: BTreeSet<_> = new.iter().map(|row| row.video.id.clone()).collect();
    let since_yesterday = new_between(at(23, 4), at(24, 4));
    let missing: Vec<_> = since_yesterday
        .difference(&shown)
        .filter(|id| **id != evening.put_away)
        .collect();
    assert!(
        !since_yesterday.is_empty() && missing.is_empty(),
        "{missing:?}"
    );
    assert!(new.iter().map(|row| row.at).rev().is_sorted());
    assert!(!shown.contains(&evening.put_away));
    assert!(!shown.contains(&evening.halfway) || follows_id(&new, &evening.halfway));
    (window, second)
}

fn follows_id(rows: &[Row], id: &VideoId) -> bool {
    rows.iter().any(|row| row.video.id == *id && row.follows)
}

/// He sleeps, and the page changes only when he wants it (D48).
fn a_night_with_the_app_open(phone: &Phone, window: &Window) -> Vec<Offer> {
    *phone.cable.0.lock().unwrap() = true;
    phone.clock.set(at(25, 4));
    let night = window.now();
    window.app.look_at_the_clock();
    let day_with = |wanted: Notice| {
        move |tell: &Tell| match tell {
            Tell::Today(Today::Page { day, notice, .. }) if *notice == Some(wanted.clone()) => {
                Some(day.date().day())
            }
            _ => None,
        }
    };
    let works = window.wait("the work", night, day_with(Notice::NextIsBeingChosen));
    let ready = window.wait("the end of it", night, day_with(Notice::NextIsReady));
    assert_eq!(
        (works, ready),
        (24, 24),
        "he still sees the page of the 24th"
    );
    window.ask("the new page", Ask::ShowToday, |tell| page_of(tell, 25))
}

#[test]
fn d48_without_a_charger_the_work_waits_until_he_is_here() {
    let phone = Phone::new(at(23, 19));
    let window = phone.with_a_first_day();
    // The app stays open in his pocket until the next day.
    phone.clock.set(at(24, 6));
    let morning = window.now();
    let asked = phone.outside.asked_for("www.youtube.com");
    window.app.look_at_the_clock();
    window.wait("it waits", morning, |tell| match tell {
        Tell::Today(Today::Page { notice, .. }) => {
            (*notice == Some(Notice::NextWaitsForCharger)).then_some(())
        }
        _ => None,
    });
    assert_eq!(phone.outside.asked_for("www.youtube.com"), asked);
    // He looks at it, and that is as good as opening the app.
    window.app.ask(Ask::Show(Page::History));
    window.wait("the new page is ready", morning, |tell| match tell {
        Tell::Today(Today::Page { notice, .. }) => {
            (*notice == Some(Notice::NextIsReady)).then_some(())
        }
        _ => None,
    });
}

#[test]
fn d47_a_video_goes_on_where_he_stopped_and_the_app_ends_within_a_second() {
    let phone = Phone::new(at(23, 19));
    let window = phone.with_a_first_day();
    let offer = window.day(23).remove(0);
    let video = a_minute(&offer.pick.video);
    phone
        .outside
        .sponsored
        .lock()
        .unwrap()
        .insert(video.id.clone());
    let since = window.now();
    window.app.ask(Ask::Watch(video.clone()));
    // What stands around the picture comes with the page of the video.
    let about = window.wait("the strip", since, |tell| match tell {
        Tell::About(about) if !about.moments.is_empty() => Some(about.clone()),
        _ => None,
    });
    assert_eq!(about.captions, ["English"]);
    assert_eq!(about.moments.len(), 24);
    assert!(
        about
            .moments
            .iter()
            .all(|moment| moment.picture.is_file() && moment.night.is_file())
    );
    let cuts = window.wait("the sponsor in the strip", since, |tell| match tell {
        Tell::About(about) => (!about.cuts.is_empty()).then(|| about.cuts.clone()),
        _ => None,
    });
    assert_eq!((cuts[0].from_ms, cuts[0].to_ms), (10_000, 20_000));
    window.wait("it is skipped", since, |tell| {
        matches!(tell, Tell::Playback(Playback::Skipped(cut)) if *cut == cuts[0]).then_some(())
    });
    window.app.ask(Ask::Control(Control::Captions(Some(0))));
    window.wait("a caption", since, |tell| {
        matches!(tell, Tell::Playback(Playback::Caption(Some(text))) if text == "Salt.")
            .then_some(())
    });
    window
        .app
        .ask(Ask::Control(Control::Jump { to_ms: 31_000 }));
    window.wait("the place", since, |tell| {
        matches!(tell, Tell::Playback(Playback::Playing { at_ms: 31_500.. })).then_some(())
    });
    // He closes the window while it plays.
    let closing = std::time::Instant::now();
    window.app.close();
    assert!(closing.elapsed() < std::time::Duration::from_secs(1));
    phone.close(window);

    let window = phone.open();
    let place = window.rows("the history", Page::History)[0].clone();
    assert_eq!(place.video.id, video.id);
    let Seen::Halfway { place } = place.seen else {
        panic!("{:?}", place.seen)
    };
    assert!((31..=45).contains(&place), "{place}");
    let since = window.now();
    window.app.ask(Ask::Watch(video));
    let first = window.wait("the first word", since, |tell| match tell {
        Tell::Playback(Playback::Playing { at_ms }) => Some(*at_ms),
        _ => None,
    });
    assert!(first >= place * 1000, "{first}");
}

#[test]
fn d46_a_playlist_that_comes_late_does_not_take_him_back() {
    use trochlea_screens::messages::Link;
    let phone = Phone::new(at(23, 19));
    let window = phone.with_a_first_day();
    phone.outside.at("VLPLinvented34", Says::Hangs);
    let since = window.now();
    window
        .app
        .open_link("https://www.youtube.com/playlist?list=PLinvented34".to_owned());
    window.wait("its page", since, |tell| {
        matches!(tell, Tell::Link(Link::Playlist { .. })).then_some(())
    });
    window.rows("he goes on", Page::New);
    let since = window.now();
    phone.outside.is_well();
    window.wait("the playlist", since, |tell| {
        matches!(tell, Tell::Playlist(Listing::Rows { .. })).then_some(())
    });
    let leads = |tell: &Tell| matches!(tell, Tell::Link(_)).then_some(());
    assert!(window.ever(since, leads).is_none());
}

fn plays(tell: &Tell) -> Option<u32> {
    match tell {
        Tell::Playback(Playback::Playing { at_ms }) => Some(*at_ms),
        _ => None,
    }
}

#[test]
fn d47_a_video_that_he_leaves_for_a_page_waits_at_its_place() {
    let phone = Phone::new(at(23, 19));
    let window = phone.with_a_first_day();
    let video = a_minute(&window.day(23)[0].pick.video);
    let since = window.now();
    window.app.ask(Ask::Watch(video.clone()));
    window.wait("it plays", since, plays);
    let to_ms = 31_000;
    window.app.ask(Ask::Control(Control::Jump { to_ms }));
    window.wait("the place", since, |tell| {
        plays(tell).filter(|at| *at >= to_ms)
    });
    // The window says both, one after the other.
    let left = window.now();
    window.app.ask(Ask::Control(Control::Pause));
    let page = window.rows("the page knows the place", Page::History);
    assert_eq!(page[0].video.id, video.id);
    assert!(
        matches!(page[0].seen, Seen::Halfway { place: 31..=40 }),
        "{:?}",
        page[0].seen
    );
    let paused = window.wait("it waits", left, |tell| match tell {
        Tell::Playback(Playback::Paused { at_ms }) => Some(*at_ms),
        _ => None,
    });
    let back = window.now();
    window.app.ask(Ask::Control(Control::Play));
    let first = window.wait("it goes on", back, plays);
    assert!((paused..paused + 3_000).contains(&first), "{first}");
}

#[test]
fn a_pause_that_comes_before_the_player_is_not_lost() {
    let phone = Phone::new(at(23, 19));
    let window = phone.with_a_first_day();
    let video = a_minute(&window.day(23)[0].pick.video);
    let since = window.now();
    window.app.ask(Ask::Watch(video));
    window.app.ask(Ask::Control(Control::Pause));
    window.wait("it is there, and stands still", since, |tell| {
        matches!(tell, Tell::Playback(Playback::Paused { .. })).then_some(())
    });
    assert_eq!(window.ever(since, plays), None);
}

#[test]
fn d43_an_unfollow_can_be_undone_and_new_follows_him() {
    let phone = Phone::new(at(23, 19));
    let window = phone.with_a_first_day();
    let new = window.rows("New", Page::New);
    let left = new[0].video.channel.clone();
    let of = |rows: &[Row]| {
        rows.iter()
            .filter(|row| row.video.channel.id == left.id)
            .count()
    };
    assert!(of(&new) > 0);
    let deed = Deed::Unfollow(left.clone());
    let without = window.ask("New without it", Ask::Do(deed.clone()), rows_of);
    assert_eq!(of(&without), 0);
    let again = window.ask("New with it", Ask::Undo(deed), rows_of);
    assert_eq!(of(&again), of(&new));
}

#[test]
fn d13_endless_mode_comes_and_goes_without_a_request() {
    let phone = Phone::new(at(23, 19));
    let window = phone.with_a_first_day();
    let more = |tell: &Tell| match tell {
        Tell::Today(Today::Page { more, .. }) => Some(more.len()),
        _ => None,
    };
    window.settled();
    let long = window.last(more).unwrap();
    assert!(long > 20, "it is on at first");
    let asked = phone.outside.asked_for("/v1/");
    let off = Ask::Change(trochlea_screens::messages::Setting::Endless(false));
    assert_eq!(window.ask("the end after twelve", off, more), 0);
    let on = Ask::Change(trochlea_screens::messages::Setting::Endless(true));
    assert_eq!(window.ask("the rest of the day", on, more), long);
    assert_eq!(phone.outside.asked_for("/v1/"), asked);
}

#[test]
fn d33_a_search_a_channel_and_more_of_both() {
    let phone = Phone::new(at(23, 19));
    let window = phone.with_a_first_day();
    let search = trochlea_screens::messages::Search {
        words: "channel 40".to_owned(),
        ..Default::default()
    };
    let rows = window.rows("what was found", Page::Search(search.clone()));
    assert_eq!(rows.len(), 15);
    assert!(rows.iter().all(|row| row.video.channel == channel(40)));
    let more = |least: usize| move |tell: &Tell| rows_of(tell).filter(|rows| rows.len() > least);
    let since = window.now();
    window.app.ask(Ask::More(Page::Search(search.clone())));
    let all = window.wait("the next ones", since, more(15));
    assert_eq!(all.len(), 30);
    assert_eq!(
        all[..15]
            .iter()
            .map(|row| &row.video.id)
            .collect::<Vec<_>>(),
        rows.iter().map(|row| &row.video.id).collect::<Vec<_>>()
    );
    // Going back to the same search asks nobody.
    let asked = phone.outside.asked_for("/v1/search");
    window.rows("the same again", Page::Search(search));
    assert_eq!(phone.outside.asked_for("/v1/search"), asked);
    // R1: a channel that is not for him is still found.
    let refused = Deed::Refuse(Refusal::Channel(channel(41)));
    window.app.ask(Ask::Do(refused));
    let id = channel(41).id;
    let (name, listed) = window.ask(
        "a channel",
        Ask::Show(Page::Channel(id)),
        |tell| match tell {
            Tell::Channel {
                channel,
                videos: Listing::Rows { rows, .. },
                ..
            } => Some((channel.name.clone(), rows.len())),
            _ => None,
        },
    );
    assert_eq!((name.as_str(), listed), ("Channel 41", 15));
}

#[test]
fn d46_links_lead_to_what_they_name() {
    use trochlea_screens::messages::Link;
    let phone = Phone::new(at(23, 19));
    let window = phone.with_a_first_day();
    let led = |link: &str| {
        let since = window.now();
        window.app.open_link(link.to_owned());
        window.wait(link, since, |tell| match tell {
            Tell::Link(Link::Playlist {
                videos: Listing::Looking,
                ..
            }) => None,
            Tell::Link(link) => Some(link.clone()),
            _ => None,
        })
    };
    let id = window.day(23)[0].pick.video.id.clone();
    let Link::Video(video) = led(&format!("https://youtu.be/{}?t=25", id.as_str())) else {
        panic!("a video")
    };
    assert_eq!(
        (&video.id, parts(id.as_str()).0),
        (&id, number(&video.channel.id))
    );
    // The screen plays it, and it begins where the link says.
    let since = window.now();
    window.app.ask(Ask::Watch(a_minute(&video)));
    let first = window.wait("it plays", since, |tell| match tell {
        Tell::Playback(Playback::Playing { at_ms }) => Some(*at_ms),
        _ => None,
    });
    assert!((25_000..28_000).contains(&first), "{first}");
    window.app.ask(Ask::Control(Control::Stop));
    assert_eq!(
        phone
            .outside
            .asked_for(&format!("/watch?v={}", id.as_str())),
        2,
        "in the night, and for the link"
    );

    let id = channel(33).id;
    assert_eq!(led("https://www.youtube.com/@channel33"), Link::Channel(id));
    let Link::Playlist { title, videos } =
        led("https://www.youtube.com/playlist?list=PLinvented34")
    else {
        panic!("a playlist")
    };
    assert_eq!(title, "The best of Channel 34");
    assert!(matches!(videos, Listing::Rows { rows, .. } if rows.len() == 15));

    // One that does not come, and he tries again on its page.
    phone.outside.at("VLPLinvented35", Says::Status(503));
    let broken = led("https://www.youtube.com/playlist?list=PLinvented35");
    let trouble = |link: &Link| {
        matches!(
            link,
            Link::Playlist {
                videos: Listing::Trouble(Trouble::NotAnswering),
                ..
            }
        )
    };
    assert!(trouble(&broken));
    phone.outside.is_well();
    let title = window.ask("it comes", Ask::Show(Page::Playlist), |tell| match tell {
        Tell::Link(Link::Playlist {
            title,
            videos: Listing::Rows { .. },
        }) => Some(title.clone()),
        _ => None,
    });
    assert_eq!(title, "The best of Channel 35");
    // What stands there later comes without a link, or it would take him back from wherever he is.
    let since = window.now();
    let deed = Deed::Follow(channel(35));
    let follows = window.ask("the same again", Ask::Do(deed), |tell| match tell {
        Tell::Playlist(Listing::Rows { rows, .. }) => rows.first().map(|row| row.follows),
        _ => None,
    });
    assert!(follows);
    window.settled();
    let leads = |tell: &Tell| matches!(tell, Tell::Link(_)).then_some(());
    assert!(window.ever(since, leads).is_none());

    // What is not from YouTube opens in the browser, and nothing but an address leaves the app.
    window.app.open_link("https://example.org/page".to_owned());
    let since = window.now();
    window.app.open_link("file:///etc/passwd".to_owned());
    window.wait("a page that says so", since, |tell| {
        matches!(
            tell,
            Tell::Link(Link::Playlist {
                videos: Listing::Trouble(_),
                ..
            })
        )
        .then_some(())
    });
    window.settled();
    assert!(
        phone
            .around
            .opened
            .lock()
            .unwrap()
            .iter()
            .all(|what| what == "https://example.org/page")
    );
}

#[test]
fn d44_from_an_empty_library_to_twelve_with_one_channel_from_search() {
    let phone = Phone::new(at(23, 19));
    let window = phone.open();
    window.wait("the start", Since(0), |tell| {
        matches!(tell, Tell::Today(Today::NothingToStartFrom)).then_some(())
    });
    let search = trochlea_screens::messages::Search {
        words: "channel 40".to_owned(),
        ..Default::default()
    };
    let found = window.rows("a search", Page::Search(search))[0].clone();
    assert!(!found.follows);
    window
        .app
        .ask(Ask::Do(Deed::Follow(found.video.channel.clone())));
    window.settled();
    phone
        .clock
        .set(phone.now().timestamp() + SignedDuration::from_secs(61));
    window.app.look_at_the_clock();
    let twelve = window.day(23);
    assert_eq!(twelve.len(), 12);
    for offer in &twelve {
        let because = match &offer.pick.reason {
            Reason::NewFromFollowed => offer.pick.video.channel == found.video.channel,
            Reason::BesideFollowed { channels } => *channels == [found.video.channel.name.clone()],
            Reason::BesideWatched { .. } => false,
        };
        assert!(because, "{:?}", offer.pick.reason);
    }
    // The limit of one night, with his search in it.
    let counts = &phone.outside.counts;
    assert!(counts.others() < 150, "{counts:?}");
}

#[test]
fn d11_whom_he_follows_while_the_first_twelve_are_chosen_counts_too() {
    let phone = Phone::new(at(23, 19));
    let window = phone.open();
    window.app.ask(Ask::Do(Deed::Follow(channel(12))));
    window.settled();
    phone.outside.at("/watch?v=", Says::Hangs);
    phone
        .clock
        .set(phone.now().timestamp() + SignedDuration::from_secs(61));
    window.app.look_at_the_clock();
    let started = std::time::Instant::now();
    while phone.outside.asked_for("/watch?v=") == 0 {
        assert!(
            started.elapsed().as_secs() < 60,
            "it looks at the first pick"
        );
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    window.app.ask(Ask::Do(Deed::Follow(channel(37))));
    window.settled();
    phone.outside.is_well();
    let reasons = reasons(window.day(23));
    let both = [12, 37].map(|of| channel(of).name);
    assert!(
        both.iter().all(|name| reasons.contains(name)),
        "{reasons:?}"
    );
}

#[test]
fn d48_the_timer_is_switched_on_once_and_then_it_is_his() {
    let phone = Phone::new(at(23, 19));
    let wakes = || *phone.alarm.0.lock().unwrap();
    let window = phone.open();
    window.settled();
    assert_eq!(wakes(), Wakes::Off, "there is nothing to do at night yet");
    window.app.ask(Ask::Do(Deed::Follow(channel(12))));
    let started = std::time::Instant::now();
    while wakes() != Wakes::On || !phone.path().join("state/timer.json").is_file() {
        assert!(started.elapsed().as_secs() < 60, "it is switched on");
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    phone.close(window);
    // He switches it off, without the app. It stays off, whatever he does then.
    *phone.alarm.0.lock().unwrap() = Wakes::Off;
    let window = phone.open();
    window.app.ask(Ask::Do(Deed::Follow(channel(24))));
    window.settled();
    phone.close(window);
    assert_eq!(wakes(), Wakes::Off);
    // And back, as `trochlea night on` does it.
    let decide = |on| trochlea_app::timer::decide(&phone.folders(), &*phone.alarm, on);
    decide(true).unwrap();
    assert_eq!(wakes(), Wakes::On);
    decide(false).unwrap();
    assert_eq!(wakes(), Wakes::Off);
    *phone.alarm.0.lock().unwrap() = Wakes::Never;
    assert!(decide(true).is_err(), "a system without a timer says so");
}

/// The names of the channels that led to a page.
fn reasons(offers: Vec<Offer>) -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    for offer in offers {
        match offer.pick.reason {
            Reason::BesideFollowed { channels } => names.extend(channels),
            Reason::NewFromFollowed => drop(names.insert(offer.pick.video.channel.name)),
            Reason::BesideWatched { .. } => panic!("he watched nothing"),
        }
    }
    names
}

#[test]
fn a_new_follow_waits_for_the_next_ones() {
    let phone = Phone::new(at(23, 19));
    let window = phone.open();
    let since = window.now();
    window.app.ask(Ask::Do(Deed::Follow(channel(12))));
    window.wait("it will be chosen", since, |tell| {
        matches!(tell, Tell::Today(Today::BeingChosen)).then_some(())
    });
    window.app.ask(Ask::Do(Deed::Follow(channel(24))));
    window.settled();
    assert_eq!(
        phone.outside.asked().len(),
        0,
        "he is still choosing whom to follow"
    );
    phone
        .clock
        .set(phone.now().timestamp() + SignedDuration::from_secs(61));
    window.app.look_at_the_clock();
    // Both of them are the reason for what stands there.
    let reasons = reasons(window.day(23));
    let both = [12, 24].map(|of| channel(of).name);
    assert!(
        both.iter().all(|name| reasons.contains(name)),
        "{reasons:?}"
    );
}
