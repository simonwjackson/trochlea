//! The one picture of a list of words.

use std::path::Path;

use super::{Moment, seen_of};
use crate::{
    ground::{Drawing, FADE, File, Lies, Paint, Piece, Shape, Want},
    layout::{CUT, Pictured},
    pieces::Rect,
};

const BONE: [f32; 3] = [244.0 / 255.0, 240.0 / 255.0, 231.0 / 255.0];
/// The line where the light ends in a half-watched picture.
const NOW: f64 = 3.0;
/// The light around a picture, and what is left of it around one that has none.
const LIGHT: f64 = 0.42;
const NO_LIGHT: f64 = 0.1;
/// How much is left of the waiting copy of a picture that has no light.
const DIM: f64 = 0.8;

/// The copies of a picture.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Files {
    pub night: File,
    pub lit: File,
    /// Without colour, for what he watched.
    pub gone: File,
    pub glow: File,
}

impl Files {
    pub fn of(folder: &Path) -> Self {
        let file = |name: &str| File::new(folder.join(name));
        Self {
            night: file("night.jpg"),
            lit: file("lit.jpg"),
            gone: file("gone.jpg"),
            glow: file("glow.jpg"),
        }
    }
}

/// The picture of the video in the light.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Shot {
    pub files: Files,
    /// `x` and `width` at half its height.
    pub panel: Rect,
    pub leans: (bool, bool),
    pub crop: Pictured,
    /// The height of the whole picture, as a part of its width.
    pub high: f64,
    /// He watched it, or put it away.
    pub dark: bool,
    /// The light reaches only so far, from 0 to 1.
    pub part: Option<f64>,
    /// How far its light falls.
    pub reach: f64,
    /// It rolls with its list, and is seen between these two heights.
    pub rolls: Option<(f64, f64)>,
}

/// The picture that is there, and the one before it that goes.
#[derive(Clone, Debug, Default)]
pub(crate) struct Shots {
    pub on: Option<Shot>,
    pub was: Option<Shot>,
}

impl Shot {
    fn wants(&self, pixels: f64) -> impl Iterator<Item = Want> + '_ {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // Pixels of a screen.
        let width = (self.crop.width * pixels).ceil() as u32;
        let night = self.dark || self.part.is_some();
        [
            Some(&self.files.glow),
            (!self.dark).then_some(&self.files.lit),
            night.then_some(&self.files.night),
        ]
        .into_iter()
        .flatten()
        .map(move |file| Want {
            file: file.clone(),
            width,
        })
    }

    fn draw(&self, strength: f64, rolled: f64, pieces: &mut Vec<Piece>) {
        let up = if self.rolls.is_some() { rolled } else { 0.0 };
        let Rect {
            x,
            y,
            width,
            height,
        } = self.panel;
        let y = y - up;
        let shape = Shape::panel(x, y, width, height, self.leans);
        let lies = Lies {
            left: x + self.crop.left,
            top: y + self.crop.top,
            width: self.crop.width,
        };
        let picture = |file: &File| {
            Piece::new(
                shape,
                Paint::Picture {
                    file: file.clone(),
                    until: Some(self.files.glow.clone()),
                    lies,
                    bright: 1.0,
                },
            )
            .strength(strength)
        };
        let glow = if self.dark { NO_LIGHT } else { LIGHT };
        let around = seen_of(Rect { y, ..self.panel }, lies, self.high);
        pieces.push(
            Piece::glow(self.files.glow.clone(), around, self.reach).strength(glow * strength),
        );
        if self.dark {
            pieces.push(picture(&self.files.night).strength(DIM * strength));
            return;
        }
        let Some(part) = self.part else {
            pieces.push(picture(&self.files.lit));
            return;
        };
        // He stopped here, and here the light ends (D47).
        let lean = CUT * height / 2.0;
        let ends = part.mul_add(width, x);
        let upto = |by: f64| (ends - lean + by, ends + lean + by);
        let light = Shape {
            left: (x - lean - 1.0, x - lean - 1.0),
            right: upto(0.0),
            ..shape
        };
        let now = Shape {
            left: upto(-NOW / 2.0),
            right: upto(NOW / 2.0),
            ..shape
        };
        pieces.push(picture(&self.files.night));
        pieces.push(picture(&self.files.lit).within(light));
        pieces.push(
            Piece::new(shape, Paint::Plain(BONE))
                .within(now)
                .strength(strength),
        );
    }
}

