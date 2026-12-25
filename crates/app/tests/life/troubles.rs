//! Everything that can go wrong, one after the other. Each time he sees what it is, and the rest goes on.

use std::{fs, time::Duration};

use crate::common::{
    Phone, Since, Window, a_minute, at, export,
    invented::{Goes, Special, channel, special, video},
    outside::Says,
    page_of, rows_of,
};
use jiff::SignedDuration;
use serde_json::json;
use trochlea_core::{Helper, Trouble, Video, VideoId};
use trochlea_library::Library;
use trochlea_screens::messages::{
    Ask, Control, Deed, Import, Link, Listing, Notice, Outside, Page, Playback, Search, Tell, Today,
};
use trochlea_youtube::NetTrouble;

fn search(words: &str) -> Page {
    Page::Search(Search {
        words: words.to_owned(),
        ..Search::default()
    })
}

fn of_a_list(tell: &Tell) -> Option<Trouble> {
    match tell {
        Tell::Found(_, Listing::Trouble(why))
        | Tell::Channel {
            videos: Listing::Trouble(why),
            ..
        } => Some(why.clone()),
        _ => None,
    }
}

fn of_the_player(tell: &Tell) -> Option<Trouble> {
    match tell {
        Tell::Playback(Playback::Trouble(why)) => Some(why.clone()),
        _ => None,
    }
}

fn of_the_library(tell: &Tell) -> Option<Trouble> {
    match tell {
        Tell::Library(why) => Some(why.clone()),
        _ => None,
    }
}

const fn notice(tell: &Tell) -> Option<&Option<Notice>> {
    match tell {
        Tell::Today(Today::Page { notice, .. }) => Some(notice),
        _ => None,
    }
}

/// A video of the invented YouTube with something special about it.
fn one_that_is(wanted: Special) -> VideoId {
    let all = (300..400).flat_map(|of| (0..40).map(move |n| video(of, n)));
    all.into_iter()
        .find(|id| special(id.as_str()) == wanted)
        .unwrap()
}

/// What a link to a video leads to, and what the player says of it.
fn from_a_link(window: &Window, id: &VideoId) -> Trouble {
    let since = window.now();
    window
        .app
        .open_link(format!("https://youtu.be/{}", id.as_str()));
    let video = window.wait("the video", since, |tell| match tell {
        Tell::Link(Link::Video(video)) => Some(video.clone()),
        _ => None,
    });
    window.ask("why not", Ask::Watch(video), of_the_player)
}

