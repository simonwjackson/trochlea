//! What his hand, the mouse and the keys do. Every press goes through the window, at the place where the layout says it is.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::time::Duration;

use common::{Evening, SIZES, invented};
use slint::platform::Key;
use trochlea_core::Trouble;
use trochlea_screens::{
    layout::Window,
    list::{Listed, list},
    messages::{
        Ask, Deed, Length, Link, Listing, More, Outside, Page, Search, Setting, Tell, Today,
    },
    pages::{Act, Place, View},
    pieces::{Press, Rect},
    say::{Said, say},
};

const PHONE: (&str, f32, f32, f64, f64) = SIZES[0];
const DESKTOP: (&str, f32, f32, f64, f64) = SIZES[2];

/// What stands there now, laid out as the window has it.
fn listed(evening: &Evening) -> Listed<Act> {
    let View::List { content, lit } = evening.pages.shown(&common::now()).view else {
        panic!("this is no list");
    };
    list(&content, &evening.window(), lit)
}

fn said(evening: &Evening) -> Said<Act> {
    let View::Saying(saying) = evening.pages.shown(&common::now()).view else {
        panic!("this is no page of words");
    };
    say(&saying, &evening.window())
}

fn middle(rect: Rect) -> (f32, f32) {
    let Rect {
        x,
        y,
        width,
        height,
    } = rect;
    ((x + width / 2.0) as f32, (y + height / 2.0) as f32)
}

fn named<'a>(presses: &'a [Press<Act>], text: &str) -> &'a Press<Act> {
    presses
        .iter()
        .find(|press| press.text == text)
        .unwrap_or_else(|| panic!("no word “{text}”"))
}

fn at_new(evening: &mut Evening) {
    evening.act(Act::Go(Place::New));
    evening.tell(Tell::New(invented::new()));
    evening.asks();
}

/// A tap on a row: `pages` hears of it too, so that the test knows what stands there.
fn tap_row(evening: &mut Evening, row: usize) {
    let at = &listed(evening).rows[row];
    let y = at.y + at.height / 2.0 - evening.screens.rolled();
    evening.hands.tap(120.0, y as f32);
    evening.pages.light(row);
}

#[test]
fn a_tap_moves_the_light_and_the_row_stays_under_the_finger() {
    let mut evening = Evening::new();
    evening.size(PHONE);
    at_new(&mut evening);
    // The open row above closes, and that is 270 px. The page rolls with it as far as it can.
    evening.hands.scroll(120.0, 500.0, 420.0);
    let before = listed(&evening).rows[9].y - evening.screens.rolled();
    tap_row(&mut evening, 9);
    let after = listed(&evening).rows[9].y - evening.screens.rolled();
    assert!((before - after).abs() < 1.5, "from {before} to {after}");
    assert!(evening.misplaced().is_empty(), "{:?}", evening.misplaced());
    assert_eq!(evening.asks(), []);
}

#[test]
fn what_the_light_opens_is_in_sight() {
    let mut evening = Evening::new();
    evening.size(PHONE);
    at_new(&mut evening);
    tap_row(&mut evening, 10);
    let listed = listed(&evening);
    let shot = listed.shot.as_ref().unwrap();
    let end = shot
        .presses
        .iter()
        .map(|press| press.middle)
        .fold(0.0, f64::max);
    assert!(end - evening.screens.rolled() < listed.bottom, "{end}");
}

#[test]
fn d33_more_adds_rows_and_the_list_stays_where_he_rolled_it() {
    let mut evening = Evening::new();
    evening.size(PHONE);
    evening.act(Act::Go(Place::New));
    let Listing::Rows { mut rows, .. } = invented::new() else {
        unreachable!()
    };
    evening.tell(Tell::New(Listing::Rows {
        rows: rows.clone(),
        more: More::There,
    }));
    evening.asks();
    evening.hands.scroll(120.0, 500.0, 5000.0);
    let rolled = evening.screens.rolled();
    let more = listed(&evening).more.unwrap().hit();
    let (x, y) = middle(more);
    evening.hands.click(x, y - rolled as f32);
    assert_eq!(evening.asks(), [Ask::More(Page::New)]);
    evening.tell(Tell::New(Listing::Rows {
        rows: rows.clone(),
        more: More::Looking,
    }));
    rows.extend((20..24).map(|number| invented::row(number, invented::ago(13, 1))));
    evening.tell(Tell::New(Listing::Rows {
        rows,
        more: More::End,
    }));
    assert!(
        (evening.screens.rolled() - rolled).abs() < 1.0,
        "from {rolled} to {}",
        evening.screens.rolled()
    );
    assert!(evening.misplaced().is_empty(), "{:?}", evening.misplaced());
}

