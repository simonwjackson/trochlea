use super::*;

use trochlea_stream::{Address, Codec};

fn picture(id: &str, codec: Codec, width: u32, height: u32) -> Picture {
    Picture {
        id: id.to_owned(),
        address: Address::File("/nowhere".into()),
        codec,
        width,
        height,
        frames: 30,
    }
}

fn all() -> Vec<Picture> {
    let sizes = [
        (1280, 720, "720"),
        (1920, 1080, "1080"),
        (2560, 1440, "1440"),
    ];
    let codecs = [(Codec::H264, "h"), (Codec::Vp9, "v"), (Codec::Av1, "a")];
    sizes
        .iter()
        .flat_map(|(width, height, lines)| {
            codecs.iter().map(move |(codec, name)| {
                picture(&format!("{name}{lines}"), *codec, *width, *height)
            })
        })
        .collect()
}

fn chosen(pictures: &[Picture], lines: u32, decoders: &Decoders) -> String {
    let (picture, _) = choose(pictures, Quality { lines }, decoders).unwrap();
    picture.id.clone()
}

fn chip(name: &str) -> bool {
    name.starts_with("v4l2")
}

fn chip_without_av1(name: &str) -> bool {
    matches!(name, "vavp9dec" | "vah264dec" | "dav1ddec" | "avdec_h264")
}

fn processor(name: &str) -> bool {
    matches!(name, "dav1ddec" | "avdec_vp9" | "avdec_h264")
}

#[test]
fn the_smallest_that_the_chip_decodes_is_taken_at_1080_lines() {
    let quality = Quality::default().lines;
    for (exists, expected) in [
        (chip as fn(&str) -> bool, "a1080"),
        (chip_without_av1, "v1080"),
        (processor, "a1080"),
    ] {
        assert_eq!(chosen(&all(), quality, &Decoders::with(exists)), expected);
    }
}

#[test]
fn a_wish_sets_the_most_and_an_impossible_one_gets_the_nearest() {
    let decoders = Decoders::with(chip);
    assert_eq!(chosen(&all(), 1440, &decoders), "a1440");
    assert_eq!(chosen(&all(), 1000, &decoders), "a720");
    assert_eq!(
        chosen(&all(), 144, &decoders),
        "a720",
        "nothing is that small"
    );
    assert_eq!(lines(&all(), &decoders), [1440, 1080, 720]);
}

#[test]
fn an_upright_video_has_the_lines_of_its_short_side() {
    let upright = [
        picture("small", Codec::Av1, 720, 1280),
        picture("large", Codec::Av1, 1080, 1920),
    ];
    assert_eq!(chosen(&upright, 1080, &Decoders::with(chip)), "large");
}

#[test]
fn what_nothing_decodes_is_not_offered() {
    let decoders = Decoders::with(|_| false);
    assert!(choose(&all(), Quality::default(), &decoders).is_none());
    assert!(lines(&all(), &decoders).is_empty());
}
