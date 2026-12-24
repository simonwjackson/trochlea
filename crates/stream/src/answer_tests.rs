use super::*;
use serde_json::json;

fn now() -> Timestamp {
    "2026-12-24T03:00:00Z".parse().unwrap()
}

fn printed(formats: &serde_json::Value) -> String {
    formats.to_string()
}

fn sound(id: &str, codec: &str, preference: i32, rate: f64) -> serde_json::Value {
    json!({"format_id": id, "url": format!("https://m.invalid/{id}"), "protocol": "https", "vcodec": "none",
        "acodec": codec, "language": "xx", "language_preference": preference, "tbr": rate})
}

fn picture(id: &str, codec: &str, width: u32, height: u32) -> serde_json::Value {
    json!({"format_id": id, "url": format!("https://m.invalid/{id}?expire=1798096378&x=1"), "protocol": "https",
        "vcodec": codec, "acodec": "none", "width": width, "height": height, "fps": 29.97, "dynamic_range": "SDR"})
}

#[test]
fn the_material_gives_three_pictures_and_the_original_sound() {
    let all: serde_json::Value =
        serde_json::from_str(include_str!("../../../tests/material/yt-dlp/found.json")).unwrap();
    let read = read(&printed(&all["formats"]), now()).unwrap();
    let ids: Vec<_> = (read.stream.pictures.iter())
        .map(|picture| (picture.id.as_str(), picture.codec, picture.lines()))
        .collect();
    assert_eq!(
        ids,
        [
            ("137", Codec::H264, 1080),
            ("248", Codec::Vp9, 1080),
            ("399", Codec::Av1, 1080)
        ]
    );
    let sound = read.stream.sound.unwrap();
    assert_eq!(
        (sound.id.as_str(), sound.language.as_deref()),
        ("251-1", Some("en-US"))
    );
    assert_eq!(read.stream.expires.as_second(), 1_798_096_378);
    assert_eq!(read.ready, now());
    let Address::Web { agent, .. } = sound.address else {
        panic!("not on the web")
    };
    assert_eq!(agent.as_deref(), Some("invented"));
}

#[test]
fn a_dub_is_never_taken_even_when_it_is_better() {
    let formats = json!([
        picture("399", "av01.0.08M.08", 1920, 1080),
        sound("251-0", "opus", -1, 160.0),
        sound("140-1", "mp4a.40.2", 10, 129.0),
        sound("250-1", "opus", 10, 60.0),
        sound("251-drc", "opus", 10, 150.0),
    ]);
    let stream = read(&printed(&formats), now()).unwrap().stream;
    assert_eq!(stream.sound.unwrap().id, "250-1", "Opus before AAC");
}

#[test]
fn what_the_player_cannot_take_is_left_out() {
    let mut bright = picture("337", "vp09.02.51.10", 1920, 1080);
    bright["dynamic_range"] = json!("HDR10");
    let mut locked = picture("1", "avc1.64", 1920, 1080);
    locked["has_drm"] = json!(true);
    let mut pieces = picture("2", "avc1.64", 1920, 1080);
    pieces["protocol"] = json!("m3u8_native");
    let formats = json!([
        bright,
        locked,
        pieces,
        picture("3", "av01.0.12M.10", 1920, 1080),
        picture("4", "vp9.2", 1920, 1080),
        picture("5", "hev1.1", 1920, 1080),
        picture("399-sr", "av01.0.08M.08", 1920, 1080),
        picture("248", "vp9", 1080, 1920),
    ]);
    let stream = read(&printed(&formats), now()).unwrap().stream;
    let ids: Vec<_> = stream.pictures.iter().map(|picture| &picture.id).collect();
    assert_eq!(ids, ["248"]);
    assert_eq!(
        (stream.pictures[0].lines(), stream.pictures[0].frames),
        (1080, 30)
    );
    assert!(stream.sound.is_none(), "a silent video is a video");
}

#[test]
fn an_old_video_has_picture_and_sound_in_one_file() {
    let mut both = picture("18", "avc1.42001E", 640, 360);
    both["acodec"] = json!("mp4a.40.2");
    let stream = read(&printed(&json!([both])), now()).unwrap().stream;
    assert_eq!(stream.sound.unwrap().address, stream.pictures[0].address);
    // And it is not taken when there is something better.
    let formats = json!([
        both,
        picture("160", "avc1.4D400C", 256, 144),
        sound("251", "opus", -1, 100.0)
    ]);
    let stream = read(&printed(&formats), now()).unwrap().stream;
    assert_eq!(
        (stream.pictures.len(), stream.pictures[0].id.as_str()),
        (1, "160")
    );
    assert_eq!(stream.sound.unwrap().id, "251");
}

#[test]
fn an_address_that_youtube_holds_back_says_so() {
    let mut late = picture("399", "av01.0.08M.08", 1920, 1080);
    late["available_at"] = json!(now().as_second() + 6);
    assert_eq!(
        read(&printed(&json!([late])), now())
            .unwrap()
            .ready
            .as_second(),
        now().as_second() + 6
    );
}

#[test]
fn an_unknown_shape_is_no_stream_and_no_crash() {
    for text in [
        "",
        "NA",
        "[]",
        "null",
        "{\"formats\": 1}",
        "[{\"format_id\": \"x\"}]",
    ] {
        assert_eq!(read(text, now()), None, "{text}");
    }
}
