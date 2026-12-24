//! D20, D53, D57: the import of a YouTube export.

#![allow(clippy::unwrap_used)]

mod common;

use std::{
    fmt::Write as _,
    fs::{self, File},
    io::Write as _,
    path::{Path, PathBuf},
};

use common::{answers, at, channel, id, quiet, tempdir, video};
use tempfile::TempDir;
use trochlea_core::{ChannelId, Trouble, VideoId};
use trochlea_library::{How, Imported, LeftOut, Library, Seen};
use zip::{ZipWriter, write::SimpleFileOptions};

fn material(path: &str) -> PathBuf {
    let export = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/material/export");
    Path::new(export).join(path)
}

const HISTORY: &str = "Takeout/YouTube and YouTube Music/history";
const CHANNELS: &str = "Takeout/YouTube and YouTube Music/subscriptions/subscriptions.csv";

fn library() -> (TempDir, Library) {
    let folder = tempdir().unwrap();
    let library = quiet(folder.path());
    (folder, library)
}

fn all_seen(library: &Library) -> Vec<Seen> {
    let mut all = Vec::new();
    for page in 0.. {
        let page = library.history(page).unwrap();
        all.extend(page.items);
        if !page.more {
            break;
        }
    }
    all
}

/// A folder with one file of this text in it.
fn holding(name: &str, text: &str) -> TempDir {
    let folder = tempdir().unwrap();
    fs::write(folder.path().join(name), text).unwrap();
    folder
}

fn entry(number: u32, time: &str) -> String {
    let (video, by) = (video(number), channel(number % 7));
    format!(
        r#"{{"header":"YouTube","title":"Watched {}","titleUrl":"https://www.youtube.com/watch?v\u003d{}","subtitles":[{{"name":"{}","url":"https://www.youtube.com/channel/{}"}}],"time":"{time}","products":["YouTube"]}}"#,
        video.title,
        video.id.as_str(),
        by.name,
        by.id.as_str(),
    )
}

/// Packs a folder the way Google does, one file after the other.
fn pack(folder: &Path, zip: &Path) {
    fn add(from: &Path, name: &str, zip: &mut ZipWriter<File>) {
        for file in fs::read_dir(from).unwrap() {
            let file = file.unwrap();
            let name = format!("{name}{}", file.file_name().to_str().unwrap());
            if file.path().is_dir() {
                add(&file.path(), &format!("{name}/"), zip);
            } else {
                zip.start_file(name, SimpleFileOptions::default()).unwrap();
                zip.write_all(&fs::read(file.path()).unwrap()).unwrap();
            }
        }
    }
    let mut zip = ZipWriter::new(File::create(zip).unwrap());
    add(folder, "", &mut zip);
    zip.finish().unwrap();
}

#[test]
fn d57_the_history_as_json() {
    let (_folder, library) = library();
    let file = material(HISTORY).join("watch-history.json");
    let imported = library.import(&file, at(0)).unwrap();
    let left_out = LeftOut {
        removed: 1,
        ads: 1,
        music: 1,
        other: 1,
        ..LeftOut::default()
    };
    assert_eq!(
        imported,
        Imported {
            channels: 0,
            watched: 6,
            left_out
        }
    );
    assert_eq!(left_out.total(), 4);
    let seen = all_seen(&library);
    assert_eq!(seen[0].title, "How a harbor clock keeps time in salt air");
    assert_eq!(seen[0].channel.as_ref().unwrap().name, "Harbor Clockworks");
    assert_eq!(
        seen[0].at,
        Some("2026-12-20T19:00:11.482Z".parse().unwrap())
    );
    assert_eq!(seen[0].how, How::InExport);
    assert_eq!(seen[5].title, "Four hundred threads before breakfast");
}

