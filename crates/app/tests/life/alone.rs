//! The night's work as a program of its own, and he opens the app while it runs.

use std::{
    env,
    path::PathBuf,
    process::{Child, Command, Stdio},
    thread,
    time::{Duration, Instant},
};

use crate::common::{Phone, Since, at, outside::Says, page_of};
use trochlea_app::{
    Outer,
    door::{Knock, Who, knock},
    night::{Alone, alone},
};
use trochlea_screens::messages::{Notice, Tell, Today};

const PHONE: &str = "TROCHLEA_TEST_PHONE";

/// Not a test. The one below starts it: a night that hangs at the first page of a video, and gives way when somebody
/// knocks.
#[test]
#[ignore = "started by the other test"]
fn a_night_of_its_own() {
    let folder = PathBuf::from(env::var_os(PHONE).unwrap());
    let phone = Phone::found(&folder, at(24, 4));
    *phone.cable.0.lock().unwrap() = true;
    phone.outside.at("/watch?v=", Says::Hangs);
    let _ = alone(&phone.world(), || std::process::exit(0));
}

fn start(phone: &Phone) -> Child {
    let mut night = Command::new(env::current_exe().unwrap());
    night.args([
        "--exact",
        "alone::a_night_of_its_own",
        "--ignored",
        "--nocapture",
    ]);
    night.env(PHONE, phone.path()).stdout(Stdio::null());
    night.spawn().unwrap()
}

fn until(what: &str, is_so: impl Fn() -> bool) {
    let started = Instant::now();
    while !is_so() {
        assert!(started.elapsed() < Duration::from_secs(60), "never: {what}");
        thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn the_app_opens_at_once_while_the_nights_work_runs_and_goes_on_with_it() {
    let phone = Phone::new(at(23, 19));
    let window = phone.with_a_first_day();
    phone.close(window);
    let mut night = start(&phone);
    // It has the library, and it is in the middle of its work: it asked everything except the pages of the picks.
    let answers = phone.path().join("state/night/picks.jsonl");
    let asked_so_far = || {
        let lines = std::fs::read_to_string(&answers).unwrap_or_default();
        lines
            .lines()
            .filter(|line| line.contains("\"beside "))
            .count()
    };
    until("the night works", || {
        let before = asked_so_far();
        thread::sleep(Duration::from_millis(1000));
        before > 20 && before == asked_so_far()
    });
    assert_eq!(knock(&phone.folders(), &Knock::ItIsTime), Some(Who::Night));

    phone.clock.set(at(24, 5));
    let asked = phone.outside.asked().len();
    let started = Instant::now();
    let window = phone.open();
    window.wait("yesterday's page", Since(0), |tell| page_of(tell, 23));
    let first = started.elapsed();
    window.settled();
    let library = started.elapsed();
    assert!(night.wait().unwrap().success(), "it gave way");
    println!("the first page after {first:?}, the library after {library:?}");
    assert!(library < Duration::from_secs(5), "{library:?}");
    window.wait("the new page", Since(0), |tell| match tell {
        Tell::Today(Today::Page { notice, .. }) => {
            (*notice == Some(Notice::NextIsReady)).then_some(())
        }
        _ => None,
    });
    // It went on where the other one stopped: the feeds and what stands beside his videos are not asked for again.
    let more = phone.outside.asked().split_off(asked);
    let again = more
        .iter()
        .filter(|url| url.contains("feeds/videos.xml") || url.contains("/v1/next"));
    assert_eq!(again.count(), 0, "{more:?}");
    let in_use = window.ever(Since(0), |tell| {
        matches!(tell, Tell::Library(_)).then_some(())
    });
    assert_eq!(in_use, None, "nobody ever reads that the library is in use");
}

#[test]
fn d46_a_second_start_brings_the_first_window_to_the_front() {
    let phone = Phone::new(at(23, 19));
    let window = phone.with_a_first_day();
    let id = window.day(23)[0].pick.video.id.clone();
    let front = Knock::Front {
        link: Some(format!("https://youtu.be/{}", id.as_str())),
        token: Some("invented".to_owned()),
    };
    let since = window.now();
    assert_eq!(knock(&phone.folders(), &front), Some(Who::Window));
    window.wait("the video", since, |tell| match tell {
        Tell::Link(trochlea_screens::messages::Link::Video(video)) => {
            (video.id == id).then_some(())
        }
        _ => None,
    });
    let token = Some("invented".to_owned());
    assert_eq!(*window.outer.lock().unwrap(), [Outer::Front { token }]);
    // Two starts at the same moment: the later one finds the first one when it wants the library.
    let second = phone.open();
    until("the second one hears of the first", || {
        second.outer.lock().unwrap().contains(&Outer::OtherWindow)
    });
    // The timer of the night finds the window, and leaves the work to it.
    phone.clock.set(at(24, 5));
    *phone.cable.0.lock().unwrap() = true;
    assert_eq!(alone(&phone.world(), || ()), Alone::AppIsOpen);
    window.wait("the new page", Since(0), |tell| match tell {
        Tell::Today(Today::Page { notice, .. }) => {
            (*notice == Some(Notice::NextIsReady)).then_some(())
        }
        _ => None,
    });
}
