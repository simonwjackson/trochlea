//! Our pages of the invented day against those of the design guide's JavaScript, which `guide/day.json` keeps with two
//! decimals: the day at all nine sizes, the same with one to eleven videos, with the largest text, and with some that he
//! refused or that open in the browser. At three sizes these are the numbers of `docs/design/golden.json`.
#![allow(clippy::unwrap_used)]

#[path = "guide/mod.rs"]
mod guide;

use guide::{Difference, differences, shapes, window};
use serde_json::Value;
use trochlea_layout::{Day, Half, Leans, List, Opening, Shown, Side, Stand, Window, crop};

fn known() -> Value {
    serde_json::from_str(include_str!("guide/day.json")).unwrap()
}

fn day(known: &Value) -> Day {
    Day::new(shapes(&known["day"], &known["pictures"]))
}

#[test]
fn every_page_is_the_guides() {
    let known = known();
    let mut wrong = Vec::new();
    let pages = known["pages"].as_array().unwrap();
    assert_eq!(pages.len(), 57);
    for guides in pages {
        let mut videos = match guides["marked"].as_u64() {
            Some(n) => shapes(&known["marked"][n as usize], &known["pictures"]),
            // Pictures full of words: some are shown whole and smaller than their panel.
            None if guides["crowded"] == true => shapes(&known["day"], &known["crowded"]),
            None => shapes(&known["day"], &known["pictures"]),
        };
        videos.truncate(guides["videos"].as_u64().unwrap_or(12) as usize);
        let what = format!(
            "{} with {} videos, {}",
            guides["size"],
            videos.len(),
            guides["marked"]
        );
        let page = Day::new(videos).page(&window(&guides["view"])).unwrap();
        let found = differences(&page, guides, 0.02);
        let said = |one: &Difference| {
            format!(
                "{}: {} for {}, by {:?}",
                one.place, one.ours, one.guides, one.by
            )
        };
        if let Some(first) = found.first() {
            wrong.push(format!(
                "{what}: {} differences, such as {}",
                found.len(),
                said(first)
            ));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn a_page_of_another_window_is_not_the_guides() {
    let known = known();
    let pages = known["pages"].as_array().unwrap();
    let guides = pages
        .iter()
        .find(|page| page["size"] == "1280x800")
        .unwrap();
    let page = day(&known).page(&Window::new(1284.0, 800.0)).unwrap();
    let found = differences(&page, guides, 0.5);
    assert!(found.iter().any(|one| one.place.starts_with("rest")));
    assert!(
        found
            .iter()
            .any(|one| one.place.starts_with("11.above.panels"))
    );
}

#[test]
fn a_tapped_row_stays_under_the_finger_on_a_phone() {
    let known = known();
    let page = day(&known).page(&Window::new(450.0, 995.0)).unwrap();
    let rest = page.rest();
    assert!(page.is_tall() && rest.lit == 0);
    let (scroll, height) = (rest.rows[2] - 300.0, 900.0);
    let next = page.lit(3, Side::Below).unwrap();
    let opening = page.opens(rest, 3, scroll, height).unwrap();
    let on_screen = |rows: &[f64], scroll: f64| rows[next.row] - scroll;
    let picture = &next.panels[3];
    let moved = on_screen(&next.rows, opening.scroll) - on_screen(&rest.rows, scroll);
    let in_sight = picture.y >= opening.scroll && next.zone.1 <= opening.scroll + height;
    assert!(in_sight, "the picture and its words are in sight");
    assert!(moved.abs() < 0.01 || (picture.y - opening.scroll).abs() < 0.01 || moved < 0.0);
    assert!(page.opens(rest, 12, 0.0, height).is_none());
}

#[test]
fn a_window_that_changes_its_size_keeps_its_rows_in_a_quick_page() {
    let known = known();
    let day = day(&known);
    for (width, height) in [(1280.0, 800.0), (450.0, 995.0)] {
        let page = day.page(&Window::new(width, height)).unwrap();
        for by in [-20.0, 7.0, 30.0] {
            let window = Window::new(width + by, height);
            let quick = day.quick(&window, Some(&page)).unwrap();
            let (now, before) = (quick.rest(), page.rest());
            assert_eq!(now.rows.len(), before.rows.len());
            let rows = |stand: &Stand| {
                stand
                    .panels
                    .iter()
                    .map(|panel| panel.row)
                    .collect::<Vec<_>>()
            };
            assert_eq!(rows(now), rows(before));
            for panel in &now.panels {
                let (left, right) = (panel.picture.left, panel.picture.left + panel.picture.width);
                assert!(
                    left < 0.5 && right > panel.width - 0.5,
                    "a picture fills its panel"
                );
                assert!(panel.x > -0.5 && panel.x + panel.width < width + by + 0.5);
            }
        }
        // Without a page to begin with, and for another form of page, there is a quick one too.
        assert!(day.quick(&Window::new(width, height), None).is_some());
        assert!(
            day.quick(&Window::new(height, width), Some(&page))
                .is_some()
        );
    }
}

/// `guide/lists.json`: the lists of `docs/design/golden-lists.json`, and others with more videos, the largest text, and videos
/// that are put away or open in the browser.
#[test]
fn d69_every_list_is_the_guides() {
    let known = known();
    let lists: Value = serde_json::from_str(include_str!("guide/lists.json")).unwrap();
    let lists = lists.as_array().unwrap();
    assert_eq!(lists.len(), 13);
    let mut wrong = Vec::new();
    for (n, guides) in lists.iter().enumerate() {
        let found = guide::lists::differences(guides, &known["pictures"], 0.02);
        if let Some(first) = found.first() {
            wrong.push(format!(
                "list {n}, {}: {} differences, such as {first:?}",
                guides["size"],
                found.len()
            ));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn the_next_load_moves_nothing_and_costs_only_its_own_sheets() {
    let known = known();
    let videos = |n: usize| {
        let row = |i: usize| {
            let mut video = known["day"][i % 12].clone();
            (video["under"], video["age"]) = (video["channel"].clone(), "3 weeks".into());
            video
        };
        guide::lists::videos(&(0..n).map(row).collect(), &known["pictures"])
    };
    for (width, height) in [(450.0, 995.0), (1280.0, 800.0)] {
        let window = Window::new(width, height);
        let mut list = List::default();
        list.add(videos(20));
        let first = list.shelf(&window, true, None);
        let before: Vec<_> = first
            .sheets()
            .iter()
            .map(|sheet| sheet.asleep().clone())
            .collect();
        list.add(videos(20));
        let mut both = list.shelf(&window, true, Some(first));
        assert_eq!(both.shown() % 2, 0);
        for (before, after) in before.iter().zip(both.sheets()) {
            // A sheet that was not full may get more rows, but nothing in it moves.
            for (before, after) in before.panels.iter().zip(&after.asleep().panels) {
                let place =
                    |panel: &Shown| (panel.x, panel.y, panel.width, panel.height, panel.title.y);
                assert_eq!(place(before), place(after));
            }
        }
        // A tap on the second load keeps its row or its picture under the finger.
        let lit = list.light(&mut both, 1, Side::Below).unwrap();
        let (sheet, y) = (lit.sheet, both.tops(Some(&lit)));
        assert_eq!(sheet, 0);
        let (next, opening) = list
            .opens(&mut both, &lit, 25, y[1] - 100.0, height - 100.0)
            .unwrap();
        let (tops, panel) = (both.tops(Some(&next)), &next.stand.panels[next.stand.lit]);
        let top = tops[next.sheet] + panel.y;
        assert!(
            top >= opening.scroll - 0.5 && top < opening.scroll + height,
            "the picture is in sight"
        );
        assert!(list.light(&mut both, 40, Side::Below).is_none());
        let quick = list.quick(&Window::new(width + 7.0, height), true);
        assert_eq!(quick.shown(), both.shown());
    }
}

/// `guide/taps.json`: how the guide rolls a page or a list when a video is tapped.
#[test]
fn a_tap_rolls_the_page_as_the_guide_does() {
    let known = known();
    let taps: Value = serde_json::from_str(include_str!("guide/taps.json")).unwrap();
    let mut wrong = Vec::new();
    let mut check = |what: &str, tap: &Value, opening: Opening| {
        let to = &tap["to"];
        let near = |ours: f64, guides: &Value| (ours - guides.as_f64().unwrap()).abs() < 0.03;
        let side = if opening.side == Side::Above {
            "above"
        } else {
            "below"
        };
        if to["side"] != side
            || !near(opening.scroll, &to["scroll"])
            || !near(opening.beyond, &to["beyond"])
        {
            wrong.push(format!("{what}: {opening:?} for {tap}"));
        }
    };
    let asked = |tap: &Value| {
        let side = if tap["side"] == "above" {
            Side::Above
        } else {
            Side::Below
        };
        let number = |key: &str| tap[key].as_u64().unwrap() as usize;
        (
            number("i"),
            side,
            number("j"),
            tap["scroll"].as_f64().unwrap(),
        )
    };
    let day = day(&known);
    for guides in taps["pages"].as_array().unwrap() {
        let (page, height) = (
            day.page(&window(&guides["view"])).unwrap(),
            guides["height"].as_f64().unwrap(),
        );
        for tap in guides["taps"].as_array().unwrap() {
            let (i, side, j, scroll) = asked(tap);
            let opening = page
                .opens(page.lit(i, side).unwrap(), j, scroll, height)
                .unwrap();
            check(&guides["size"].to_string(), tap, opening);
        }
    }
    for guides in taps["lists"].as_array().unwrap() {
        let mut list = List::default();
        list.add(guide::lists::videos(&guides["given"], &known["pictures"]));
        let mut shelf = list.shelf(&window(&guides["view"]), true, None);
        let height = guides["height"].as_f64().unwrap();
        for tap in guides["taps"].as_array().unwrap() {
            let (i, side, j, scroll) = asked(tap);
            let before = list.light(&mut shelf, i, side).unwrap();
            let (lit, opening) = list.opens(&mut shelf, &before, j, scroll, height).unwrap();
            assert_eq!(lit.stand.side, opening.side);
            check(&format!("list {}", guides["size"]), tap, opening);
        }
    }
    assert!(
        wrong.is_empty(),
        "{} wrong, such as {}",
        wrong.len(),
        wrong[0]
    );
}

/// `guide/shots.json`: the one picture beside a list of words, and waiting pictures full of words.
#[test]
fn one_panel_is_cropped_as_the_guide_does() {
    let known = known();
    let shots: Value = serde_json::from_str(include_str!("guide/shots.json")).unwrap();
    let shots = shots.as_array().unwrap();
    let small = shots.iter().filter(|shot| shot["inside"] == true).count();
    assert!(
        shots.len() == 108 && small > 5,
        "{} and {small}",
        shots.len()
    );
    for shot in shots {
        let number = |key: &str| shot[key].as_f64().unwrap();
        let lit = shot["lit"] == true;
        let pictures = &known[if lit { "pictures" } else { "crowded" }];
        let picture = guide::picture(&pictures[shot["id"].as_str().unwrap()]);
        let leans = Leans {
            left: shot["sl"] == 1,
            right: shot["sr"] == 1,
        };
        let crop = crop(&picture, (number("w"), number("h")), leans, lit);
        let away = [
            crop.width - number("W"),
            crop.left - number("left"),
            crop.top - number("top"),
        ];
        assert!(away.iter().all(|by| by.abs() < 0.02), "{crop:?} for {shot}");
        assert_eq!(shot["inside"], crop.inside, "{shot}");
    }
}

#[test]
fn one_panel_gets_the_crop_that_it_has_on_a_page() {
    let known = known();
    let (day, videos) = (day(&known), shapes(&known["day"], &known["pictures"]));
    let same = |i: usize, panel: &Shown, lit: bool| {
        let crop = crop(
            &videos[i].picture,
            (panel.width, panel.height),
            Leans::default(),
            lit,
        );
        let on_page = panel.picture;
        let away = [
            crop.width - on_page.width,
            crop.left - on_page.left,
            crop.top - on_page.top,
        ];
        assert!(
            away.iter().all(|by| by.abs() < 1e-6),
            "video {i}: {crop:?} for {on_page:?}"
        );
    };
    // Lit, over the full width of a phone.
    let phone = day.page(&Window::new(450.0, 995.0)).unwrap();
    for i in 1..12 {
        same(i, &phone.lit(i, Side::Below).unwrap().panels[i], true);
    }
    // Waiting, where the cut does not touch it and no lit picture is beside it.
    let desktop = day.page(&Window::new(1280.0, 800.0)).unwrap();
    let mut waiting = 0;
    for panels in [&phone.asleep().panels, &desktop.rest().panels] {
        for (i, panel) in panels.iter().enumerate() {
            if panel.row > 0 && !panel.cut_left && !panel.cut_right {
                same(i, panel, false);
                waiting += 1;
            }
        }
    }
    assert!(waiting > 2, "{waiting}");
}

#[test]
fn a_tablet_is_full_and_its_light_stays_on_its_own_side() {
    let known = known();
    let page = day(&known).page(&Window::new(1232.0, 1973.0)).unwrap();
    let (rest, window) = (page.rest(), 1973.0 - 48.0);
    assert!(page.is_tall() && rest.length <= window + 0.5 && rest.length > 0.97 * window);
    for i in 1..12 {
        let stand = page.lit(i, Side::Below).unwrap();
        let (lit, waits) = (&stand.panels[i], stand.place.as_ref().unwrap());
        assert!((lit.width - 0.75 * 1232.0).abs() < 1e-6);
        let edge = if stand.half == Half::Left {
            0.0
        } else {
            1232.0 - lit.width
        };
        assert!((lit.x - edge).abs() < 1e-6);
        assert!(
            lit.width * lit.height > 1.7 * waits.width * waits.height,
            "video {i} hardly grows"
        );
    }
}