#[test]
fn d57_the_history_as_html_has_the_same_videos_in_the_same_order() {
    let ((_one, json), (_other, html)) = (library(), library());
    let folder = material(HISTORY);
    json.import(&folder.join("watch-history.json"), at(0))
        .unwrap();
    let imported = html
        .import(&folder.join("watch-history.html"), at(0))
        .unwrap();
    assert_eq!((imported.watched, imported.left_out.total()), (6, 2));
    let without_times: Vec<_> = all_seen(&json)
        .into_iter()
        .map(|seen| Seen { at: None, ..seen })
        .collect();
    assert_eq!(all_seen(&html), without_times);
}

#[test]
fn d20_the_folder_brings_channels_and_history() {
    let (_folder, library) = library();
    let imported = library.import(&material("Takeout"), at(3)).unwrap();
    assert_eq!((imported.channels, imported.watched), (7, 6));
    let followed = library.followed().unwrap();
    assert_eq!(followed[0].channel.name, "Bread, Butter \"and\" Bridges");
    assert!(followed.iter().all(|followed| followed.since == at(3)));
}

#[test]
fn a_zip_gives_the_same_as_the_unpacked_folder() {
    let ((_one, folder), (_other, zipped)) = (library(), library());
    let chosen = tempdir().unwrap();
    let zip = chosen.path().join("takeout-20261224.zip");
    let export = tempdir().unwrap();
    let inside = export.path().join(HISTORY);
    fs::create_dir_all(&inside).unwrap();
    fs::copy(
        material(HISTORY).join("watch-history.json"),
        inside.join("a.json"),
    )
    .unwrap();
    fs::create_dir_all(export.path().join(CHANNELS).parent().unwrap()).unwrap();
    fs::copy(material(CHANNELS), export.path().join(CHANNELS)).unwrap();
    // His own videos are in there too, and nobody unpacks them.
    fs::write(inside.join("holiday.mp4"), vec![7; 100_000]).unwrap();
    pack(export.path(), &zip);

    let one = folder.import(export.path(), at(0)).unwrap();
    let other = zipped.import(&zip, at(0)).unwrap();
    assert_eq!((one, one.channels, one.watched), (other, 7, 6));
    assert_eq!(answers(&folder, 3), answers(&zipped, 3));
}

#[test]
fn an_export_in_several_zips_is_a_folder_with_zips() {
    let chosen = tempdir().unwrap();
    pack(&material(HISTORY), &chosen.path().join("takeout-001.zip"));
    let csv = material(CHANNELS);
    pack(
        csv.parent().unwrap(),
        &chosen.path().join("takeout-002.zip"),
    );
    let (_folder, library) = library();
    let imported = library.import(chosen.path(), at(0)).unwrap();
    assert_eq!((imported.channels, imported.watched), (7, 6));
}

#[test]
fn another_language_has_other_names_and_words() {
    let (_folder, library) = library();
    let imported = library.import(&material("other-language"), at(0)).unwrap();
    assert_eq!((imported.channels, imported.watched), (3, 2));
    let titles: Vec<_> = all_seen(&library)
        .into_iter()
        .map(|seen| seen.title)
        .collect();
    assert_eq!(
        titles,
        [
            "How a harbor clock keeps time in salt air",
            "Firing 200 bowls with one load of wood"
        ]
    );
}

#[test]
fn d53_an_imported_video_counts_as_watched_and_comes_back_after_a_restart() {
    let (folder, library) = library();
    library.import(&material("Takeout"), at(0)).unwrap();
    drop(library);
    let library = quiet(folder.path());
    let video = VideoId::new("inv0003rail").unwrap();
    assert!(library.is_watched(&video).unwrap());
    assert_eq!(library.place(&video).unwrap(), None);
}

#[test]
fn d53_an_export_gives_a_channel_no_more_than_one_place_among_the_seeds() {
    let lines: Vec<_> = (0..70)
        .map(|number| entry(number, &format!("2026-11-01T10:{:02}:00Z", number % 60)))
        .collect();
    let export = holding("watch.json", &format!("[{}]", lines.join(",")));
    let (_folder, library) = library();
    assert_eq!(library.import(export.path(), at(0)).unwrap().watched, 70);
    let seeds = library.seeds(1000).unwrap();
    assert_eq!(seeds.len(), 7);
    // The latest one of the channel, and the latest channel first.
    assert_eq!(seeds[0].id, id(59));

    // What he watches here counts each time.
    library.played_to(&video(100), 900, at(1)).unwrap();
    library.played_to(&video(107), 900, at(2)).unwrap();
    let seeds = library.seeds(1000).unwrap();
    assert_eq!(
        (seeds.len(), &seeds[0].id, &seeds[1].id),
        (9, &id(107), &id(100))
    );
}

