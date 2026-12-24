//! Whether a stream plays to its end. An address alone proves nothing: YouTube hands out some that end with a refusal
//! after the first megabyte. So this reads a small piece at three quarters of each stream.

use std::time::Duration;

use trochlea_core::Trouble;
use ureq::Agent;

use crate::{
    releases::{agent, no_answer},
    stream::{Address, Stream},
};

const PIECE: u64 = 16 << 10;

/// Why a trial failed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Silent {
    /// The server gave the beginning and refused the rest, or refused everything.
    BreaksOff,
    /// Nothing is known: there is no network, or the server is down.
    Unknown(Trouble),
}

/// Reads from the smallest picture and from the sound.
pub(crate) fn plays(stream: &Stream) -> Result<(), Silent> {
    let agent = agent(Duration::from_secs(20));
    let smallest = (stream.pictures.iter()).min_by_key(|picture| picture.lines());
    let picture = smallest.map(|picture| &picture.address);
    let sound = stream.sound.as_ref().map(|sound| &sound.address);
    for address in picture.into_iter().chain(sound) {
        let length = piece(&agent, address, 0, 1)?;
        let late = length / 4 * 3;
        piece(&agent, address, late, (late + PIECE - 1).min(length - 1))?;
    }
    Ok(())
}

/// Reads one piece and says how long the whole stream is.
fn piece(agent: &Agent, address: &Address, from: u64, to: u64) -> Result<u64, Silent> {
    let Address::Web { url, agent: name } = address else {
        return Err(Silent::BreaksOff);
    };
    let mut ask = agent.get(url).header("Range", format!("bytes={from}-{to}"));
    if let Some(name) = name {
        ask = ask.header("User-Agent", name);
    }
    let mut answer = ask.call().map_err(|why| Silent::Unknown(no_answer(&why)))?;
    match answer.status().as_u16() {
        206 => {}
        500.. => return Err(Silent::Unknown(Trouble::NotAnswering)),
        _ => return Err(Silent::BreaksOff),
    }
    let whole = answer
        .headers()
        .get("content-range")
        .and_then(|range| range.to_str().ok()?.rsplit_once('/')?.1.parse().ok())
        .filter(|length| *length > 0)
        .ok_or(Silent::BreaksOff)?;
    answer
        .body_mut()
        .with_config()
        .limit(PIECE * 4)
        .read_to_vec()
        .map_err(|why| Silent::Unknown(no_answer(&why)))?;
    Ok(whole)
}