#[test]
fn the_light_asks_for_a_picture_that_is_missing() {
    let mut evening = Evening::new();
    evening.size(PHONE);
    evening.act(Act::Go(Place::New));
    let mut rows = vec![
        invented::row(1, invented::ago(0, 1)),
        invented::row(2, invented::ago(0, 2)),
    ];
    rows[1].picture = None;
    evening.tell(Tell::New(Listing::Rows {
        rows,
        more: More::End,
    }));
    evening.asks();
    tap_row(&mut evening, 1);
    let id = invented::video(2).id;
    assert_eq!(evening.asks(), [Ask::Picture(id.clone())]);
    let dark = evening.look();
    evening.tell(Tell::Picture(id, invented::picture("s07")));
    assert_eq!(evening.asks(), []);
    assert!(dark != evening.look(), "nothing changed on the screen");
}

#[test]
fn play_and_the_words_beside_it_can_be_pressed() {
    let mut evening = Evening::new();
    for size in SIZES {
        evening.begin();
        evening.size(size);
        at_new(&mut evening);
        let shot = listed(&evening).shot.unwrap();
        let (x, y) = middle(shot.plate.rect);
        evening.hands.click(x, y);
        assert_eq!(
            evening.asks(),
            [Ask::Watch(invented::video(0))],
            "{}",
            size.0
        );
        evening.leaves_the_video();
        let (x, y) = middle(named(&shot.presses, "Following").hit());
        evening.hands.click(x, y);
        let channel = invented::video(0).channel;
        assert_eq!(evening.asks(), [Ask::Do(Deed::Unfollow(channel.clone()))]);
        let (x, y) = middle(named(&shot.presses, "The Drafting Floor").hit());
        evening.hands.click(x, y);
        assert_eq!(evening.asks(), [Ask::Show(Page::Channel(channel.id))]);
    }
}

#[test]
fn r2_a_swipe_puts_a_row_away_and_undo_brings_it_back() {
    let deed = Deed::PutAway(invented::video(2).id);
    let mut evening = Evening::new();
    // A list holds back a press for 100 ms, and takes a finger that goes 8 px down for one that rolls it. A thumb swipes
    // quickly, and in an arc.
    for time in [60, 180, 400].map(Duration::from_millis) {
        for by in [(-180.0, 0.0), (180.0, 9.0), (-180.0, 40.0), (-150.0, -30.0)] {
            evening.begin();
            evening.size(PHONE);
            at_new(&mut evening);
            let row = listed(&evening).rows[2].y as f32 + 5.0;
            evening.hands.sweep((240.0, row), by, time);
            assert_eq!(
                evening.asks(),
                [Ask::Do(deed.clone())],
                "{by:?} in {time:?}"
            );
        }
    }
    evening.begin();
    evening.size(PHONE);
    at_new(&mut evening);
    let row = listed(&evening).rows[2].y as f32 + 5.0;
    evening
        .hands
        .drag((240.0, row), (-150.0, 3.0), Duration::from_millis(200));
    assert_eq!(evening.asks(), [Ask::Do(deed.clone())], "with the mouse");
    // The app tells the page without it. It stands there still, with a way back.
    evening.pages.swipe(2);
    let Listing::Rows { mut rows, more } = invented::new() else {
        unreachable!()
    };
    rows.remove(2);
    evening.tell(Tell::New(Listing::Rows { rows, more }));
    let shot = listed(&evening).shot.unwrap();
    assert_eq!(shot.plate.text, "Undo");
    let (x, y) = middle(shot.plate.rect);
    evening.hands.click(x, y);
    assert_eq!(evening.asks(), [Ask::Undo(deed)]);
}

