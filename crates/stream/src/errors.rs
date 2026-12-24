//! What yt-dlp's messages mean. Pure.
//!
//! yt-dlp says everything in English sentences. Most of them are YouTube's own.

use trochlea_core::Trouble;

/// Why a lookup gave no stream.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Fault {
    /// YouTube refuses this address for now. This says nothing about the video and nothing about yt-dlp.
    Refused,
    /// The answer is clear, and another way to ask would not change it.
    Clear(Trouble),
    /// The answer may come from the way in which it was asked, or from a yt-dlp that is too old.
    Unclear(Trouble),
}

impl Fault {
    /// The trouble for everything but a refusal, which has a time.
    pub fn trouble(self) -> Option<Trouble> {
        match self {
            Self::Refused => None,
            Self::Clear(trouble) | Self::Unclear(trouble) => Some(trouble),
        }
    }
}

/// `said` is what yt-dlp wrote to its error output.
pub(crate) fn meaning(said: &str) -> Fault {
    let low = said.to_lowercase();
    let has = |words: &[&str]| words.iter().any(|word| low.contains(word));
    // First, because a refusal also asks to sign in.
    if has(&[
        "not a bot",
        "http error 429",
        "too many requests",
        "rate-limited",
    ]) {
        return Fault::Refused;
    }
    if has(&[
        "confirm your age",
        "age-restricted",
        "inappropriate for some users",
    ]) {
        return Fault::Clear(Trouble::OnlyInBrowser);
    }
    if has(&[
        "channel's members",
        "members-only",
        "join this channel",
        "requires payment",
        "rent or buy",
    ]) {
        return Fault::Clear(Trouble::OnlyInBrowser);
    }
    if has(&[
        "live event will begin",
        "premieres in",
        "premiere will begin",
    ]) {
        return does_not_play("it has not begun");
    }
    if has(&["private video", "video is private"]) {
        return does_not_play("it is private");
    }
    if has(&["your country", "blocked it in", "geo restriction"]) {
        return does_not_play("not in this country");
    }
    if has(&[
        "name resolution",
        "failed to resolve",
        "name or service not known",
        "network is unreachable",
        "no route to host",
        "nodename nor servname",
    ]) {
        return Fault::Clear(Trouble::Offline);
    }
    if has(&[
        "timed out",
        "timeout",
        "connection reset",
        "connection refused",
        "connection aborted",
        "remote end closed",
        "http error 5",
        "incompleteread",
    ]) {
        return Fault::Clear(Trouble::NotAnswering);
    }
    if has(&[
        "video unavailable",
        "video is unavailable",
        "has been removed",
        "is not available",
        "account associated with this video has been terminated",
    ]) {
        return Fault::Unclear(Trouble::NotFound);
    }
    Fault::Unclear(Trouble::Changed {
        what: format!("streams: {}", without_names(said)),
    })
}

fn does_not_play(why: &str) -> Fault {
    Fault::Clear(Trouble::DoesNotPlay {
        why: why.to_owned(),
    })
}

/// The last sentence of yt-dlp without the name of the video and without any address, short enough for one line.
fn without_names(said: &str) -> String {
    let last = said
        .lines()
        .rev()
        .find(|line| line.starts_with("ERROR"))
        .or_else(|| said.lines().rev().find(|line| !line.trim().is_empty()))
        .unwrap_or("no reason given");
    let last = last.trim_start_matches("ERROR:").trim();
    // "[youtube] ID: the reason"
    let last = match last
        .strip_prefix('[')
        .and_then(|rest| rest.split_once("] "))
    {
        Some((_, rest)) => rest.split_once(": ").map_or(rest, |(_, reason)| reason),
        None => last,
    };
    let words = last.split_whitespace().filter(|word| !word.contains("://"));
    let mut line: String = words.collect::<Vec<_>>().join(" ");
    if let Some((end, _)) = line.char_indices().nth(120) {
        line.truncate(end);
    }
    line
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn every_message_of_the_material_has_its_meaning() {
        let messages: serde_json::Value =
            serde_json::from_str(include_str!("../../../tests/material/yt-dlp/errors.json"))
                .unwrap();
        let of = |name: &str| meaning(messages[name]["stderr"].as_str().unwrap());
        assert_eq!(of("refused"), Fault::Refused);
        assert_eq!(of("age-restricted"), Fault::Clear(Trouble::OnlyInBrowser));
        assert_eq!(of("members-only"), Fault::Clear(Trouble::OnlyInBrowser));
        assert_eq!(of("gone"), Fault::Unclear(Trouble::NotFound));
        assert!(matches!(
            of("upcoming"),
            Fault::Clear(Trouble::DoesNotPlay { .. })
        ));
    }

    #[test]
    fn no_network_and_no_server_are_two_things() {
        let offline = "ERROR: [youtube] inv0001cloc: Unable to download API page: [Errno -3] Temporary failure in name resolution (caused by TransportError)";
        assert_eq!(meaning(offline), Fault::Clear(Trouble::Offline));
        let down = "ERROR: [youtube] inv0001cloc: Unable to download API page: HTTP Error 503: Service Unavailable";
        assert_eq!(meaning(down), Fault::Clear(Trouble::NotAnswering));
        let many = "ERROR: [youtube] inv0001cloc: HTTP Error 429: Too Many Requests";
        assert_eq!(meaning(many), Fault::Refused);
    }

    #[test]
    fn a_change_names_neither_the_video_nor_an_address() {
        let said = "WARNING: something\nERROR: [youtube] inv0001cloc: Failed to extract any player response from https://m.invalid/x?ip=192.0.2.1 ; please report this issue on  https://github.invalid/";
        let Fault::Unclear(Trouble::Changed { what }) = meaning(said) else {
            panic!("another meaning")
        };
        assert!(what.starts_with("streams: Failed to extract any player response"));
        assert!(
            !what.contains("inv0001cloc") && !what.contains("192.0.2.1"),
            "{what}"
        );
        assert!(matches!(
            meaning(""),
            Fault::Unclear(Trouble::Changed { .. })
        ));
    }
}
