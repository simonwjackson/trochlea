//! The watch page, put together from the invented answers of `player` and `next`.
#![allow(clippy::unwrap_used)]

use std::{
    fs,
    path::{Path, PathBuf},
    sync::Arc,
};

use trochlea_core::{Playable, Trouble, VideoId};
use trochlea_youtube::{Answer, HandClock, Known, Net, NetTrouble, Request, YouTube};

fn material(name: &str) -> String {
    let folder: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/material");
    fs::read_to_string(folder.join(name)).unwrap()
}

/// Answers a watch page with these two objects in it, and the endpoint `player` with a third one.
struct Pages {
    page: String,
    player: Option<String>,
}

impl Net for Pages {
    fn send(&self, request: Request) -> Result<Answer, NetTrouble> {
        let body = if request.url.contains("/watch?v=") {
            self.page.clone()
        } else {
            self.player.clone().ok_or(NetTrouble::NoAnswer)?
        };
        Ok(Answer {
            status: 200,
            headers: Vec::new(),
            body: body.into_bytes(),
        })
    }
}

fn ask(net: Pages) -> (YouTube, Result<Known, Trouble>) {
    let folder = tempfile::tempdir().unwrap();
    let clock = Arc::new(HandClock::at("2026-12-23T19:00:00Z".parse().unwrap()));
    let youtube = YouTube::new(net, clock, &folder.path().join("visitor.json"));
    let known = youtube.video(&VideoId::new("inv0001cloc").unwrap());
    (youtube, known)
}

fn page(player: &str) -> Pages {
    let (player, beside) = (material(player), material("related/plain.json"));
    let page = format!(
        "<html><script>var ytInitialPlayerResponse = {player};var meta = 1;</script><script>var ytInitialData = {beside};</script>"
    );
    Pages { page, player: None }
}

#[test]
fn an_ordinary_video_brings_everything() {
    let known = ask(page("player/ok.json")).1.unwrap();
    assert_eq!(
        (known.playable, known.video.seconds, known.video.was_live),
        (Playable::Yes, Some(597), false)
    );
    assert_eq!(known.video.channel.name, "Harbor Clockworks");
    assert_eq!(known.related.len(), 20);
    assert_eq!(
        (known.chapters[0].at_seconds, known.chapters[1].at_seconds),
        (0, 95)
    );
    assert!(known.moments.unwrap().contains("|79#45#121"));
    let tracks: Vec<_> = known
        .captions
        .iter()
        .map(|track| (track.language.as_str(), track.by_machine))
        .collect();
    assert_eq!(tracks, [("en", false), ("en", true), ("de", true)]);
}

#[test]
fn d49_every_kind_of_video_has_its_state() {
    for (file, playable) in [
        ("age-restricted", Playable::OnlyInBrowser),
        ("members-only", Playable::OnlyInBrowser),
        ("paid", Playable::OnlyInBrowser),
        ("other-country", Playable::No),
        ("upcoming", Playable::No),
        ("live-now", Playable::No),
        ("finished-stream", Playable::Yes),
    ] {
        let known = ask(page(&format!("player/{file}.json"))).1.unwrap();
        assert_eq!(known.playable, playable, "{file}");
        assert_eq!(known.video.was_live, file == "finished-stream", "{file}");
    }
    assert_eq!(
        ask(page("player/gone.json")).1.unwrap_err(),
        Trouble::NotFound
    );
}

#[test]
fn refused_looks_like_age_restricted_and_is_not() {
    let (youtube, refused) = ask(page("player/refused.json"));
    assert!(matches!(refused, Err(Trouble::Refused { .. })));
    let asked = youtube.asked();
    assert!(
        youtube
            .video(&VideoId::new("inv0001cloc").unwrap())
            .is_err()
    );
    assert_eq!(youtube.asked(), asked, "and nobody asks again for a while");
}

#[test]
fn a_page_of_another_kind_leads_to_the_player_alone() {
    let other = |player: &str| Pages {
        page: "<html>Before you continue</html>".to_owned(),
        player: Some(material(player)),
    };
    let known = ask(other("player/ok.json")).1.unwrap();
    assert_eq!((known.playable, known.related.len()), (Playable::Yes, 0));
    // Asked alone, this is also said about videos for children, which play on the page.
    assert_eq!(
        ask(other("player/for-children.json")).1.unwrap().playable,
        Playable::Unknown
    );
}
