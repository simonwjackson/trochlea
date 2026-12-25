//! A sheet that looks only at the rows that matter, against the same sheet when it looks at all of them.

use super::*;
use crate::{
    look::{Area, Face, Picture},
    scale::{Scale, Window},
    shelf::Rule,
    under::Says,
    video::{Known, Listed, Shape, State, Video},
};

/// Numbers that look thrown, but are the same every time.
struct Dice(u64);

impl Dice {
    /// From 0 to 1.
    fn throw(&mut self) -> f64 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 33) as f64 / f64::from(1u32 << 31)
    }

    fn between(&mut self, low: f64, high: f64) -> f64 {
        low + (high - low) * self.throw()
    }

    fn area(&mut self, wide: (f64, f64), high: (f64, f64)) -> Area {
        let (wide, high) = (self.between(wide.0, wide.1), self.between(high.0, high.1));
        let (left, top) = (self.between(0.0, 1.0 - wide), self.between(0.0, 1.0 - high));
        Area {
            left,
            top,
            right: left + wide,
            bottom: top + high,
        }
    }

    fn picture(&mut self) -> Picture {
        let face = |dice: &mut Self| {
            let area = dice.area((0.1, 0.25), (0.25, 0.5));
            Face {
                area,
                eyes: area.top + 0.4 * (area.bottom - area.top),
            }
        };
        let (faces, words) = ((self.throw() * 3.0) as usize, (self.throw() * 5.0) as usize);
        Picture {
            // Some are nearly square, as old films are.
            size: (if self.throw() < 0.3 { 960 } else { 1280 }, 720),
            faces: (0..faces).map(|_| face(self)).collect(),
            words: (0..words)
                .map(|_| self.area((0.1, 0.8), (0.06, 0.2)))
                .collect(),
            middle: (self.between(0.3, 0.7), self.between(0.3, 0.7)),
            own: Area {
                left: 0.0,
                top: 0.0,
                right: 1.0,
                bottom: 1.0,
            },
            matters: (0..576).map(|_| (self.throw() * 99.0) as u8).collect(),
        }
    }

    fn video(&mut self) -> Known {
        const WORDS: [&str; 9] = [
            "why",
            "harbor",
            "clocks",
            "never",
            "tell",
            "of",
            "salt",
            "engineering",
            "a",
        ];
        let words = 3 + (self.throw() * 12.0) as usize;
        let title: Vec<&str> = (0..words)
            .map(|_| WORDS[(self.throw() * 9.0) as usize])
            .collect();
        Known::listed(Listed {
            shape: Shape {
                title: title.join(" "),
                who: "The Drafting Floor, today".to_owned(),
                why: if self.throw() < 0.5 {
                    "↗ Following".to_owned()
                } else {
                    String::new()
                },
                act: "31:05".to_owned(),
                refuse: Some("Put away".to_owned()),
                state: State::Plain,
                picture: self.picture(),
            },
            says: Says::default(),
        })
    }
}

#[test]
fn a_sheet_that_looks_at_few_rows_is_the_same_as_one_that_looks_at_all() {
    let (mut looked, mut rows) = (0, 0);
    for seed in 0..8u64 {
        let mut dice = Dice(seed * 7919 + 1);
        let known: Vec<Known> = (0..20).map(|_| dice.video()).collect();
        for (width, height, large) in [
            (995.0, 450.0, 1.0),
            (1280.0, 800.0, 1.0),
            (1280.0, 400.0, 1.5),
        ] {
            let window = Window {
                large,
                ..Window::new(width, height)
            };
            let scale = Scale::of(&window);
            let rule = Rule::of(&scale, false);
            let count = rule.sheet().min(known.len());
            let videos: Vec<Video> = known[..count]
                .iter()
                .map(|known| Video::of(known, &scale))
                .collect();
            let draft = rule.draft(&scale, &videos, true, Care::Full);
            let ((few, course), (all, _)) = (
                Lights::follow(draft.clone(), false),
                Lights::follow(draft, true),
            );
            let what = format!("sheet {seed} at {width} x {height}");
            assert!(
                (few.draft.extra - all.draft.extra).abs() < 1e-6,
                "{what}: {} for {}",
                few.draft.extra,
                all.draft.extra
            );
            assert_eq!(few.draft.caps, all.draft.caps, "{what}");
            for (few, all) in few.work.held.iter().zip(&all.work.held) {
                let away = [
                    few.x - all.x,
                    few.place.top - all.place.top,
                    few.place.width - all.place.width,
                ];
                assert!(
                    away.iter().all(|by| by.abs() < 1e-6) && few.small == all.small,
                    "{what}: {few:?} for {all:?}"
                );
            }
            let count = few.draft.rows.len();
            looked += course.known[..count].iter().filter(|known| **known).count();
            rows += count;
        }
    }
    // Else all this would be for nothing.
    assert!(looked * 2 < rows, "looked at {looked} of {rows} rows");
}