#[test]
fn every_trouble_of_a_page_or_a_video_has_its_place() {
    let phone = Phone::new(at(23, 19));
    let window = phone.with_a_first_day();
    let outside = &phone.outside;
    let looks = |words| window.ask(words, Ask::Show(search(words)), of_a_list);

    outside.at("/v1/search", Says::Nothing(NetTrouble::Offline));
    assert_eq!(looks("without a network"), Trouble::Offline);
    let line = |wanted: Option<Notice>| move |tell: &Tell| (*notice(tell)? == wanted).then_some(());
    window.wait(
        "the line above the page",
        Since(0),
        line(Some(Notice::Offline)),
    );
    outside.is_well();
    let since = window.now();
    window.rows("the network is back", search("channel 40"));
    window.wait("the line goes", since, line(None));

    outside.at("/v1/search", Says::Status(503));
    assert_eq!(looks("a server that is down"), Trouble::NotAnswering);
    outside.is_well();
    outside.at("/v1/search", Says::BreaksOff);
    assert!(matches!(
        looks("a reader that breaks off"),
        Trouble::Changed { .. }
    ));
    outside.is_well();
    outside.at("/v1/browse", Says::Status(404));
    let nobody = Ask::Show(Page::Channel(channel(77).id));
    assert_eq!(window.ask("nobody", nobody, of_a_list), Trouble::NotFound);
    outside.is_well();
    outside.at("/v1/search", Says::Status(429));
    let Trouble::Refused { until } = looks("too many") else {
        panic!("YouTube refuses")
    };
    outside.is_well();
    assert_eq!(looks("too soon"), Trouble::Refused { until });
    phone.clock.set(until);

    let lookups = phone.lookups();
    assert_eq!(
        from_a_link(&window, &one_that_is(Special::AgeRestricted)),
        Trouble::OnlyInBrowser
    );
    let live = from_a_link(&window, &one_that_is(Special::Live));
    assert!(matches!(live, Trouble::DoesNotPlay { .. }));
    assert_eq!(phone.lookups(), lookups, "their pages said so already");

    // SponsorBlock is away: the video plays, with one small line (R4).
    outside.at("sponsor.ajay.app", Says::Status(500));
    let since = window.now();
    let video = a_minute(&window.day(23)[1].pick.video);
    window.app.ask(Ask::Watch(video));
    let missing = window.wait("one small line", since, |tell| match tell {
        Tell::Playback(Playback::Without { why, .. }) => Some(why.clone()),
        _ => None,
    });
    assert_eq!(missing, Trouble::HelperMissing(Helper::SponsorBlock));
    window.wait("it plays", since, |tell| {
        matches!(tell, Tell::Playback(Playback::Playing { .. })).then_some(())
    });

    let photo = phone.path().join("a photo.jpg");
    fs::write(&photo, "no export").unwrap();
    *phone.around.file.lock().unwrap() = Some(photo);
    let import = window.ask("the import", Ask::ChooseExport, |tell| match tell {
        Tell::Import(Import::Trouble(why)) => Some(why.clone()),
        _ => None,
    });
    assert_eq!(import, Trouble::NoExport);

    // The disk goes away under it. What he does now is not kept, and he hears that.
    fs::remove_dir_all(phone.folders().data).unwrap();
    let deed = Ask::Do(Deed::Unfollow(channel(12)));
    let not_done = window.ask("it was not saved", deed, |tell| match tell {
        Tell::NotDone(why) => Some(why.clone()),
        _ => None,
    });
    assert!(matches!(not_done, Trouble::Disk { .. }));
    window.rows("the app goes on", search("channel 41"));
}

#[test]
fn a_part_that_hangs_is_a_trouble_on_one_page() {
    let mut phone = Phone::new(at(23, 19));
    phone.patience.youtube = Duration::from_secs(20);
    let window = phone.with_a_first_day();
    phone.close(window);
    phone.patience.youtube = Duration::from_millis(500);
    let window = phone.open();
    phone.outside.at("/v1/search", Says::Hangs);
    let since = window.now();
    let why = window.ask("no answer", Ask::Show(search("channel 40")), of_a_list);
    assert_eq!(why, Trouble::NotAnswering);
    assert_eq!(window.rows("the history", Page::History).len(), 20);
    // It comes after all, and he still looks at the page.
    phone.outside.is_well();
    let rows = window.wait("a late answer", since, |tell| match tell {
        Tell::Found(..) => rows_of(tell),
        _ => None,
    });
    assert_eq!(rows.len(), 15);
}

#[test]
fn d25_a_refused_stream_waits_and_he_may_try_once() {
    let phone = Phone::new(at(23, 19));
    let window = phone.with_a_first_day();
    let refuses = json!({ "reason": "Sign in to confirm you’re not a bot" });
    phone.yt_dlp_says(&refuses);
    let video = a_minute(&window.day(23)[0].pick.video);
    let until = |why: Trouble| match why {
        Trouble::Refused { until } => until,
        other => panic!("{other:?}"),
    };
    let before = phone.lookups();
    let first = until(window.ask("YouTube refuses", Ask::Watch(video.clone()), of_the_player));
    assert_eq!(phone.lookups(), before + 1);
    // Leaving and coming back asks nobody.
    window.app.ask(Ask::Control(Control::Stop));
    window.settled();
    let again = until(window.ask("still", Ask::Watch(video), of_the_player));
    assert_eq!((again, phone.lookups()), (first, before + 1));
    // "Try once" asks once. Then it is over with that.
    let once = || until(window.ask("once", Ask::Control(Control::TryOnce), of_the_player));
    let second = once();
    assert!(second > first);
    assert_eq!(phone.lookups(), before + 2);
    assert_eq!(once(), second);
    assert_eq!(phone.lookups(), before + 2);
    // At the time that he read on the screen, the app tries by itself, and YouTube lets it through.
    phone.yt_dlp_says(&json!({}));
    let since = window.now();
    phone.clock.set(second - SignedDuration::from_secs(5));
    window.app.look_at_the_clock();
    window.settled();
    assert_eq!(phone.lookups(), before + 2, "not before the time");
    phone.clock.set(second + SignedDuration::from_secs(5));
    window.app.look_at_the_clock();
    window.wait("it plays", since, |tell| {
        matches!(tell, Tell::Playback(Playback::Playing { .. })).then_some(())
    });
    assert_eq!(phone.lookups(), before + 3);
}