#[test]
fn a_video_without_a_channel_is_watched_and_no_seed() {
    let export = holding(
        "watch.json",
        r#"[{"header":"YouTube","title":"Watched https://www.youtube.com/watch?v=inv00000001",
            "titleUrl":"https://www.youtube.com/watch?v=inv00000001","time":"2026-01-01T00:00:00Z"}]"#,
    );
    let (_folder, library) = library();
    library.import(export.path(), at(0)).unwrap();
    assert!(library.is_watched(&id(1)).unwrap());
    assert_eq!(all_seen(&library)[0].channel, None);
    assert_eq!(library.seeds(10).unwrap(), []);
}

#[test]
fn the_same_export_twice_changes_nothing() {
    let (folder, library) = library();
    let first = library.import(&material("Takeout"), at(0)).unwrap();
    let before = fs::read(folder.path().join("library.db")).unwrap();
    let second = library.import(&material("Takeout"), at(500)).unwrap();
    assert_eq!(first, second);
    assert!(fs::read(folder.path().join("library.db")).unwrap() == before);
}

#[test]
fn what_he_did_here_is_stronger_than_an_export() {
    let lines = [
        entry(1, "2026-12-24T09:00:00Z"),
        entry(2, "2026-01-01T09:00:00Z"),
        entry(3, "2026-01-01T09:00:00Z"),
        entry(3, "2026-01-05T09:00:00Z"),
    ];
    let export = holding("watch.json", &format!("[{}]", lines.join(",")));
    let list = "Channel Id,Channel Url,Channel Title\n".to_owned();
    let list = [1, 2].iter().fold(list, |list, number| {
        let id = channel(*number).id;
        let id = id.as_str();
        list + &format!("{id},http://www.youtube.com/channel/{id},Name in the export\n")
    });
    fs::write(export.path().join("channels.csv"), list).unwrap();

    let (_folder, library) = library();
    library.follow(&channel(1), at(-90)).unwrap();
    library.refuse_channel(&channel(2), at(5)).unwrap();
    library.played_to(&video(1), 400, at(-60)).unwrap();
    library.played_to(&video(2), 990, at(-50)).unwrap();
    let imported = library.import(export.path(), at(0)).unwrap();
    assert_eq!((imported.channels, imported.watched), (1, 3));
    assert_eq!(imported.left_out.refused, 1);

    let followed = library.followed().unwrap();
    assert_eq!((followed.len(), followed[0].since), (1, at(-90)));
    assert_eq!(followed[0].channel.name, "Invented channel 1");
    let seen = all_seen(&library);
    // Among the seeds it counts as watched in the export, because here he saw 40 % of it.
    let seeds = library.seeds(10).unwrap();
    let how = |number| {
        seeds
            .iter()
            .find(|seed| seed.id == id(number))
            .map(|seed| seed.how)
    };
    assert_eq!((how(1), how(3)), (Some(How::InExport), Some(How::InExport)));
    // He is in the middle of it here. It keeps its place, and is no pick any more (D53).
    assert_eq!(seen[0].how, How::Halfway { place: 400 });
    assert_eq!(seen[0].at, Some(at(-60)));
    assert!(library.is_watched(&id(1)).unwrap());
    assert_eq!((seen[1].how, seen[1].at), (How::Watched, Some(at(-50))));
    // Twice in the export: the last time counts.
    assert_eq!(seen[2].at, Some("2026-01-05T09:00:00Z".parse().unwrap()));
}