#[test]
fn a_swipe_on_the_picture_in_the_light_puts_that_video_away() {
    let deed = Deed::PutAway(invented::video(0).id);
    let mut evening = Evening::new();
    for size in SIZES {
        evening.begin();
        evening.size(size);
        at_new(&mut evening);
        let (x, y) = middle(listed(&evening).shot.unwrap().panel);
        evening
            .hands
            .sweep((x, y), (-120.0, 4.0), Duration::from_millis(90));
        assert_eq!(evening.asks(), [Ask::Do(deed.clone())], "{}", size.0);
    }
}

#[test]
fn a_finger_that_rolls_the_list_or_slips_puts_nothing_away() {
    let mut evening = Evening::new();
    let moves = [
        ((20.0, -260.0), true),
        ((-90.0, -90.0), true),
        ((-30.0, 2.0), false),
    ];
    for (by, rolls) in moves {
        evening.begin();
        evening.size(PHONE);
        at_new(&mut evening);
        let row = listed(&evening).rows[8].y as f32;
        evening
            .hands
            .sweep((240.0, row), by, Duration::from_millis(200));
        assert_eq!(evening.asks(), [], "{by:?}");
        let rolled = evening.screens.rolled();
        assert_eq!(rolled > 20.0, rolls, "{by:?}: {rolled}");
    }
}

#[test]
fn a_mouse_that_only_passes_puts_nothing_away() {
    let mut evening = Evening::new();
    evening.size(PHONE);
    at_new(&mut evening);
    let row = listed(&evening).rows[2].y as f32 + 5.0;
    evening.hands.move_to(20.0, row);
    evening.hands.settle();
    evening.hands.move_to(460.0, row + 3.0);
    evening.hands.settle();
    // Out of the list, over the tools.
    evening.hands.move_to(470.0, 1040.0);
    evening.hands.settle();
    assert_eq!(evening.asks(), []);
}

#[test]
fn a_swipe_does_nothing_where_there_is_nothing_to_put_away() {
    let mut evening = Evening::new();
    evening.size(PHONE);
    evening.act(Act::Go(Place::History));
    evening.tell(Tell::History(invented::history()));
    evening.asks();
    let row = listed(&evening).rows[2].y as f32 + 5.0;
    evening
        .hands
        .sweep((240.0, row), (-150.0, 3.0), Duration::from_millis(120));
    assert_eq!(evening.asks(), []);
}

#[test]
fn d31_a_video_leaves_the_history_only_after_a_second_press() {
    let mut evening = Evening::new();
    evening.size(PHONE);
    evening.act(Act::Go(Place::History));
    evening.tell(Tell::History(invented::history()));
    evening.asks();
    let id = invented::video(3).id;
    let remove = named(&listed(&evening).shot.unwrap().presses, "Remove").hit();
    let (x, y) = middle(remove);
    evening.hands.click(x, y);
    assert_eq!(evening.asks(), [], "the first press only asks");
    // After five seconds it is "Remove" again, and a press asks again.
    evening.hands.wait(Duration::from_secs(6));
    evening.hands.click(x, y);
    assert_eq!(evening.asks(), []);
    evening.hands.click(x, y);
    assert_eq!(evening.asks(), [Ask::Forget(id)]);
}

#[test]
fn the_mouse_takes_the_light_along_only_where_nothing_jumps() {
    let mut evening = Evening::new();
    evening.size(DESKTOP);
    at_new(&mut evening);
    let row = listed(&evening).rows[4].y as f32 + 4.0;
    evening.hands.move_to(300.0, row);
    evening.hands.settle();
    evening.pages.light(4);
    assert!(evening.misplaced().is_empty(), "{:?}", evening.misplaced());

    evening.begin();
    evening.size(PHONE);
    at_new(&mut evening);
    let row = listed(&evening).rows[4].y as f32 + 4.0;
    evening.hands.move_to(120.0, row);
    evening.hands.settle();
    assert!(
        evening.misplaced().is_empty(),
        "the light must stay: {:?}",
        evening.misplaced()
    );
}

