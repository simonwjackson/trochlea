//! Measures the library with a large invented export.
//!
//! ```text
//! cargo run --release -p trochlea-library --example speed -- [ENTRIES] [FOLDER]
//! ```
//!
//! The folder decides which disk is measured. Without one it is the temporary folder, which is
//! memory on many systems, and then a save costs nothing.

#![allow(clippy::unwrap_used)]

use std::{
    env,
    fmt::Write as _,
    fs::{self, File},
    io::Write as _,
    path::Path,
    time::{Duration, Instant},
};

use jiff::{Timestamp, ToSpan};
use trochlea_core::{Channel, ChannelId, Video, VideoId};
use trochlea_library::Library;
use zip::{ZipWriter, write::SimpleFileOptions};

/// How many channels the invented history has.
const CHANNELS: u32 = 3000;

fn now() -> Timestamp {
    "2026-12-24T04:00:00Z".parse().unwrap()
}

fn channel(number: u32) -> Channel {
    let number = number % CHANNELS;
    Channel {
        id: ChannelId::new(format!("UCinvented{number:014}")).unwrap(),
        name: format!("Invented channel {number}"),
    }
}

fn video(number: u32) -> Video {
    // Spread over the whole file, as real ids are.
    let mixed = number.wrapping_mul(2_654_435_761);
    Video {
        id: VideoId::new(format!("{mixed:08x}inv")).unwrap(),
        title: format!("{mixed} invented films of an ordinary length, part {number}"),
        channel: channel(number),
        seconds: Some(1000),
        published: None,
        was_live: false,
    }
}

fn json(entries: u32) -> String {
    let mut text = String::from("[");
    for number in 0..entries {
        let video = video(number);
        let comma = if number == 0 { "" } else { "," };
        write!(
            text,
            r#"{comma}{{"header":"YouTube","title":"Watched {}","titleUrl":"https://www.youtube.com/watch?v\u003d{}","subtitles":[{{"name":"{}","url":"https://www.youtube.com/channel/{}"}}],"time":"{}","products":["YouTube"],"activityControls":["YouTube watch history"]}}"#,
            video.title,
            video.id.as_str(),
            video.channel.name,
            video.channel.id.as_str(),
            now().checked_sub(i64::from(number).minutes()).unwrap(),
        )
        .unwrap();
    }
    text + "]"
}

fn html(entries: u32) -> String {
    let mut text = String::from("<html><body>");
    for number in 0..entries {
        let video = video(number);
        write!(
            text,
            r#"<div class="outer-cell mdl-cell mdl-cell--12-col mdl-shadow--2dp"><div class="mdl-grid"><div class="header-cell mdl-cell mdl-cell--12-col"><p class="mdl-typography--title">YouTube<br></p></div><div class="content-cell mdl-cell mdl-cell--6-col mdl-typography--body-1">Watched <a href="https://www.youtube.com/watch?v={}">{}</a><br><a href="https://www.youtube.com/channel/{}">{}</a><br>Dec 20, 2026, 12:00:11 PM MST</div><div class="content-cell mdl-cell mdl-cell--12-col mdl-typography--caption"><b>Products:</b><br>&emsp;YouTube<br></div></div></div>"#,
            video.id.as_str(),
            video.title,
            video.channel.id.as_str(),
            video.channel.name,
        )
        .unwrap();
    }
    text + "</body></html>"
}

fn show(what: &str, mut times: Vec<Duration>) {
    times.sort();
    let (middle, longest) = (times[times.len() / 2], times[times.len() - 1]);
    println!(
        "{what:<44} {middle:>10.2?} {longest:>10.2?} {:>6}",
        times.len()
    );
}

fn timed(times: u32, mut work: impl FnMut(u32)) -> Vec<Duration> {
    (0..times)
        .map(|number| {
            let start = Instant::now();
            work(number);
            start.elapsed()
        })
        .collect()
}

fn imports(entries: u32, folder: &Path) {
    let export = folder.join("export");
    fs::create_dir_all(&export).unwrap();
    let (json, html) = (json(entries), html(entries));
    fs::write(export.join("history.json"), &json).unwrap();
    fs::write(export.join("history.html"), &html).unwrap();
    let mut zip = ZipWriter::new(File::create(export.join("export.zip")).unwrap());
    let options = SimpleFileOptions::default();
    zip.start_file("Takeout/watch-history.json", options)
        .unwrap();
    zip.write_all(json.as_bytes()).unwrap();
    zip.finish().unwrap();
    let megabytes = |text: &str| text.len() / 1_000_000;
    println!(
        "JSON {} MB, HTML {} MB\n",
        megabytes(&json),
        megabytes(&html)
    );
    println!(
        "{:<44} {:>10} {:>10} {:>6}",
        "", "median", "longest", "times"
    );

    for name in ["history.json", "history.html", "export.zip"] {
        let times = timed(3, |time| {
            let place = folder.join(format!("{name}-{time}"));
            let (library, _) = Library::open(&place, now()).unwrap();
            let imported = library.import(&export.join(name), now()).unwrap();
            assert_eq!(imported.watched, entries);
        });
        show(&format!("import {name} into a new library"), times);
    }
}

fn main() {
    let mut arguments = env::args().skip(1);
    let entries = arguments
        .next()
        .map_or(50_000, |entries| entries.parse().unwrap());
    let scratch = match arguments.next() {
        Some(folder) => tempfile::tempdir_in(folder),
        None => tempfile::tempdir(),
    };
    let scratch = scratch.unwrap();
    println!("{entries} entries of {CHANNELS} channels");
    imports(entries, scratch.path());

    let place = scratch.path().join("history.json-0");
    let (library, _) = Library::open(&place, now()).unwrap();
    let again = scratch.path().join("export/history.json");
    show(
        "the same import again",
        timed(3, |_| {
            library.import(&again, now()).unwrap();
        }),
    );
    drop(library);

    show(
        "open",
        timed(20, |_| drop(Library::open(&place, now()).unwrap())),
    );
    let unlike = timed(10, |_| {
        fs::remove_file(place.join("library-copy.db")).unwrap();
        drop(Library::open(&place, now()).unwrap());
    });
    show("open after a kill, every row looked at", unlike);
    let damaged = timed(10, |_| {
        fs::write(place.join("library.db"), "damaged").unwrap();
        assert!(Library::open(&place, now()).unwrap().1.is_some());
    });
    show("open with a damaged file", damaged);

    let (library, _) = Library::open(&place, now()).unwrap();
    let asked = timed(5000, |number| {
        library.is_watched(&video(number * 9).id).unwrap();
    });
    show("is_watched", asked);
    show(
        "history, first page",
        timed(100, |_| drop(library.history(0).unwrap())),
    );
    let last = entries / 20 - 1;
    show(
        "history, last page",
        timed(20, |_| drop(library.history(last).unwrap())),
    );
    show(
        "seeds, all of them",
        timed(10, |_| drop(library.seeds(u32::MAX).unwrap())),
    );
    let played = timed(100, |number| {
        library.played_to(&video(number), 500, now()).unwrap()
    });
    show("played_to", played);
    let swiped = timed(50, |number| {
        drop(library.swipe_away(&video(number).id).unwrap())
    });
    show("swipe_away", swiped);
    show(
        "forget",
        timed(50, |number| library.forget(&video(number).id).unwrap()),
    );
    let size = fs::metadata(place.join("library.db")).unwrap().len();
    println!(
        "\nlibrary.db has {:.1} MB, and there are three of them",
        size as f64 / 1e6
    );
}