/// Opens a link, and waits for the page of a playlist that it leads to.
fn a_playlist_opens(window: &Window, link: &str) {
    let since = window.now();
    window.app.open_link(link.to_owned());
    window.wait(link, since, |tell| match tell {
        Tell::Link(Link::Playlist { videos, .. }) => (*videos != Listing::Looking).then_some(()),
        _ => None,
    });
}

#[test]
fn d25_a_refused_video_never_begins_to_play_behind_another_page() {
    type Goes = fn(&Phone, &Window, &Video);
    let ways: [(&str, Goes); 4] = [
        ("another page", |_, window, _| {
            window.rows("New", Page::New);
        }),
        ("the browser", |phone, window, video| {
            let id = video.id.clone();
            window.app.ask(Ask::Open(Outside::Video(id)));
            window.settled();
            let address = format!("https://www.youtube.com/watch?v={}", video.id.as_str());
            assert_eq!(*phone.around.opened.lock().unwrap(), [address]);
        }),
        ("a playlist", |_, window, _| {
            a_playlist_opens(window, "https://www.youtube.com/playlist?list=PLinvented34");
        }),
        ("a link that leads nowhere", |_, window, _| {
            a_playlist_opens(window, "file:///etc/passwd");
        }),
    ];
    for (way, goes) in ways {
        let phone = Phone::new(at(23, 19));
        let window = phone.with_a_first_day();
        phone.yt_dlp_says(&json!({ "reason": "Sign in to confirm you’re not a bot" }));
        let video = a_minute(&window.day(23)[0].pick.video);
        let why = window.ask("refused", Ask::Watch(video.clone()), of_the_player);
        let Trouble::Refused { until } = why else {
            panic!("{why:?}")
        };
        goes(&phone, &window, &video);
        // The time is over, and the app gets the video ready by itself.
        phone.yt_dlp_says(&json!({}));
        let since = window.now();
        phone.clock.set(until + SignedDuration::from_secs(5));
        window.app.look_at_the_clock();
        let first = window.wait(way, since, |tell| match tell {
            Tell::Playback(Playback::Paused { .. }) => Some("waits"),
            Tell::Playback(Playback::Playing { .. }) => Some("plays"),
            _ => None,
        });
        assert_eq!(first, "waits", "he went on to {way}");
        window.ask("he comes back", Ask::Control(Control::Play), |tell| {
            matches!(tell, Tell::Playback(Playback::Playing { .. })).then_some(())
        });
    }
}

#[test]
fn a_desktop_without_a_file_chooser_is_no_trouble_with_the_disk() {
    let phone = Phone::new(at(23, 19));
    *phone.around.has_no_chooser.lock().unwrap() = true;
    let window = phone.open();
    window.ask("he reads it", Ask::ChooseExport, |tell| {
        matches!(tell, Tell::Import(Import::NoChooser)).then_some(())
    });
}

#[test]
fn d25_a_yt_dlp_that_finds_nothing_is_looked_after() {
    let phone = Phone::new(at(23, 19));
    let window = phone.with_a_first_day();
    let error = "ERROR: [youtube] Unable to extract something";
    phone.yt_dlp_says(&json!({ "error": error }));
    let video = a_minute(&window.day(23)[0].pick.video);
    let why = window.ask("nothing is found", Ask::Watch(video), of_the_player);
    assert!(matches!(why, Trouble::Changed { .. }), "{why:?}");
    window.settled();
    // There is no newer one, so nothing changes. An hour later something does.
    phone.yt_dlp_says(&json!({}));
    let since = window.now();
    phone
        .clock
        .set(phone.now().timestamp() + SignedDuration::from_mins(61));
    window.app.look_at_the_clock();
    window.wait("it plays", since, |tell| {
        matches!(tell, Tell::Playback(Playback::Playing { .. })).then_some(())
    });
}

