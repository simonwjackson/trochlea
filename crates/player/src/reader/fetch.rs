//! One piece of a stream, from the web or from a file.

use std::{fs::File, io::Read as _, os::unix::fs::FileExt, path::Path, sync::Arc, time::Duration};

use trochlea_stream::Address;
use ureq::{Agent, ResponseExt, tls::TlsConfig};

/// Why a piece did not come.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Lost {
    /// The address is no good any more: 403, 404, 410, or another file than before.
    Refused(u16),
    /// Everything that may pass by itself. A server that says "too many" gets more time.
    Passing { wait: Duration },
}

const SOON: Lost = Lost::Passing {
    wait: Duration::ZERO,
};
const TOO_MANY: Lost = Lost::Passing {
    wait: Duration::from_secs(15),
};

#[derive(Debug)]
pub(super) struct Piece {
    pub bytes: Vec<u8>,
    /// The length of the whole stream.
    pub total: u64,
    /// Where it came from in the end. YouTube may send a reader on to another server, and every piece would pay for that
    /// again.
    pub address: Address,
}

pub(super) fn agent(patience: Duration) -> Agent {
    // Deprecated only because ring has no post-quantum keys. The other one needs CMake, and minutes on ARM.
    #[allow(deprecated)]
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    Agent::config_builder()
        .tls_config(
            TlsConfig::builder()
                .unversioned_rustls_crypto_provider(provider)
                .build(),
        )
        // Nothing for so long, and the connection counts as lost.
        .timeout_global(Some(patience))
        .timeout_connect(Some(patience / 2))
        .http_status_as_error(false)
        .build()
        .into()
}

/// Reads the bytes `from..=to`, or up to the end when the stream is shorter.
pub(super) fn fetch(agent: &Agent, address: &Address, from: u64, to: u64) -> Result<Piece, Lost> {
    match address {
        Address::Web { url, agent: name } => from_web(agent, url, name.as_deref(), from, to),
        Address::File(path) => from_file(path, from, to).map_err(|why| {
            tracing::warn!(%why, "a file cannot be read");
            Lost::Refused(404)
        }),
    }
}

fn from_file(path: &Path, from: u64, to: u64) -> std::io::Result<Piece> {
    let file = File::open(path)?;
    let total = file.metadata()?.len();
    let length = (to + 1).min(total).saturating_sub(from);
    let mut bytes = vec![0; usize::try_from(length).unwrap_or(0)];
    file.read_exact_at(&mut bytes, from)?;
    Ok(Piece {
        bytes,
        total,
        address: Address::File(path.to_owned()),
    })
}

fn from_web(
    agent: &Agent,
    url: &str,
    name: Option<&str>,
    from: u64,
    to: u64,
) -> Result<Piece, Lost> {
    let mut ask = agent
        .get(url)
        .header("Range", format!("bytes={from}-{to}"))
        // A packed answer would have other places than the ones asked for.
        .header("Accept-Encoding", "identity");
    if let Some(name) = name {
        ask = ask.header("User-Agent", name);
    }
    // No error goes into the log as it is: it may hold the address, and with it the address of his network.
    let mut answer = ask.call().map_err(|_| SOON)?;
    match answer.status().as_u16() {
        206 => {}
        status @ (403 | 404 | 410) => return Err(Lost::Refused(status)),
        429 => return Err(TOO_MANY),
        // 200 is a server that did not listen, or the page of a hotel. That may pass.
        _ => return Err(SOON),
    }
    let address = Address::Web {
        url: answer.get_uri().to_string(),
        agent: name.map(str::to_owned),
    };
    let range = answer
        .headers()
        .get("content-range")
        .and_then(|range| range.to_str().ok()?.strip_prefix("bytes "));
    let (start, total) = range.and_then(range_of).ok_or(SOON)?;
    if start != from || total <= from {
        return Err(SOON);
    }
    let length = to.min(total - 1) + 1 - from;
    let mut bytes = Vec::with_capacity(usize::try_from(length).unwrap_or(0));
    answer
        .body_mut()
        .as_reader()
        .take(length + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| SOON)?;
    if bytes.len() as u64 != length {
        return Err(SOON);
    }
    Ok(Piece {
        bytes,
        total,
        address,
    })
}

/// `100-199/5000` is 100 and 5000.
fn range_of(range: &str) -> Option<(u64, u64)> {
    let (places, total) = range.split_once('/')?;
    let (start, _) = places.split_once('-')?;
    Some((start.parse().ok()?, total.parse().ok()?))
}
