#![allow(clippy::unwrap_used)]

use serde_json::json;

use super::*;

fn now() -> Timestamp {
    "2026-12-24T12:00:00Z".parse().unwrap()
}

fn home() -> Channel {
    Channel {
        id: ChannelId::new("UCinventedchannel0000002").unwrap(),
        name: "The Quiet Kiln".to_owned(),
    }
}

/// A card in the new form, with these rows and this text on its picture.
fn card(id: &str, mark: &str, rows: &serde_json::Value) -> serde_json::Value {
    let rows: Vec<_> = rows
        .as_array()
        .unwrap()
        .iter()
        .map(|row| {
            let parts = row
                .as_array()
                .unwrap()
                .iter()
                .map(|text| json!({ "text": { "content": text } }));
            json!({ "metadataParts": parts.collect::<Vec<_>>() })
        })
        .chain([json!({ "badges": [] })])
        .collect();
    json!({ "lockupViewModel": {
        "contentId": id, "contentType": "LOCKUP_CONTENT_TYPE_VIDEO",
        "contentImage": { "x": { "thumbnailBadgeViewModel": { "text": mark } } },
        "metadata": { "lockupMetadataViewModel": {
            "title": { "content": "A title" },
            "metadata": { "contentMetadataViewModel": { "metadataRows": rows } },
        } },
    } })
}

fn read(node: &serde_json::Value) -> Result<Listed, Trouble> {
    let home = home();
    Reader {
        request: "test",
        now: now(),
        home: Some(&home),
    }
    .list(node)
}

fn one(mark: &str, rows: &serde_json::Value) -> Card {
    read(&json!([card("inv0001cloc", mark, rows)]))
        .unwrap()
        .cards
        .remove(0)
}

#[test]
fn the_rows_are_read_by_what_they_say() {
    let plain = one("12:44", &json!([["90K views", "10 hours ago"]]));
    assert_eq!(
        (plain.video.seconds, plain.playable),
        (Some(764), Playable::Unknown)
    );
    let shared = one(
        "1:02:03",
        &json!([["The Quiet Kiln and Another"], ["9K views", "3 weeks ago"]]),
    );
    assert_eq!(
        (shared.video.seconds, shared.video.channel),
        (Some(3723), home())
    );
    let without_views = one("4:00", &json!([["1 day ago"]]));
    assert!(without_views.came_out.is_some());
}

#[test]
fn a_stream_is_live_coming_or_over() {
    assert_eq!(
        one("LIVE", &json!([["100 watching"]])).playable,
        Playable::No
    );
    let coming = one(
        "Upcoming",
        &json!([["5 waiting", "Scheduled for 12/28/26, 3:00\u{202f}AM"]]),
    );
    assert_eq!(
        (coming.playable, coming.video.seconds),
        (Playable::No, None)
    );
    let over = one("1:21:21", &json!([["186K views", "Streamed 2 days ago"]]));
    assert!(over.video.was_live && over.playable == Playable::Unknown);
}

#[test]
fn a_rounded_age_is_a_span_of_time() {
    let hours = |text: &str| {
        let span = came_out(text, now()).unwrap();
        (
            now().duration_since(span.earliest).as_hours(),
            now().duration_since(span.latest).as_hours(),
        )
    };
    assert_eq!(hours("10 hours ago"), (11, 10));
    assert_eq!(hours("22h ago"), (23, 22));
    assert_eq!(hours("Streamed 1 day ago"), (48, 24));
    assert_eq!(hours("2w ago"), (21 * 24, 14 * 24));
    assert_eq!(hours("9mo ago"), (310 * 24, 252 * 24));
    assert_eq!(hours("Premiered 1y ago"), (732 * 24, 365 * 24));
    for text in [
        "14K",
        "Scheduled for 12/28/26",
        "a long time ago",
        "5 moons ago",
        "99999999999999999999 days ago",
    ] {
        assert_eq!(came_out(text, now()), None, "{text}");
    }
}

#[test]
fn a_length_is_a_length() {
    assert_eq!(length("0:15"), Some(15));
    assert_eq!(length("10:00:00"), Some(36_000));
    for text in ["LIVE", "12", "1:2:3:4", "3:00 AM", "Now: 5", ""] {
        assert_eq!(length(text), None, "{text}");
    }
}

#[test]
fn a_card_that_is_no_video_is_left_out_and_a_broken_list_is_a_change() {
    let mut list = card("PLinventedplaylist", "12 videos", &json!([["x"]]));
    list["lockupViewModel"]["contentType"] = json!("LOCKUP_CONTENT_TYPE_PLAYLIST");
    let good = card("inv0001cloc", "4:00", &json!([["1 day ago"]]));
    assert_eq!(read(&json!([list, good])).unwrap().cards.len(), 1);

    let broken = json!({ "lockupViewModel": { "contentId": "inv0002cloc", "metadata": {} } });
    assert_eq!(read(&json!([good, broken])).unwrap().cards.len(), 1);
    assert!(matches!(
        read(&json!([good, broken, broken])),
        Err(Trouble::Changed { .. })
    ));
}

#[test]
fn a_list_without_a_single_length_is_a_change() {
    let cards: Vec<_> = (0..6)
        .map(|n| card(&format!("inv000{n}cloc"), "", &json!([["1 day ago"]])))
        .collect();
    assert!(matches!(read(&json!(cards)), Err(Trouble::Changed { .. })));
}

#[test]
fn the_next_page_is_the_last_item_of_the_list_with_the_cards() {
    let mark = |token: &str| json!({ "continuationItemRenderer": { "x": { "continuationCommand": { "token": token } } } });
    let node = json!({
        "about": { "contents": [mark("the About panel")] },
        "chips": [{ "chip": { "continuationCommand": { "token": "a sort button" } } }],
        "list": { "contents": [card("inv0001cloc", "4:00", &json!([["1 day ago"]])), mark("the list")] },
    });
    assert_eq!(read(&node).unwrap().next.unwrap().token, "the list");
}
