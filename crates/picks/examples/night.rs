//! Runs one night for a library in a file, and prints the day as a table.
//!
//! ```text
//! night LIBRARY FOLDER              asks the real YouTube, slowly, and keeps every answer in FOLDER/answers
//! night LIBRARY FOLDER --replay     asks only what is in FOLDER/answers
//! ```
//!
//! `LIBRARY` is a file as `person` reads it, or a folder with a library of the app, such as `person` makes. Started by
//! hand, never by a test. The time zone is UTC-7, or `HOURS` from UTC.

use std::{
    env,
    error::Error,
    fs,
    path::{Path, PathBuf},
    sync::Arc,
    time::Instant,
};

use jiff::{Timestamp, tz};
use serde::Deserialize;
use trochlea_core::{Channel, ChannelId, DailySet, Day, Pick, Playable, Reason, Trouble, VideoId};
use trochlea_library::Library;
use trochlea_picks::{NewPage, Night, Past, Reads, Watched, choose};
use trochlea_youtube::{Clock, HandClock, Http, Recorded, Recording, SystemClock, YouTube};

#[derive(Deserialize)]
struct File {
    followed: Vec<Channel>,
    watched: Vec<Row>,
    #[serde(default)]
    endless: bool,
}

#[derive(Deserialize)]
struct Row {
    id: VideoId,
    title: String,
    channel: Option<Channel>,
    here: bool,
}

impl Past for File {
    fn followed(&self) -> Result<Vec<Channel>, Trouble> {
        Ok(self.followed.clone())
    }

    fn watched(&self, at_most: u32) -> Result<Vec<Watched>, Trouble> {
        let row = |row: &Row| Watched {
            id: row.id.clone(),
            title: row.title.clone(),
            channel: row.channel.clone(),
            here: row.here,
        };
        Ok(self
            .watched
            .iter()
            .take(at_most as usize)
            .map(row)
            .collect())
    }

    fn is_done_with(&self, video: &VideoId) -> Result<bool, Trouble> {
        Ok(self.watched.iter().any(|row| row.id == *video))
    }

    fn is_refused(&self, _: &VideoId, _: &ChannelId) -> Result<bool, Trouble> {
        Ok(false)
    }

    fn is_endless(&self) -> Result<bool, Trouble> {
        Ok(self.endless)
    }
}

fn main() -> Result<(), Box<dyn Error>> {
    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::DEBUG)
        .with_writer(std::io::stderr)
        .with_ansi(false)
        .init();
    let words: Vec<String> = env::args().skip(1).collect();
    let [library, folder, rest @ ..] = words.as_slice() else {
        return Err("night LIBRARY FOLDER [--replay]".into());
    };
    let (folder, replay) = (
        PathBuf::from(folder),
        rest.iter().any(|word| word == "--replay"),
    );
    let answers = folder.join("answers");
    let progress = folder.join(if replay { "replay" } else { "progress" });
    fs::create_dir_all(&progress)?;

    // A replay has to read "2 days ago" as the night did, so it keeps the moment of the night.
    let moment_file = folder.join("moment");
    let moment: Timestamp = match fs::read_to_string(&moment_file) {
        Ok(text) => text.trim().parse()?,
        Err(_) => SystemClock.now(),
    };
    fs::write(&moment_file, moment.to_string())?;
    let hours: i8 = env::var("HOURS")
        .ok()
        .map_or(Ok(-7), |hours| hours.parse())?;
    let now = moment.to_zoned_datetime(tz::TimeZone::fixed(tz::offset(hours)));
    let night = Night {
        day: Day::at(&now),
        now,
        reads: Reads::of_language("en"),
        before: NewPage::default(),
    };

    let started = Instant::now();
    let visitor = progress.join("visitor.json");
    let youtube = if replay {
        YouTube::new(
            Recorded::open(&answers)?,
            Arc::new(HandClock::at(moment)),
            &visitor,
        )
    } else {
        YouTube::new(
            Recording::into(&answers, Http::new())?,
            Arc::new(SystemClock),
            &visitor,
        )
    };
    let set = if Path::new(library).is_dir() {
        let (past, trouble) = Library::open(Path::new(library), moment)?;
        if let Some(trouble) = trouble {
            eprintln!("{trouble}");
        }
        choose(&night, &past, &youtube, &progress)?
    } else {
        let past: File = serde_json::from_slice(&fs::read(library)?)?;
        choose(&night, &past, &youtube, &progress)?
    };
    print!("{}", table(&set));
    eprintln!("{} s", started.elapsed().as_secs());
    fs::write(
        folder.join(if replay {
            "set-replay.json"
        } else {
            "set.json"
        }),
        serde_json::to_vec_pretty(&set)?,
    )?;
    Ok(())
}

fn table(set: &DailySet) -> String {
    let mut text = format!(
        "# {}\n\n| # | Channel | Title | Length | Why | Plays | Id |\n| --- | --- | --- | --- | --- | --- | --- |\n",
        set.day.date()
    );
    for (n, pick) in set.twelve.iter().enumerate() {
        text += &row(&(n + 1).to_string(), pick);
    }
    for pick in set.more.iter().take(12) {
        text += &row("more", pick);
    }
    text + &format!("\n{} more behind them for endless mode.\n", set.more.len())
}

fn row(place: &str, pick: &Pick) -> String {
    let why = match &pick.reason {
        Reason::NewFromFollowed => "new, he follows it".to_owned(),
        Reason::BesideFollowed { channels } => format!("beside videos of {}", channels.join(", ")),
        Reason::BesideWatched { videos } => {
            let titles: Vec<_> = videos.iter().map(|video| video.title.as_str()).collect();
            format!("beside \"{}\"", titles.join("\", \""))
        }
    };
    let plays = match pick.playable {
        Playable::Yes => "yes",
        Playable::Unknown => "not looked",
        Playable::OnlyInBrowser => "in the browser",
        Playable::No => "no",
    };
    let clean = |text: &str| text.replace('|', "/");
    let seconds = pick.video.seconds.unwrap_or_default();
    let (channel, title) = (clean(&pick.video.channel.name), clean(&pick.video.title));
    format!(
        "| {place} | {channel} | {title} | {}:{:02} | {} | {plays} | {} |\n",
        seconds / 60,
        seconds % 60,
        clean(&why),
        pick.video.id.as_str()
    )
}