#[test]
fn the_keys_move_the_light_and_enter_plays() {
    let mut evening = Evening::new();
    evening.size(DESKTOP);
    at_new(&mut evening);
    for key in [Key::DownArrow, Key::DownArrow, Key::DownArrow, Key::UpArrow] {
        evening.hands.key(key);
    }
    evening.hands.key(Key::Return);
    assert_eq!(evening.asks(), [Ask::Watch(invented::video(2))]);
    evening.leaves_the_video();
    // Tab goes to Play, to the channel, and to the word beside it.
    for _ in 0..3 {
        evening.hands.key(Key::Tab);
    }
    evening.hands.key(Key::Return);
    let channel = invented::video(2).channel;
    assert_eq!(evening.asks(), [Ask::Do(Deed::Unfollow(channel))]);
    evening.hands.key(Key::Escape);
    evening.act(Act::Go(Place::New));
    assert_eq!(
        evening.asks(),
        [Ask::Show(Page::New)],
        "he was on the first page"
    );
}

#[test]
fn he_writes_what_he_looks_for_and_only_enter_asks_youtube() {
    let mut evening = Evening::new();
    evening.size(PHONE);
    evening.act(Act::Go(Place::Search));
    evening.hands.write("maps");
    assert_eq!(evening.asks(), []);
    evening.hands.key(Key::Return);
    let mut search = Search {
        words: "maps".to_owned(),
        ..Search::default()
    };
    assert_eq!(evening.asks(), [Ask::Show(Page::Search(search.clone()))]);
    evening.pages.typed("maps");
    evening.pages.enter();
    evening.tell(Tell::Found(search.clone(), invented::found()));
    assert!(evening.misplaced().is_empty(), "{:?}", evening.misplaced());
    evening.asks();

    // A tap on "Any length" opens the choices in its place.
    let filters = listed(&evening).head.filters;
    let (x, y) = middle(filters[1].press.hit());
    evening.hands.click(x, y);
    evening.pages.press(
        Act::Open(trochlea_screens::pages::Filter::Length),
        &common::now(),
    );
    assert_eq!(evening.asks(), []);
    let open = listed(&evening).head.filters;
    let long = open
        .iter()
        .find(|word| word.press.text == "Over 20 min")
        .unwrap();
    let (x, y) = middle(long.press.hit());
    evening.hands.click(x, y);
    let old = search.clone();
    search.length = Some(Length::Over20Minutes);
    assert_eq!(evening.asks(), [Ask::Show(Page::Search(search.clone()))]);

    // The answer to the search before comes too late, and is dropped.
    evening
        .pages
        .press(Act::Length(Some(Length::Over20Minutes)), &common::now());
    let empty = evening.look();
    evening.tell(Tell::Found(old, invented::found()));
    assert!(empty == evening.look(), "the screen looks different");
}

#[test]
fn a_switch_asks_and_shows_what_it_is_told() {
    let mut evening = Evening::new();
    evening.size(PHONE);
    evening.act(Act::Go(Place::Settings));
    evening.tell(Tell::Settings(invented::settings()));
    evening.asks();
    let said = said(&evening);
    let on = said
        .cells
        .iter()
        .find(|cell| cell.label == "Quiet mode: On")
        .unwrap();
    let (x, y) = middle(on.hit());
    let before = evening.look();
    evening.hands.click(x, y + said.scale.top as f32);
    assert_eq!(evening.asks(), [Ask::Change(Setting::Quiet(true))]);
    // It does not pretend: only the app knows whether that was saved.
    assert!(before == evening.look(), "the screen looks different");
    let mut now = invented::settings();
    now.quiet = true;
    evening.tell(Tell::Settings(now));
    assert!(before != evening.look(), "nothing changed on the screen");
}

