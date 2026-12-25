//! D31: what he deletes is gone from every file of the app, whatever the app does just then.

use crate::common::{
    Phone, Since, Window, a_minute, at, ids, outside::Says, rows_of, watched_before,
};
use trochlea_core::{DailySet, Reason, VideoId};
use trochlea_library::Library;
use trochlea_screens::messages::{Ask, Control, Deed, Notice, Page, Playback, Search, Tell, Today};

/// The videos of his history that the reasons of the page name.
fn named(phone: &Phone) -> Vec<VideoId> {
    let set = std::fs::read(phone.path().join("state/today.json")).unwrap();
    let set: DailySet = serde_json::from_slice(&set).unwrap();
    let picks = set.twelve.into_iter().chain(set.more);
    let reasons = picks.filter_map(|pick| match pick.reason {
        Reason::BesideWatched { videos } => Some(videos),
        _ => None,
    });
    reasons.flatten().map(|video| video.id).collect()
}

fn forget(window: &Window, id: &VideoId) {
    window.app.ask(Ask::Forget(id.clone()));
    window.settled();
    let gone = window.last(|tell| match tell {
        Tell::NotDone(why) => Some(why.clone()),
        _ => None,
    });
    assert_eq!(gone, None);
}

/// Something from a search. No page of the app offers it.
fn from_a_search(window: &Window, channel: usize) -> trochlea_core::Video {
    let search = Page::Search(Search {
        words: format!("channel {channel}"),
        ..Search::default()
    });
    window.rows("a search", search)[3].video.clone()
}

#[test]
fn d31_a_video_from_the_export_leaves_the_reasons_of_the_page() {
    let phone = Phone::new(at(23, 19));
    let window = phone.with_a_first_day();
    let before = window.day(23);
    let id = named(&phone)
        .into_iter()
        .next()
        .expect("the page names some");
    assert!(watched_before().any(|watched| watched == id));
    assert!(!phone.traces(&[id.as_str()]).is_empty());
    forget(&window, &id);
    assert_eq!(phone.traces(&[id.as_str()]), Vec::<String>::new());
    let after = window
        .last(|tell| crate::common::page_of(tell, 23))
        .unwrap();
    assert_eq!(
        ids(&after),
        ids(&before),
        "the page stays the same all day (D11)"
    );
    // The next start has nothing of it either.
    phone.close(window);
    let window = phone.open();
    window.day(23);
    window.settled();
    assert_eq!(phone.traces(&[id.as_str()]), Vec::<String>::new());
}

#[test]
fn d31_what_he_watched_here_is_gone_with_its_pictures() {
    let phone = Phone::new(at(23, 19));
    *phone.outside.pictures.lock().unwrap() = true;
    let window = phone.with_a_first_day();
    let (whole, half) = (from_a_search(&window, 40), from_a_search(&window, 41));
    window.watch_to(&a_minute(&whole), 55_000);
    window.watch_to(&a_minute(&half), 20_000);
    for video in [&whole, &half] {
        let since = window.now();
        window.app.ask(Ask::Picture(video.id.clone()));
        window.wait("its picture", since, |tell| {
            matches!(tell, Tell::Picture(id, _) if *id == video.id).then_some(())
        });
        assert!(
            phone
                .path()
                .join("cache/pictures")
                .join(video.id.as_str())
                .is_dir()
        );
    }
    let before = window.rows("the history", Page::History);
    assert_eq!(before[0].video.id, half.id);
    for video in [&half, &whole] {
        forget(&window, &video.id);
        assert_eq!(phone.traces(&[video.id.as_str()]), Vec::<String>::new());
    }
    let after = window.last(|tell| match tell {
        Tell::History(_) => rows_of(tell),
        _ => None,
    });
    assert_eq!(after.unwrap().len(), 20, "the page is full again");
}

#[test]
fn d31_a_pick_stays_an_offer_and_says_nothing_about_him() {
    let phone = Phone::new(at(23, 19));
    *phone.outside.pictures.lock().unwrap() = true;
    let window = phone.with_a_first_day();
    let pick = window.day(23)[0].pick.video.clone();
    window.watch_to(&a_minute(&pick), 55_000);
    forget(&window, &pick.id);
    // Its page and its picture are there as before he watched it, and nothing else is.
    let traces = phone.traces(&[pick.id.as_str()]);
    let allowed = |trace: &String| {
        trace.contains("state/today.json")
            || trace.contains("state/new.json")
            || trace.contains("cache/pictures")
    };
    assert!(traces.iter().all(allowed), "{traces:?}");
    let offer = window
        .last(|tell| crate::common::page_of(tell, 23))
        .unwrap()
        .remove(0);
    assert_eq!(offer.state, trochlea_screens::messages::Offered::Waiting);
    let rows = window.rows("the history", Page::History);
    assert!(rows.iter().all(|row| row.video.id != pick.id));
}

