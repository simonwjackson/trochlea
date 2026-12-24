//! The same pictures as the script of the design guide got, and nearly the same answers.
//!
//! `script.json` holds what `docs/design/tools/prepare.py` of the design guide (dcc7428) says about `material/`, with
//! `OpenCV`. This crate decodes JPEG and calculates a little differently, so places may differ by a few pixels.
#![allow(clippy::unwrap_used)]

use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};

use serde::Deserialize;
use trochlea_pictures::{Area, Finder};

type Sides = [f64; 4];

#[derive(Deserialize)]
struct Script {
    pictures: BTreeMap<String, Picture>,
    moments: Vec<Moment>,
}

#[derive(Deserialize)]
struct Picture {
    size: (u32, u32),
    /// The four sides, and the height of the eyes.
    faces: Vec<[f64; 5]>,
    words: Vec<Sides>,
    middle: (f64, f64),
    own: Sides,
    matters: Vec<u8>,
    /// The mean of all colours of the copies `night`, `lit`, `gone` and `glow`, from 0 to 255.
    light: [f64; 4],
}

#[derive(Deserialize)]
struct Moment {
    face: Option<Sides>,
    contrast: f32,
}

fn material() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../material")
}

fn script() -> Script {
    serde_json::from_slice(
        &fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/script.json")).unwrap(),
    )
    .unwrap()
}

/// How much two areas have in common, from 0 to 1.
fn shared(a: &Area, [left, top, right, bottom]: Sides) -> f64 {
    let both = (a.right.min(right) - a.left.max(left)).max(0.0)
        * (a.bottom.min(bottom) - a.top.max(top)).max(0.0);
    both / (a.width() * a.height() + (right - left) * (bottom - top) - both)
}

#[test]
fn faces_words_and_room_are_those_of_the_script() {
    let (finder, folder) = (Finder::new().unwrap(), tempfile::tempdir().unwrap());
    for (name, script) in script().pictures {
        let known = finder
            .prepare(
                &material().join("stills").join(format!("{name}.jpg")),
                folder.path(),
            )
            .unwrap();
        assert_eq!(known.faces.len(), script.faces.len(), "faces in {name}");
        for (face, [left, top, right, bottom, eyes]) in known.faces.iter().zip(script.faces) {
            let share = shared(&face.area, [left, top, right, bottom]);
            assert!(
                share > 0.9 && (face.eyes - eyes).abs() < 0.01,
                "a face in {name}: {share}"
            );
        }
        assert_eq!(
            known.words.len(),
            script.words.len(),
            "words in {name}: {:?}",
            known.words
        );
        for word in &script.words {
            let best = known
                .words
                .iter()
                .map(|other| shared(other, *word))
                .fold(0.0, f64::max);
            // A mark of a few pixels has no exact edge. For the layout only its place counts.
            let small = (word[2] - word[0]) * (word[3] - word[1]) < 0.005;
            assert!(
                best > if small { 0.4 } else { 0.85 },
                "words in {name}: {best}"
            );
        }
        assert!(
            known.size.0.abs_diff(script.size.0) <= 6 && known.size.1.abs_diff(script.size.1) <= 6,
            "size of {name}"
        );
        assert!(shared(&known.own, script.own) > 0.99, "margin of {name}");
        let away = (known.middle.0 - script.middle.0).hypot(known.middle.1 - script.middle.1);
        assert!(away < 0.01, "middle of {name}: {away}");
        let differs: u32 = known
            .matters
            .iter()
            .zip(&script.matters)
            .map(|(a, b)| u32::from(a.abs_diff(*b)))
            .sum();
        assert!(differs < 3 * 32 * 18, "what matters in {name}: {differs}");
        for (copy, light) in ["night", "lit", "gone", "glow"]
            .into_iter()
            .zip(script.light)
        {
            let bytes = image::open(folder.path().join(format!("{copy}.jpg")))
                .unwrap()
                .into_rgb8()
                .into_raw();
            let mean = bytes.iter().map(|byte| f64::from(*byte)).sum::<f64>() / bytes.len() as f64;
            assert!(
                (mean - light).abs() < 1.0,
                "light of the copy {copy} of {name}: {mean} and {light}"
            );
        }
    }
}

#[test]
fn moments_have_the_faces_of_the_script() {
    let (finder, folder) = (Finder::new().unwrap(), tempfile::tempdir().unwrap());
    for (n, script) in script().moments.iter().enumerate() {
        let moment = material().join(format!("moments/s02-{}.jpg", n + 1));
        let known = finder
            .prepare_moment(&moment, &folder.path().join("moment.jpg"))
            .unwrap();
        assert_eq!(
            known.face.is_some(),
            script.face.is_some(),
            "moment {}",
            n + 1
        );
        if let (Some(face), Some(expected)) = (known.face, script.face) {
            assert!(shared(&face, expected) > 0.85);
        }
        assert!((known.contrast - script.contrast).abs() < 1.0 && known.look.len() == 40);
    }
}

#[test]
fn the_copies_are_written_and_a_bad_file_has_its_trouble() {
    use trochlea_core::Trouble;
    let (finder, folder) = (Finder::new().unwrap(), tempfile::tempdir().unwrap());
    let known = finder
        .prepare(&material().join("stills/s02.jpg"), folder.path())
        .unwrap();
    for (name, size) in [
        ("night", known.size),
        ("lit", known.size),
        ("gone", known.size),
        ("glow", (32, 18)),
    ] {
        let copy = image::open(folder.path().join(format!("{name}.jpg"))).unwrap();
        assert_eq!((copy.width(), copy.height()), size, "{name}");
    }
    let bad = folder.path().join("bad.jpg");
    fs::write(&bad, b"no picture").unwrap();
    assert!(matches!(
        finder.prepare(&bad, folder.path()),
        Err(Trouble::Changed { .. })
    ));
    let missing = finder.prepare(&folder.path().join("missing.jpg"), folder.path());
    assert!(matches!(missing, Err(Trouble::Disk { .. })));
    let nowhere = finder.prepare(
        &material().join("stills/s02.jpg"),
        Path::new("/nowhere/at/all"),
    );
    assert!(matches!(nowhere, Err(Trouble::Disk { .. })));
}
