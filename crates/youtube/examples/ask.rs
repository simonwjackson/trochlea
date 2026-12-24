//! Asks the real YouTube and `SponsorBlock` once for each kind of request, slowly, and keeps every answer.
//! Started by hand, never by a test. It stops at the first refusal.
//!
//! ```text
//! cargo run -p trochlea-youtube --example ask -- FOLDER CHANNEL-ID VIDEO-ID @HANDLE WORDS...
//! ```
//!
//! With the name of a request in `ONLY`, for example `ONLY=feed`, it sends just that one.

use std::{env, error::Error, fmt::Debug, path::PathBuf, process::ExitCode, sync::Arc};

use trochlea_core::{ChannelId, Trouble, VideoId};
use trochlea_youtube::{Http, ListId, Recording, SystemClock, YouTube};

fn main() -> ExitCode {
    match run() {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::from(2)
        }
    }
}

/// One line for each request. False when it failed.
fn say<T>(
    name: &str,
    answer: Result<T, Trouble>,
    about: impl FnOnce(&T) -> String,
) -> Result<bool, Trouble> {
    match answer {
        Ok(got) => println!("ok      {name:10} {}", about(&got)),
        Err(refused @ Trouble::Refused { .. }) => return Err(refused),
        Err(trouble) => {
            println!("FAILED  {name:10} {trouble}");
            return Ok(false);
        }
    }
    Ok(true)
}

fn run() -> Result<bool, Box<dyn Error>> {
    let mut words = env::args().skip(1);
    let mut word = || {
        words
            .next()
            .ok_or("ask FOLDER CHANNEL-ID VIDEO-ID @HANDLE WORDS...")
    };
    let folder = PathBuf::from(word()?);
    let (channel, video) = (ChannelId::new(word()?)?, VideoId::new(word()?)?);
    let handle = word()?;
    let words: Vec<String> = words.collect();
    let only = env::var("ONLY").ok();
    let wanted = |name: &str| only.as_deref().is_none_or(|only| only == name);

    let net = Recording::into(&folder, Http::new())?;
    let youtube = YouTube::new(net, Arc::new(SystemClock), &folder.join("visitor.json"));
    let list = ListId::new(&format!("UULF{}", &channel.as_str()[2..])).ok_or("no list")?;
    let mut good = true;
    if wanted("feed") {
        good &= say("feed", youtube.new_videos(&channel), |cards| {
            let exact = cards
                .iter()
                .filter(|card| card.video.published.is_some())
                .count();
            format!(
                "{} videos, {exact} with their exact time (0 means that the list answered)",
                cards.len()
            )
        })?;
    }
    if wanted("search") {
        good &= say(
            "search",
            youtube.search(&words.join(" "), None, None, None),
            |found| {
                format!(
                    "{} videos, more: {}",
                    found.cards.len(),
                    found.next.is_some()
                )
            },
        )?;
    }
    if wanted("channel") {
        good &= say("channel", youtube.channel(&channel, None), |page| {
            format!(
                "{} videos, {:?}, more: {}",
                page.videos.cards.len(),
                page.followers,
                page.videos.next.is_some()
            )
        })?;
    }
    if wanted("streams") {
        good &= say("streams", youtube.finished_streams(&channel), |cards| {
            format!("{} finished", cards.len())
        })?;
    }
    if wanted("list") {
        good &= say("list", youtube.playlist(&list, None), |list| {
            format!("{} videos", list.cards.len())
        })?;
    }
    if wanted("related") {
        good &= say("related", youtube.related(&video, None), |beside| {
            format!("{} videos", beside.cards.len())
        })?;
    }
    if wanted("video") {
        good &= say("video", youtube.video(&video), |known| {
            let (chapters, tracks) = (known.chapters.len(), known.captions.len());
            let related = known.related.len();
            format!(
                "{:?}, {:?} s, {chapters} chapters, {tracks} captions, {related} related",
                known.playable, known.video.seconds
            )
        })?;
    }
    if wanted("link") {
        good &= say(
            "link",
            youtube.meaning(&format!("https://www.youtube.com/{handle}")),
            debug,
        )?;
    }
    if wanted("short") {
        good &= say("short", youtube.is_short(&video), debug)?;
    }
    if wanted("parts") {
        good &= say("parts", youtube.parts_to_skip(&video), |parts| {
            format!("{} to skip", parts.len())
        })?;
    }
    if wanted("thumbnail") {
        good &= say("thumbnail", youtube.thumbnail(&video), |bytes| {
            format!("{} bytes", bytes.len())
        })?;
    }
    println!("{} requests, without pictures", youtube.asked());
    Ok(good)
}

fn debug(got: &impl Debug) -> String {
    format!("{got:?}")
}