#[test]
fn files_that_look_alike_are_not_taken() {
    let folder = tempdir().unwrap();
    let write = |name: &str, text: &str| fs::write(folder.path().join(name), text).unwrap();
    // His own channel, a playlist, his comments, his searches, and something else.
    write(
        "channel.csv",
        "Channel ID,Channel Title (Original),Channel Visibility\nUCinventedchannel0000999,Mine,Public\n",
    );
    write(
        "playlist.csv",
        "Video ID,Playlist Video Creation Timestamp\ninv00000001,2026-01-01\n",
    );
    write(
        "comments.csv",
        "Comment ID,Channel ID,Text\nabc,UCinventedchannel0000999,\"/channel/UCinventedchannel0000999\"\n",
    );
    write(
        "search-history.json",
        r#"[{"header":"YouTube","title":"Searched for clocks","titleUrl":"https://www.youtube.com/results?search_query=clocks","time":"2026-01-01T00:00:00Z"},
            {"header":"YouTube","title":"Watched soap","titleUrl":"https://www.youtube.com/watch?v=inv00000009","details":[{"name":"From Google Ads"}]}]"#,
    );
    write("package.json", r#"{"name":"something else"}"#);
    write(
        "list.json",
        r#"[1, "two", {"title":"no activity"}, null, [3]]"#,
    );
    write(
        "page.html",
        "<html><a href=\"https://www.youtube.com/watch?v=inv00000001\">x</a>",
    );

    let (_library_folder, library) = library();
    // The searches make it an export of YouTube. Nothing in it is something he watched.
    assert_eq!(
        library.import(folder.path(), at(0)).unwrap(),
        Imported::default()
    );
    fs::remove_file(folder.path().join("search-history.json")).unwrap();
    assert_eq!(library.import(folder.path(), at(0)), Err(Trouble::NoExport));
    assert_eq!(library.history(0).unwrap().items, []);
    assert_eq!(library.followed().unwrap(), []);
}

#[test]
fn what_is_no_export_is_named() {
    let (_folder, library) = library();
    let empty = tempdir().unwrap();
    assert_eq!(library.import(empty.path(), at(0)), Err(Trouble::NoExport));
    let text = holding("not-really.zip", "this is no zip");
    let zip = text.path().join("not-really.zip");
    assert_eq!(library.import(&zip, at(0)), Err(Trouble::NoExport));
    let missing = library.import(&empty.path().join("gone.zip"), at(0));
    assert!(matches!(missing, Err(Trouble::Disk { .. })), "{missing:?}");
}

#[test]
fn a_history_that_breaks_off_gives_what_it_had() {
    let lines: Vec<_> = (0..30)
        .map(|number| entry(number, "2026-01-01T00:00:00Z"))
        .collect();
    let whole = format!("[{}]", lines.join(","));
    let export = holding("watch.json", &whole[..whole.len() - 40]);
    let (_folder, library) = library();
    let imported = library.import(export.path(), at(0)).unwrap();
    assert_eq!((imported.watched, imported.left_out.broken_files), (29, 1));
}

