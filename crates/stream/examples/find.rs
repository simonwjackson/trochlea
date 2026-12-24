//! Asks the real YouTube for the streams of one video, by hand. One lookup, and none while a pause lasts.
//!
//! ```text
//! find FOLDER VIDEO [OUT]     looks for the streams
//! find FOLDER prepare         reads YouTube's player once, and asks for no video
//! ```
//!
//! FOLDER keeps yt-dlp, and in the file `visitor` the visitor id if there is one. OUT gets the addresses, for the
//! example `show` of the player. They hold the public address of this network, so nothing prints them.
#![allow(clippy::print_stdout, clippy::unwrap_used, clippy::expect_used)]

use std::{env, error::Error, fs, path::PathBuf, sync::Arc, time::Instant};

use jiff::Timestamp;
use serde_json::json;
use trochlea_core::VideoId;
use trochlea_stream::{Address, Outside, Shipped, Stream, Streams, Tools, Version};

/// The version that comes with the app. Nix reads the same file.
const SHIPPED: &str = include_str!("../yt-dlp.json");

fn from_environment(name: &str) -> PathBuf {
    env::var_os(name)
        .unwrap_or_else(|| panic!("{name} is not set: `nix develop` sets it"))
        .into()
}

fn main() -> Result<(), Box<dyn Error>> {
    let arguments: Vec<String> = env::args().skip(1).collect();
    let [folder, what, rest @ ..] = &arguments[..] else {
        return Err("find FOLDER VIDEO|prepare [OUT]".into());
    };
    let folder = PathBuf::from(folder);
    fs::create_dir_all(&folder)?;
    let shipped: serde_json::Value = serde_json::from_str(SHIPPED)?;
    let word = |name: &str| shipped[name].as_str().unwrap_or_default().to_owned();
    let visitor = fs::read_to_string(folder.join("visitor")).ok();
    let visitor = visitor.map(|id| id.trim().to_owned());
    println!("a visitor id is kept: {}", visitor.is_some());
    let started = Instant::now();
    let streams = Streams::open(
        &folder,
        Tools {
            python: from_environment("TROCHLEA_PYTHON"),
            quickjs: from_environment("TROCHLEA_QUICKJS"),
            certificates: env::var_os("SSL_CERT_FILE").map(PathBuf::from),
        },
        Shipped {
            file: from_environment("TROCHLEA_YT_DLP"),
            version: Version::read(&word("version")).ok_or("no version")?,
            sha256: word("sha256"),
        },
        Outside {
            now: Arc::new(Timestamp::now),
            turn: Arc::new(|ask| {
                ask();
                Ok(())
            }),
            visitor: Arc::new(move || visitor.clone()),
        },
    )?;
    let version = streams.version().map(|version| version.to_string());
    println!(
        "yt-dlp {} is there after {:?}",
        version.unwrap_or_default(),
        started.elapsed()
    );
    let started = Instant::now();
    if what == "prepare" {
        streams.prepare()?;
        println!("the player was read in {:?}", started.elapsed());
        return Ok(());
    }
    let answer = streams.find(&VideoId::new(what.as_str())?);
    println!("the lookup took {:?}", started.elapsed());
    let stream = answer?;
    for picture in &stream.pictures {
        println!(
            "{:>5} {:?} {}x{} {} frames",
            picture.id, picture.codec, picture.width, picture.height, picture.frames
        );
    }
    println!(
        "sound {:?}",
        stream
            .sound
            .as_ref()
            .map(|sound| (&sound.id, &sound.language))
    );
    println!(
        "they end in {}",
        stream.expires.duration_since(stream.found)
    );
    if let [out, ..] = rest {
        fs::write(out, saved(&stream).to_string())?;
    }
    Ok(())
}

fn saved(stream: &Stream) -> serde_json::Value {
    let address = |address: &Address| match address {
        Address::Web { url, agent } => json!({"url": url, "agent": agent}),
        Address::File(path) => json!({"file": path}),
    };
    json!({
        "pictures": stream.pictures.iter().map(|picture| json!({
            "id": picture.id, "address": address(&picture.address), "codec": format!("{:?}", picture.codec),
            "width": picture.width, "height": picture.height, "frames": picture.frames,
        })).collect::<Vec<_>>(),
        "sound": stream.sound.as_ref().map(|sound| json!({"id": sound.id, "address": address(&sound.address)})),
    })
}