#[test]
fn d31_a_video_that_plays_ends_and_saves_nothing() {
    let phone = Phone::new(at(23, 19));
    let window = phone.with_a_first_day();
    let video = a_minute(&from_a_search(&window, 40));
    window.watch_to(&video, 20_000);
    let since = window.now();
    window.app.ask(Ask::Watch(video.clone()));
    window.wait("it plays", since, |tell| {
        matches!(tell, Tell::Playback(Playback::Playing { at_ms: 21_000.. })).then_some(())
    });
    forget(&window, &video.id);
    // Whatever he still presses there.
    window.app.ask(Ask::Control(Control::Pause));
    window.app.ask(Ask::Control(Control::Stop));
    window.settled();
    assert_eq!(phone.traces(&[video.id.as_str()]), Vec::<String>::new());
    window.app.close();
    assert_eq!(phone.traces(&[video.id.as_str()]), Vec::<String>::new());
}

#[test]
fn d31_no_undo_writes_it_down_again_and_new_does_not_bring_it_back() {
    let phone = Phone::new(at(23, 19));
    let window = phone.with_a_first_day();
    let new = window.rows("New", Page::New);
    let (put_away, watched) = (new[0].video.clone(), new[1].video.clone());
    let deed = Deed::PutAway(put_away.id.clone());
    window.app.ask(Ask::Do(deed.clone()));
    window.watch_to(&a_minute(&watched), 55_000);
    for id in [&put_away.id, &watched.id] {
        forget(&window, id);
    }
    window.app.ask(Ask::Undo(deed));
    let rows = window.rows("New", Page::New);
    assert!(
        rows.iter()
            .all(|row| row.video.id != put_away.id && row.video.id != watched.id)
    );
    phone.close(window);
    let (library, _) = Library::open(&phone.folders().data, at(23, 21)).unwrap();
    assert!(!library.is_swiped(&put_away.id).unwrap());
    assert_eq!(library.seen(&watched.id).unwrap(), None);
}

#[test]
fn d31_a_night_that_runs_forgets_it_too() {
    let phone = Phone::new(at(23, 19));
    let window = phone.with_a_first_day();
    let lately = from_a_search(&window, 60);
    window.watch_to(&a_minute(&lately), 55_000);
    phone.close(window);

    // The next morning. The night has asked what stands beside that video, and then YouTube hangs.
    phone.clock.set(at(24, 7));
    phone.outside.at("/watch?v=", Says::Hangs);
    let window = phone.open();
    let night = phone.path().join("state/night");
    let started = std::time::Instant::now();
    while !phone
        .traces(&[lately.id.as_str()])
        .iter()
        .any(|trace| trace.contains("state/night"))
    {
        assert!(
            started.elapsed().as_secs() < 60,
            "the night asks about it: {night:?}"
        );
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    forget(&window, &lately.id);
    assert_eq!(phone.traces(&[lately.id.as_str()]), Vec::<String>::new());
    phone.outside.is_well();
    window.wait("the new page", Since(0), |tell| match tell {
        Tell::Today(Today::Page { notice, .. }) => {
            (*notice == Some(Notice::NextIsReady)).then_some(())
        }
        _ => None,
    });
    window.settled();
    assert_eq!(phone.traces(&[lately.id.as_str()]), Vec::<String>::new());
    assert!(!named(&phone).contains(&lately.id));
}

#[test]
fn what_he_only_looked_at_leaves_no_picture_behind() {
    let phone = Phone::new(at(23, 19));
    *phone.outside.pictures.lock().unwrap() = true;
    let window = phone.with_a_first_day();
    let looked_at = from_a_search(&window, 40).id;
    let since = window.now();
    window.app.ask(Ask::Picture(looked_at.clone()));
    window.wait("its picture", since, |tell| {
        matches!(tell, Tell::Picture(id, _) if *id == looked_at).then_some(())
    });
    phone.close(window);
    let window = phone.open();
    let started = std::time::Instant::now();
    while !phone.traces(&[looked_at.as_str()]).is_empty() {
        assert!(
            started.elapsed().as_secs() < 60,
            "{:?}",
            phone.traces(&[looked_at.as_str()])
        );
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    assert!(window.day(23).iter().all(|offer| offer.picture.is_some()));
}