#[test]
fn a_way_back_finds_the_page_as_he_left_it() {
    let mut evening = Evening::new();
    evening.size(PHONE);
    at_new(&mut evening);
    evening.hands.scroll(120.0, 500.0, 300.0);
    let rolled = evening.screens.rolled();
    assert!(rolled > 100.0);
    let left = evening.look();
    let channel = invented::channel("Egg and Gold Leaf");
    evening.act(Act::Go(Place::Channel(channel.id.clone())));
    evening.tell(Tell::Channel {
        channel,
        follows: false,
        videos: invented::of_a_channel(),
    });
    assert!(
        evening.screens.rolled() < 1.0,
        "a new page begins at its top"
    );
    // The arrow at the foot.
    evening.hands.click(24.0, 1075.0 - 17.0 - 24.0);
    assert!((evening.screens.rolled() - rolled).abs() < 1.0);
    assert!(left == evening.look(), "the screen looks different");
    // By a tool it is the same, and the light stands where it stood.
    evening.act(Act::Go(Place::Settings));
    evening.act(Act::Go(Place::New));
    assert!(left == evening.look(), "the screen looks different");
}

#[test]
fn the_tools_lead_everywhere_from_everywhere() {
    let mut evening = Evening::new();
    for size in SIZES {
        evening.begin();
        evening.size(size);
        evening.tell(Tell::Today(Today::NothingToStartFrom));
        let scale = said(&evening).scale;
        let y = (scale.height - scale.bottom - 24.0) as f32;
        let first = (scale.width - scale.pad + 13.0 - 4.0 * 48.0 + 24.0) as f32;
        for (i, page) in [
            (1.0, Page::New),
            (2.0, Page::History),
            (3.0, Page::Settings),
        ] {
            evening.hands.click(first + 48.0 * i, y);
            assert_eq!(evening.asks(), [Ask::Show(page)], "{}", size.0);
        }
    }
}

#[test]
fn a_damaged_library_offers_a_new_beginning_and_a_full_disk_does_not() {
    let mut evening = Evening::new();
    evening.size(PHONE);
    evening.tell(Tell::Library(Trouble::LibraryDamaged));
    let page = said(&evening);
    let plate = page.plate.as_ref().unwrap();
    let (x, y) = middle(plate.rect);
    evening.hands.click(x, y + page.scale.top as f32);
    assert_eq!(evening.asks(), [Ask::BeginAgain]);
    let folder = std::path::PathBuf::from("/home/ada/.local/share/trochlea/damaged-2026-12-24");
    evening.tell(Tell::BeganAgain {
        folder: Some(folder),
    });
    let page = said(&evening);
    let words: String = page
        .words
        .iter()
        .flat_map(|words| words.lines.clone())
        .collect();
    assert!(words.contains("damaged-2026-12-24"), "{words}");
    let (x, y) = middle(named(&page.presses, "Open the folder").hit());
    evening.hands.click(x, y + page.scale.top as f32);
    assert_eq!(evening.asks(), [Ask::Open(Outside::LibraryFolder)]);

    evening.tell(Tell::Library(Trouble::Disk {
        why: "no space".to_owned(),
    }));
    let page = said(&evening);
    assert!(page.plate.is_none() && page.presses.is_empty() && page.cells.is_empty());
}

#[test]
fn one_small_line_goes_by_itself() {
    let mut evening = Evening::new();
    evening.size(DESKTOP);
    at_new(&mut evening);
    let before = evening.look();
    evening.screens.tell(Tell::NotDone(Trouble::Disk {
        why: "no space".to_owned(),
    }));
    evening.hands.settle();
    assert!(before != evening.look(), "nothing changed on the screen");
    evening.hands.wait(Duration::from_secs(9));
    assert!(before == evening.look(), "the screen looks different");
}

/// Everything that can be pressed on a page, with its word.
fn hits(view: &View, window: &Window) -> Vec<(String, Rect)> {
    let of = |press: &Press<Act>| (press.text.clone(), press.hit());
    match view {
        View::Saying(saying) => {
            let said = say(saying, window);
            let cells = said
                .cells
                .iter()
                .map(|cell| (cell.label.clone(), cell.hit()));
            let plate = said
                .plate
                .iter()
                .map(|plate| (plate.text.clone(), plate.rect));
            said.presses
                .iter()
                .map(of)
                .chain(cells)
                .chain(plate)
                .collect()
        }
        View::List { content, lit } => {
            let listed = list(content, window, *lit);
            let head = listed
                .head
                .follow
                .iter()
                .chain(listed.head.filters.iter().map(|word| &word.press));
            let shot = listed.shot.iter().flat_map(|shot| &shot.presses);
            let end = listed.more.iter().chain(&listed.nothing_act);
            head.chain(shot).chain(end).map(of).collect()
        }
        View::Videos(_) | View::Watching(_) | View::Nothing => Vec::new(),
    }
}

