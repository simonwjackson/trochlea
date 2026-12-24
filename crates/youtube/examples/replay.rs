//! Reads every recorded answer in a folder again, and says how much each reader understood. No network.
//!
//! ```text
//! cargo run -p trochlea-youtube --example replay -- FOLDER
//! ```
//!
//! `FOLDER/index.json` has the form of `tests/material/index.json`, and so has everything that the example `ask` keeps.
//! After a change at YouTube, record once and look here for what a reader no longer finds.

use std::{collections::BTreeSet, env, error::Error, fs, path::PathBuf, sync::Arc};

use serde::Deserialize;
use serde_json::Value;
use trochlea_core::{ChannelId, Playable, Trouble, VideoId};
use trochlea_youtube::{Card, HandClock, ListId, Recorded, YouTube};

#[derive(Deserialize)]
struct Entry {
    kind: String,
    name: String,
    url: String,
    #[serde(default)]
    ask: Value,
}

fn about(cards: &[Card]) -> String {
    let count = |which: &dyn Fn(&Card) -> bool| cards.iter().filter(|card| which(card)).count();
    format!(
        "{} cards: {} with a length, {} with an age, {} streamed, {} live or coming, {} only in the browser",
        cards.len(),
        count(&|card| card.video.seconds.is_some()),
        count(&|card| card.came_out.is_some()),
        count(&|card| card.video.was_live),
        count(&|card| card.playable == Playable::No),
        count(&|card| card.playable == Playable::OnlyInBrowser),
    )
}

/// The reader for an answer, chosen by its request. Nothing when no request of the app looks like this.
fn read(youtube: &YouTube, entry: &Entry) -> Option<Result<String, Trouble>> {
    let word = |name: &str| entry.ask.get(name).and_then(Value::as_str);
    let after = |mark: &str| {
        entry
            .url
            .split(mark)
            .nth(1)
            .map(|rest| rest.split('&').next().unwrap_or(rest))
    };
    let list = |listed: Result<trochlea_youtube::Listed, Trouble>| {
        listed.map(|listed| format!("{}, more: {}", about(&listed.cards), listed.next.is_some()))
    };
    if entry.url.contains("/v1/next") {
        return Some(list(
            youtube.related(&VideoId::new(word("videoId")?).ok()?, None),
        ));
    }
    if entry.url.contains("/v1/search")
        && entry.ask.get("params").and_then(Value::as_str) == Some("EgIQAQ==")
    {
        return Some(list(youtube.search(word("query")?, None, None, None)));
    }
    if entry.url.contains("/v1/browse") {
        let id = word("browseId")?;
        if let Some(id) = id.strip_prefix("VL").and_then(ListId::new) {
            return Some(list(youtube.playlist(&id, None)));
        }
        if word("params") != Some("EgZ2aWRlb3PyBgQKAjoA") {
            return None;
        }
        return Some(
            youtube
                .channel(&ChannelId::new(id).ok()?, None)
                .map(|page| format!("{:?}, {}", page.followers, about(&page.videos.cards))),
        );
    }
    if entry.url.contains("resolve_url") {
        return Some(
            youtube
                .meaning(word("url")?)
                .map(|meaning| format!("{meaning:?}")),
        );
    }
    if entry.url.contains("/feeds/") {
        let id = ChannelId::new(format!("UC{}", after("playlist_id=UULF")?)).ok()?;
        return Some(youtube.new_videos(&id).map(|cards| about(&cards)));
    }
    if entry.url.contains("/shorts/") {
        return Some(
            youtube
                .is_short(&VideoId::new(after("/shorts/")?).ok()?)
                .map(|is| format!("a Short: {is}")),
        );
    }
    if entry.url.contains("/watch?v=") {
        let known = youtube.video(&VideoId::new(after("watch?v=")?).ok()?);
        return Some(known.map(|known| {
            let (chapters, tracks, moments) = (known.chapters.len(), known.captions.len(), known.moments.is_some());
            let (seconds, published, was_live) = (known.video.seconds, known.video.published, known.video.was_live);
            format!(
                "{:?}, {seconds:?} s, {published:?}, streamed: {was_live}, {chapters} chapters, {tracks} captions, moments: {moments}, {} related",
                known.playable,
                known.related.len()
            )
        }));
    }
    None
}

fn main() -> Result<(), Box<dyn Error>> {
    let folder = PathBuf::from(env::args().nth(1).ok_or("replay FOLDER")?);
    let entries: Vec<Entry> = serde_json::from_slice(&fs::read(folder.join("index.json"))?)?;
    let (mut seen, mut unread) = (BTreeSet::new(), 0);
    for entry in &entries {
        if !seen.insert(format!("{} {}", entry.url, entry.ask)) {
            continue;
        }
        // Each one starts anew: a recorded refusal must not stop the next reader.
        let memory = env::temp_dir().join(format!("trochlea-replay-{}.json", std::process::id()));
        let clock = Arc::new(HandClock::at("2026-12-24T03:00:00Z".parse()?));
        let youtube = YouTube::new(Recorded::open(&folder)?, clock, &memory);
        match read(&youtube, entry) {
            Some(Ok(text)) => println!("ok   {}/{}: {text}", entry.kind, entry.name),
            Some(Err(trouble)) => println!("---  {}/{}: {trouble}", entry.kind, entry.name),
            None => unread += 1,
        }
        fs::remove_file(memory).ok();
    }
    println!("{unread} answers belong to no request of the app, or to a next page");
    Ok(())
}