#[test]
fn a_first_night_that_is_refused_goes_on_when_the_time_is_over() {
    let phone = Phone::new(at(23, 19));
    phone.outside.goes(Goes::RefusedAfter(0));
    *phone.around.file.lock().unwrap() = Some(export(&phone));
    let window = phone.open();
    let until = window.ask("no page", Ask::ChooseExport, |tell| match tell {
        Tell::Today(Today::Trouble(Trouble::Refused { until })) => Some(*until),
        _ => None,
    });
    phone.outside.goes(Goes::Well);
    phone.outside.is_well();
    phone.clock.set(until + SignedDuration::from_secs(60));
    window.app.look_at_the_clock();
    assert_eq!(window.day(23).len(), 12);
}

#[test]
fn d48_without_a_network_yesterdays_page_stays_until_it_is_back() {
    let phone = Phone::new(at(23, 19));
    let window = phone.with_a_first_day();
    phone.close(window);
    phone.clock.set(at(24, 7));
    phone
        .outside
        .at("youtube.com", Says::Nothing(NetTrouble::Offline));
    let window = phone.open();
    window.wait("yesterday's page and a line", Since(0), |tell| {
        let offline = *notice(tell)? == Some(Notice::Offline);
        (offline && page_of(tell, 23).is_some()).then_some(())
    });
    phone.outside.is_well();
    let since = window.now();
    window.rows("the network is back", search("channel 40"));
    window.wait("the work goes on", since, |tell| {
        (*notice(tell)? == Some(Notice::NextIsReady)).then_some(())
    });
}

#[test]
fn a_library_that_does_not_open_says_why() {
    let phone = Phone::new(at(23, 19));
    let window = phone.with_a_first_day();
    phone.close(window);
    let data = phone.folders().data;

    // Somebody has it who does not answer.
    let (held, _) = Library::open(&data, at(23, 20)).unwrap();
    let window = phone.open();
    // First he sees the page. This clock stands still, so somebody has to move it.
    let page = |tell: &Tell| page_of(tell, 23);
    while window.ever(Since(0), page).is_none() {
        assert_eq!(window.ever(Since(0), of_the_library), None);
        phone
            .clock
            .set(phone.now().timestamp() + SignedDuration::from_secs(1));
        window.app.look_at_the_clock();
        std::thread::sleep(Duration::from_millis(20));
    }
    assert_eq!(
        window.wait("in use", Since(0), of_the_library),
        Trouble::LibraryInUse
    );
    drop((held, window));

    // One file is damaged: the copy takes its place, and he hears it. Also when the night found it.
    fs::write(data.join("library.db"), "damaged").unwrap();
    phone.clock.set(at(24, 5));
    *phone.cable.0.lock().unwrap() = true;
    let done = trochlea_app::night::alone(&phone.world(), || ());
    assert_eq!(done, trochlea_app::night::Alone::Done);
    for restored in [true, false] {
        let window = phone.open();
        window.settled();
        let line = window.last(|tell| notice(tell).cloned()).unwrap();
        assert_eq!(
            matches!(line, Some(Notice::Restored { .. })),
            restored,
            "{line:?}"
        );
        phone.close(window);
    }

    // All of them are.
    for name in ["library.db", "library-copy.db", "library-day.db"] {
        fs::write(data.join(name), "damaged").unwrap();
    }
    let window = phone.open();
    assert_eq!(
        window.wait("damaged", Since(0), of_the_library),
        Trouble::LibraryDamaged
    );
    let folder = window.ask("a new beginning", Ask::BeginAgain, |tell| match tell {
        Tell::BeganAgain { folder } => folder.clone(),
        _ => None,
    });
    assert!(folder.join("library.db").is_file());
    window.app.ask(Ask::Open(
        trochlea_screens::messages::Outside::LibraryFolder,
    ));
    assert_eq!(window.rows("an empty history", Page::History).len(), 0);
    window.settled();
    assert_eq!(
        *phone.around.opened.lock().unwrap(),
        [folder.display().to_string()]
    );
}