#[test]
fn a_finger_finds_everything_and_never_two_things_at_once() {
    let mut evening = Evening::new();
    let mut wrong = Vec::new();
    for large in [1.0, 1.5] {
        for size in SIZES {
            for page in 0..5 {
                evening.begin();
                evening.size(size);
                evening.large(large);
                match page {
                    0 => at_new(&mut evening),
                    1 => {
                        evening.act(Act::Go(Place::Search));
                        evening.typed("maps");
                        let search = Search {
                            words: "maps".to_owned(),
                            ..Search::default()
                        };
                        evening.tell(Tell::Found(search, invented::found()));
                        evening.act(Act::Open(trochlea_screens::pages::Filter::When));
                    }
                    2 => {
                        evening.act(Act::Go(Place::Settings));
                        evening.tell(Tell::Settings(invented::settings()));
                    }
                    3 => {
                        evening.act(Act::Go(Place::Followed));
                        evening.tell(Tell::Followed(Ok(invented::followed(24))));
                    }
                    _ => evening.tell(Tell::Today(Today::NothingToStartFrom)),
                }
                let shown = evening.pages.shown(&common::now());
                let hits = hits(&shown.view, &evening.window());
                for (i, (text, one)) in hits.iter().enumerate() {
                    if one.width < 43.9 || one.height < 43.9 {
                        wrong.push(format!(
                            "{} at {large}: “{text}” is {:.0} x {:.0}",
                            size.0, one.width, one.height
                        ));
                    }
                    for (other, two) in &hits[i + 1..] {
                        let across = (one.x + one.width).min(two.x + two.width) - one.x.max(two.x);
                        let down = (one.y + one.height).min(two.y + two.height) - one.y.max(two.y);
                        if across > 0.5 && down > 0.5 {
                            wrong.push(format!("{} at {large}: “{text}” and “{other}” share {across:.0} x {down:.0}", size.0));
                        }
                    }
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn d46_more_of_a_playlist_never_leads_him_there() {
    let mut evening = Evening::new();
    evening.size(DESKTOP);
    let place = |evening: &Evening| evening.pages.shown(&common::now()).place;
    evening.tell(Tell::Link(Link::Playlist {
        title: "Maps and How They Lie".to_owned(),
        videos: invented::found(),
    }));
    assert_eq!(place(&evening), Place::Playlist);
    let before = listed(&evening).rows.len();
    // More of it stays on its page, and the same news later leaves him where he is.
    let Listing::Rows { mut rows, more } = invented::found() else {
        panic!("rows")
    };
    rows.push(invented::row(1, invented::ago(3, 0)));
    evening.tell(Tell::Playlist(Listing::Rows { rows, more }));
    assert_eq!(listed(&evening).rows.len(), before + 1);
    evening.act(Act::Back);
    evening.tell(Tell::Playlist(invented::found()));
    assert_eq!(place(&evening), Place::Today);
}

#[test]
fn a_video_without_a_channel_offers_nothing_that_needs_one() {
    let mut evening = Evening::new();
    evening.size(DESKTOP);
    let mut row = invented::row(4, invented::ago(1, 0));
    row.video.channel.name = String::new();
    let video = row.video.clone();
    evening.act(Act::Go(Place::History));
    evening.tell(Tell::History(Listing::Rows {
        rows: vec![row],
        more: More::End,
    }));
    let shot = listed(&evening).shot.unwrap();
    let words: Vec<_> = shot
        .presses
        .iter()
        .map(|press| press.text.as_str())
        .collect();
    assert_eq!(words, ["Remove"]);
    // Over the video it is the same: nobody can be followed, and no page of a channel can be opened.
    evening.act(Act::Watch(video));
    let over = evening.screens.over_the_video();
    let named = |text: &str| over.iter().any(|(word, _)| word == text);
    assert!(
        named("More like this") && !named("Follow") && !named(""),
        "{over:?}"
    );
}
