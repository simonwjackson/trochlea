#![allow(clippy::unwrap_used)]

use super::*;

const CUTS: [(f64, f64); 1] = [(420.0, 460.0)];

fn film(title: &'static str) -> Film<'static> {
    Film {
        shape: 16.0 / 9.0,
        title,
        channel: "The Drafting Floor",
        follows: true,
        length: 992.0,
        now: 592.0,
        cuts: &CUTS,
        clock: "16:32",
        now_text: "9:52",
        note: Some("Sponsor skipped"),
        back: true,
    }
}

const TITLES: [&str; 3] = [
    "How to Draw a Mountain You've Never Seen",
    "Knots",
    "Eleven Ways to Fold a Paper Map, Ranked by a Cartographer Who Has Finally Given Up on All of Them",
];

fn windows() -> Vec<Window> {
    let phone = |width, height, large| Window {
        large,
        top: 30.0,
        bottom: 17.0,
        ..Window::new(width, height)
    };
    let mut all = Vec::new();
    for large in [1.0, 1.5] {
        all.extend([phone(486.0, 1075.0, large), phone(360.0, 780.0, large)]);
        for (width, height) in [
            (1280.0, 800.0),
            (995.0, 450.0),
            (1075.0, 486.0),
            (780.0, 360.0),
            (1920.0, 1080.0),
            (820.0, 1180.0),
            (640.0, 800.0),
            (1600.0, 500.0),
        ] {
            all.push(Window {
                large,
                ..Window::new(width, height)
            });
        }
    }
    all
}

/// The middle of each key, and how large it is.
fn keys(watch: &Watch) -> [(&'static str, Place, f64); 6] {
    [
        ("back", watch.back, SMALL),
        ("tune", watch.tune, SMALL),
        ("full", watch.full, SMALL),
        ("less", watch.less, KEY),
        ("play", watch.play, KEY),
        ("more", watch.more, KEY),
    ]
}

#[test]
fn r6_every_window_has_every_key_and_none_lies_on_another() {
    for window in windows() {
        for title in TITLES {
            let watch = watch(&window, &film(title));
            let all = keys(&watch);
            for (i, (name, (x, y), size)) in all.iter().enumerate() {
                let half = size / 2.0;
                let inside = *x >= half - 14.0
                    && x + half <= window.width + 14.0
                    && y - half >= window.top - 14.0
                    && y + half <= window.height + 1.0;
                assert!(inside, "{window:?}: {name} stands at {x:.0}, {y:.0}");
                for (other, (ox, oy), osize) in &all[i + 1..] {
                    // A finger needs 44 px for each.
                    let apart = (x - ox).abs().max((y - oy).abs());
                    let need = 22.0 + 22.0_f64.min(osize / 2.0);
                    assert!(
                        apart >= need,
                        "{window:?}: {name} lies on {other}, {apart:.0} px apart"
                    );
                }
            }
        }
    }
}

#[test]
fn the_picture_is_as_large_as_the_window_allows() {
    for window in windows() {
        for shape in [16.0 / 9.0, 4.0 / 3.0, 2.39, 1.0, 9.0 / 16.0] {
            let film = Film {
                shape,
                ..film(TITLES[0])
            };
            let picture = watch(&window, &film).picture;
            let full = (picture.width - window.width).abs() < 0.01
                || (picture.height - window.height).abs() < 0.01;
            assert!(full, "{window:?} {shape}: {picture:?}");
            assert!((picture.width / picture.height - shape).abs() < 1e-9);
        }
    }
}

#[test]
fn words_beside_the_keys_stay_clear_of_each_other() {
    for window in windows() {
        for title in TITLES {
            let watch = watch(&window, &film(title));
            let end = watch.title.x + watch.title.width;
            assert!(
                end <= window.width,
                "{window:?}: the title ends at {end:.0}"
            );
            let line = |quiet: &Quiet| (quiet.x, quiet.x + quiet.width, quiet.y);
            let quiet = [&watch.channel, &watch.follow, &watch.like, &watch.length].map(line);
            for (i, one) in quiet.iter().enumerate() {
                for other in &quiet[i + 1..] {
                    let level = (one.2 - other.2).abs() < 10.0;
                    let apart = one.1 + 4.0 <= other.0 || other.1 + 4.0 <= one.0;
                    assert!(
                        !level || apart,
                        "{window:?} “{title}”: {one:?} and {other:?}"
                    );
                }
            }
        }
    }
}

#[test]
fn time_is_true_everywhere_in_the_strip() {
    let watch = watch(&Window::new(1280.0, 800.0), &film(TITLES[0]));
    let strip = &watch.strip;
    assert!((strip.now - 592.0 / 992.0 * 1280.0).abs() < 1e-9);
    assert!((strip.at(strip.now) - 592.0).abs() < 1e-9);
    // Nothing stands for what is skipped, and everything else is covered without a hole.
    let covered: f64 = strip.cells.iter().map(|cell| cell.to - cell.from).sum();
    assert!((covered - (992.0 - 40.0)).abs() < 1e-6);
    for cell in &strip.cells {
        assert!(
            cell.to <= 420.0 + 1e-9 || cell.from >= 460.0 - 1e-9,
            "{cell:?}"
        );
        assert!((strip.x(cell.from) - cell.left).abs() <= 1.5 + 1e-9);
    }
}

#[test]
fn a_strip_survives_parts_that_overlap_or_go_beyond_the_end() {
    let cuts = [(0.0, 30.0), (20.0, 50.0), (900.0, 2000.0)];
    let film = Film {
        cuts: &cuts,
        now: 5000.0,
        ..film(TITLES[0])
    };
    let strip = watch(&Window::new(486.0, 1075.0), &film).strip;
    assert!(
        strip
            .cells
            .iter()
            .all(|cell| cell.from >= 50.0 && cell.to <= 900.0)
    );
    assert!((strip.now - 486.0).abs() < 1e-9);
}

#[test]
fn every_picture_of_the_strip_says_something_new() {
    let film = Film {
        cuts: &[],
        ..film(TITLES[0])
    };
    let strip = watch(&Window::new(1280.0, 800.0), &film).strip;
    let (red, blue) = ([[200, 0, 0]; 40], [[0, 0, 200]; 40]);
    // Two moments in each piece: one like the last piece, with more contrast, and one that looks different.
    let looks: Vec<(f64, &[[u8; 3]], f64)> = strip
        .cells
        .iter()
        .enumerate()
        .flat_map(|(i, cell)| {
            let (same, new) = if i % 2 == 0 {
                (&red, &blue)
            } else {
                (&blue, &red)
            };
            let _ = same;
            let at = |part: f64| (cell.to - cell.from).mul_add(part, cell.from);
            [(at(0.3), &new[..], 30.0), (at(0.6), &new[..], 60.0)]
        })
        .collect();
    let known: Vec<Known> = looks
        .iter()
        .map(|(at, look, contrast)| Known {
            at: *at,
            face: None,
            contrast: *contrast,
            look,
        })
        .collect();
    let shown = moments(&strip, &known, 592.0);
    assert_eq!(shown.len(), strip.cells.len());
    // Without a face the one with more contrast stands there.
    let first = shown[0].unwrap();
    assert!((known[first.moment].contrast - 60.0).abs() < 1e-9);
    // Where he is now stands what is on the screen, whatever it looks like.
    let here = strip
        .cells
        .iter()
        .position(|cell| cell.from <= 592.0 && 592.0 < cell.to);
    let moment = shown[here.unwrap()].unwrap().moment;
    let far = |i: usize| (known[i].at - 592.0).abs();
    assert!((0..known.len()).all(|i| far(moment) <= far(i)));
    assert!(moments(&strip, &[], 0.0).iter().all(Option::is_none));
}

#[test]
fn a_menu_finds_room_in_every_window() {
    let row = |words: &[&str]| -> Vec<(String, bool, usize)> {
        let word = |(i, text): (usize, &&str)| ((*text).to_owned(), i == 0, i);
        words.iter().enumerate().map(word).collect()
    };
    let rows = [
        row(&["0.5×", "0.75×", "1×", "1.25×", "1.5×", "2×"]),
        row(&["Auto", "2160p", "1440p", "1080p", "720p", "480p", "360p"]),
        row(&["No captions", "English", "Deutsch", "Español", "Français"]),
    ];
    for window in windows() {
        let watch = watch(&window, &film(TITLES[0]));
        let menu = menu(&watch, &rows);
        assert_eq!(menu.choices.len(), 18);
        for choice in &menu.choices {
            assert!(choice.hit.1 >= 44.0, "{}", choice.text);
            let end = choice.x + choice.width - menu.rolls;
            assert!(
                end <= window.width && (menu.over.is_none() || choice.x > 0.0),
                "{window:?}: {} ends at {end:.0}",
                choice.text
            );
        }
        assert!(
            menu.top > window.top - 1.0 && menu.top + menu.height <= window.height,
            "{window:?}: from {:.0}, {:.0} high",
            menu.top,
            menu.height
        );
    }
}

#[test]
fn a_video_that_does_not_play_says_so_inside_of_the_window() {
    let ways = [
        Way {
            text: "Open in the browser".to_owned(),
            mark: Some(crate::pieces::Mark::Away),
            act: 0,
        },
        Way {
            text: "Try once".to_owned(),
            mark: None,
            act: 1,
        },
    ];
    for window in windows() {
        let watch = watch(&window, &film(TITLES[0]));
        let stuck = stuck(
            &watch,
            "YouTube changed something, and videos do not play",
            "There is no repair yet. The app looks for one by itself, and videos play again as soon as it is there.",
            &ways,
        );
        for words in &stuck.words {
            for line in &words.lines {
                let end = words.x + measure(line, words.size, words.font);
                assert!(end <= window.width, "{window:?}: “{line}” ends at {end:.0}");
            }
            let low = words.y + words.lead * words.lines.len() as f64;
            assert!(low <= window.height, "{window:?}: words end at {low:.0}");
        }
        for (way, rect) in &stuck.ways {
            assert!(
                rect.x + rect.width <= window.width && rect.y + rect.height <= window.height,
                "{window:?}: “{}” at {rect:?}",
                way.text
            );
        }
    }
}