impl Shots {
    pub fn wants(&self, pixels: f64) -> Vec<Want> {
        self.on.iter().flat_map(|shot| shot.wants(pixels)).collect()
    }

    pub fn at(&self, moment: Moment) -> Drawing {
        let comes = FADE.at(moment.past);
        let mut pieces = Vec::new();
        if let Some(was) = &self.was {
            was.draw(1.0 - comes, moment.rolled, &mut pieces);
        }
        if let Some(on) = &self.on {
            on.draw(comes, moment.rolled, &mut pieces);
        }
        let shot = self.on.as_ref().or(self.was.as_ref());
        let (from, to) = shot
            .and_then(|shot| shot.rolls)
            .unwrap_or((0.0, f64::INFINITY));
        Drawing {
            pieces,
            from,
            to,
            turned: false,
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn shot() -> Shot {
        Shot {
            files: Files::of(Path::new("/pictures/one")),
            panel: Rect {
                x: 100.0,
                y: 50.0,
                width: 160.0,
                height: 90.0,
            },
            leans: (false, true),
            crop: Pictured {
                width: 170.0,
                left: 0.0,
                top: 0.0,
                inside: false,
            },
            high: 9.0 / 16.0,
            dark: false,
            part: None,
            reach: 60.0,
            rolls: Some((20.0, 400.0)),
        }
    }

    const OVER: Moment = Moment {
        past: 1000.0,
        rolled: 30.0,
        controls: 0.0,
    };

    #[test]
    fn d47_the_light_ends_where_he_stopped() {
        let half = Shot {
            part: Some(0.5),
            ..shot()
        };
        let shots = Shots {
            on: Some(half),
            was: None,
        };
        let pieces = shots.at(OVER).pieces;
        // Glow, waiting, lit, and the line. Half the width at half the height is 180.
        let within: Vec<_> = pieces.iter().map(|piece| piece.within).collect();
        let light = within[2].unwrap();
        assert!(
            light.holds(179.0, 65.0) && !light.holds(181.0, 65.0),
            "{light:?}"
        );
        assert!(within[3].unwrap().holds(180.0, 65.0));
        assert!(within[0].is_none() && within[1].is_none());
    }

    #[test]
    fn a_picture_in_a_list_rolls_with_it_and_one_beside_it_does_not() {
        let top = |rolls| {
            let on = Some(Shot { rolls, ..shot() });
            let drawing = Shots { on, was: None }.at(OVER);
            (drawing.pieces[1].shape.top, drawing.to)
        };
        assert_eq!(top(Some((20.0, 400.0))), (20.0, 400.0));
        assert_eq!(top(None), (50.0, f64::INFINITY));
    }

    #[test]
    fn the_light_starts_at_the_picture_and_not_at_its_panel() {
        // The picture is whole, with 20 px of dark on each side.
        let crop = Pictured {
            width: 120.0,
            left: 20.0,
            top: 11.25,
            inside: true,
        };
        let on = Some(Shot {
            crop,
            rolls: None,
            ..shot()
        });
        let drawing = Shots { on, was: None }.at(OVER);
        let Paint::Glow { around, .. } = &drawing.pieces[0].paint else {
            panic!("the light lies under everything")
        };
        assert_eq!((around.x, around.width), (120.0, 120.0));
        assert_eq!((around.y, around.height), (61.25, 67.5));
    }

    #[test]
    fn while_one_picture_goes_the_next_one_comes() {
        let shots = Shots {
            on: Some(shot()),
            was: Some(shot()),
        };
        let strengths = |past| -> Vec<f64> {
            let drawing = shots.at(Moment { past, ..OVER });
            drawing.pieces.iter().map(|piece| piece.strength).collect()
        };
        assert_eq!(strengths(80.0), [LIGHT / 2.0, 0.5, LIGHT / 2.0, 0.5]);
        assert_eq!(strengths(500.0), [0.0, 0.0, LIGHT, 1.0]);
    }
}
