//! The real yt-dlp that comes with the app, without a network: everything that `start.py` takes for granted in it.
//!
//! These tests fail when a new version is put into `yt-dlp.json` that has other insides. Lookups would still work then,
//! and be slow. That is worth knowing before.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
    sync::Arc,
};

use jiff::Timestamp;

use crate::{
    Outside, Shipped, Streams, Tools, Version,
    answer::{PRINT, read},
};

fn from_nix(name: &str) -> PathBuf {
    std::env::var_os(name)
        .unwrap_or_else(|| {
            panic!("{name} is not set: run the tests with `nix develop` or `nix build`")
        })
        .into()
}

fn real(folder: &Path) -> Streams {
    let about: serde_json::Value = serde_json::from_str(include_str!("../yt-dlp.json")).unwrap();
    let word = |name: &str| about[name].as_str().unwrap().to_owned();
    let outside = Outside {
        now: Arc::new(Timestamp::now),
        turn: Arc::new(|_| panic!("nobody asks YouTube in a test")),
        visitor: Arc::new(|| None),
    };
    let tools = Tools {
        python: from_nix("TROCHLEA_PYTHON"),
        quickjs: from_nix("TROCHLEA_QUICKJS"),
        certificates: None,
    };
    let shipped = Shipped {
        file: from_nix("TROCHLEA_YT_DLP"),
        version: Version::read(&word("version")).unwrap(),
        sha256: word("sha256"),
    };
    Streams::open(folder, tools, shipped, outside).unwrap()
}

/// Says in Python what `start.py` needs, and gives back what Python says to it.
fn python(folder: &Path, version: &Version, code: &str) -> String {
    let answer = Command::new(from_nix("TROCHLEA_PYTHON"))
        .args(["-I", "-c"])
        .arg(format!(
            "import sys; sys.path.insert(0, sys.argv[1])\n{code}"
        ))
        .arg(folder.join("versions").join(version.as_str()))
        .arg(from_nix("TROCHLEA_QUICKJS"))
        .output()
        .unwrap();
    let said = String::from_utf8_lossy(&answer.stdout).trim().to_owned();
    let complained = String::from_utf8_lossy(&answer.stderr).into_owned();
    assert!(answer.status.success(), "{complained}");
    said
}

#[test]
fn the_shipped_yt_dlp_starts_and_has_every_part_that_we_switch() {
    let home = tempfile::tempdir().unwrap();
    let version = real(home.path()).version().unwrap();
    let parts = python(
        home.path(),
        &version,
        "from yt_dlp.extractor.youtube import YoutubeIE\n\
         from yt_dlp.extractor.youtube.jsc._builtin.ejs import EJSBaseJCP\n\
         from yt_dlp.extractor.youtube.jsc.provider import JsChallengeRequest, JsChallengeType, NChallengeInput\n\
         print(EJSBaseJCP._ENABLE_PREPROCESSED_PLAYER_CACHE, YoutubeIE._SUBTITLE_FORMATS[0],\n\
               callable(YoutubeIE._extract_player_response), callable(YoutubeIE._download_ytcfg),\n\
               callable(YoutubeIE._extract_player_url), 'tv_samsung' in YoutubeIE._DEFAULT_CLIENTS)",
    );
    assert_eq!(parts, "False json3 True True True True");
}

#[test]
fn quickjs_is_one_that_yt_dlp_takes() {
    let home = tempfile::tempdir().unwrap();
    let version = real(home.path()).version().unwrap();
    let quickjs = python(
        home.path(),
        &version,
        "from yt_dlp.utils._jsruntime import QuickJsRuntime\n\
         info = QuickJsRuntime(sys.argv[2]).info\n\
         print(info.name, info.supported, info.version_tuple >= (0, 12, 0))",
    );
    assert_eq!(quickjs, "quickjs-ng True True");
}

#[test]
fn yt_dlp_prints_the_line_that_we_read() {
    let home = tempfile::tempdir().unwrap();
    let streams = real(home.path());
    let version = streams.version().unwrap();
    // The invented answer goes in as if yt-dlp had found it, and only the printing is real.
    let found = home.path().join("found.json");
    fs::write(
        &found,
        include_str!("../../../tests/material/yt-dlp/found.json"),
    )
    .unwrap();
    let printed = streams.part.with(&version, |program| {
        program.print_for_a_test(&found, PRINT).unwrap()
    });
    let read = read(&printed, Timestamp::now()).expect("a stream");
    let ids: Vec<_> = read
        .stream
        .pictures
        .iter()
        .map(|picture| picture.id.as_str())
        .collect();
    assert_eq!(ids.len(), 3, "{ids:?}");
    assert_eq!(read.stream.sound.unwrap().id, "251-1");
}