#[test]
fn odd_missing_and_new_fields_lose_no_video() {
    let export = holding(
        "watch.json",
        "\u{feff}[
        {\"title\":\"Watched a\",\"titleUrl\":\"https://m.youtube.com/watch?app=desktop&v=inv00000001&t=9\",\"subtitles\":\"odd\",\"time\":5,\"new\":{\"x\":[1]}},
        {\"title\":\"Watched b\",\"titleUrl\":\"https://youtu.be/inv00000002?si=x\",\"subtitles\":[]},
        {\"title\":\"Watched c\",\"titleUrl\":\"http://youtube.com/shorts/inv00000003\",\"subtitles\":[{\"name\":\"By handle\",\"url\":\"https://www.youtube.com/@handle\"}]},
        {\"title\":\"Watched d\",\"titleUrl\":\"https://www.youtube.com/watch?v=short\",\"time\":\"2026-01-01T00:00:00Z\"},
        {\"titleUrl\":\"https://www.youtube.com/watch?v=inv00000004\"}]",
    );
    let (_folder, library) = library();
    let imported = library.import(export.path(), at(0)).unwrap();
    assert_eq!((imported.watched, imported.left_out.other), (4, 1));
    for number in 1..=4 {
        assert!(library.is_watched(&id(number)).unwrap(), "{number}");
    }
    assert_eq!(all_seen(&library).len(), 4);
}

#[test]
fn the_characters_of_html_are_read_as_they_are_meant() {
    let cell = |number: u32, title: &str| {
        format!(
            "<div class=\"outer-cell mdl-cell\"><div class=\"content-cell mdl-typography--body-1\">Watched\u{a0}<a href=\"https://www.youtube.com/watch?v={}&amp;t=4\">{title}</a><br><a href=\"https://www.youtube.com/channel/{}\">A &amp; B</a><br>3 d\u{e9}c. 2026</div><div class=\"content-cell mdl-typography--caption\"><b>Products:</b><br>&emsp;YouTube<br></div></div>",
            id(number).as_str(),
            channel(1).id.as_str()
        )
    };
    let titles = [
        (
            "Salt &amp; &quot;light&quot; &#39;26 &#x1F30A;",
            "Salt & \"light\" '26 \u{1f30a}",
        ),
        (
            "AT&T, R&D; <b>bold</b> &unknown; 3 &lt; 4",
            "AT&T, R&D; bold &unknown; 3 < 4",
        ),
        ("Ends in &", "Ends in &"),
        (
            "\u{65e5}\u{672c}\u{8a9e} & \u{fc}",
            "\u{65e5}\u{672c}\u{8a9e} & \u{fc}",
        ),
    ];
    let page: String = (0..)
        .zip(titles)
        .map(|(number, (html, _))| cell(number, html))
        .collect();
    let style = "<style>.outer-cell{margin:0}</style>";
    let export = holding(
        "Verlauf.HTML",
        &format!("<html><head>{style}</head>{page}</html>"),
    );
    let (_folder, library) = library();
    assert_eq!(library.import(export.path(), at(0)).unwrap().watched, 4);
    let seen = all_seen(&library);
    for (seen, (_, title)) in seen.iter().zip(titles) {
        assert_eq!(seen.title, title);
        assert_eq!(seen.channel.as_ref().unwrap().name, "A & B");
    }
}

/// An export of many years: 50,000 videos of 3,000 channels, some watched twice, some no videos.
fn many_years(entries: u32) -> String {
    let mut text = String::from("[");
    for number in 0..entries {
        if number > 0 {
            text.push(',');
        }
        let time = at(-i64::from(number) * 60);
        let (video, by) = (number % (entries - entries / 20), number % 3000);
        write!(
            text,
            r#"{{"header":"YouTube","title":"Watched {video} invented films about clocks, part {video}","titleUrl":"https://www.youtube.com/watch?v={}","subtitles":[{{"name":"Invented channel {by}","url":"https://www.youtube.com/channel/{}"}}],"time":"{time}","products":["YouTube"],"activityControls":["YouTube watch history"]}}"#,
            id(video).as_str(),
            ChannelId::new(format!("UCinvented{by:014}")).unwrap().as_str(),
        )
        .unwrap();
    }
    text + "]"
}

#[test]
fn d57_fifty_thousand_entries() {
    let export = holding("watch.json", &many_years(50_000));
    let (folder, library) = library();
    let imported = library.import(export.path(), at(0)).unwrap();
    assert_eq!((imported.watched, imported.left_out.total()), (47_500, 0));
    assert_eq!(library.seeds(10_000).unwrap().len(), 3000);
    let latest = &library.history(0).unwrap().items[0];
    assert_eq!(latest.title, "0 invented films about clocks, part 0");
    assert_eq!(library.history(2374).unwrap().items.len(), 20);
    assert!(!library.history(2374).unwrap().more);
    drop(library);
    let library = quiet(folder.path());
    assert!(library.is_watched(&id(47_499)).unwrap());
    assert!(!library.is_watched(&id(47_500)).unwrap());
}
