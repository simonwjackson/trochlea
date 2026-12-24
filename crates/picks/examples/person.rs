//! Makes a real library from a description of an invented person, with real deeds and a real import.
//!
//! ```text
//! person PERSON.json FOLDER
//! ```
//!
//! `PERSON.json`: `{"followed": [{"id", "name"}], "watched": [{"id", "title", "channel": {"id", "name"}, "here"}]}`, the
//! latest first. What was not watched `here` comes from an export of YouTube, which is written beside the library.

use std::{env, error::Error, fs, path::PathBuf};

use jiff::{SignedDuration, Timestamp};
use serde::Deserialize;
use serde_json::json;
use trochlea_core::{Channel, Video, VideoId};
use trochlea_library::Library;

#[derive(Deserialize)]
struct Person {
    followed: Vec<Channel>,
    watched: Vec<Row>,
}

#[derive(Deserialize)]
struct Row {
    id: VideoId,
    title: String,
    channel: Channel,
    here: bool,
}

fn main() -> Result<(), Box<dyn Error>> {
    let words: Vec<PathBuf> = env::args().skip(1).map(PathBuf::from).collect();
    let [person, folder] = words.as_slice() else {
        return Err("person PERSON.json FOLDER".into());
    };
    let person: Person = serde_json::from_slice(&fs::read(person)?)?;
    fs::create_dir_all(folder)?;
    let last = Timestamp::now();
    // One video an hour, so that the order stays.
    let when = |place: usize| last - SignedDuration::from_hours(i64::try_from(place).unwrap_or(0));
    let (library, _) = Library::open(folder, last)?;

    let entries: Vec<_> = person
        .watched
        .iter()
        .enumerate()
        .filter(|(_, row)| !row.here)
        .map(|(place, row)| {
            let (video, channel) = (row.id.as_str(), row.channel.id.as_str());
            json!({
                "header": "YouTube",
                "title": format!("Watched {}", row.title),
                "titleUrl": format!("https://www.youtube.com/watch?v={video}"),
                "subtitles": [{ "name": row.channel.name, "url": format!("https://www.youtube.com/channel/{channel}") }],
                "time": when(place).to_string(),
                "products": ["YouTube"],
            })
        })
        .collect();
    let export = folder.join("Takeout");
    fs::create_dir_all(&export)?;
    fs::write(
        export.join("watch-history.json"),
        serde_json::to_vec_pretty(&entries)?,
    )?;
    let imported = library.import(&export, last)?;

    for channel in &person.followed {
        library.follow(channel, last)?;
    }
    for (place, row) in person
        .watched
        .iter()
        .enumerate()
        .rev()
        .filter(|(_, row)| row.here)
    {
        let video = Video {
            id: row.id.clone(),
            title: row.title.clone(),
            channel: row.channel.clone(),
            seconds: Some(1000),
            published: None,
            was_live: false,
        };
        library.played_to(&video, 900, when(place))?;
    }
    println!(
        "{} followed, {} seeds, imported: {imported:?}",
        library.followed()?.len(),
        library.seeds(4000)?.len()
    );
    Ok(())
}
