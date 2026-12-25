//! A waiting picture that the light narrows slides sideways, without zoom, until the main person is whole, no word is cut in the
//! middle, and no other face is cut, in this order. But it never cuts a word that was whole or gone: then the face stays as it
//! is. When all is well it does not move, and it never moves farther than it must.

use crate::{
    crop::word_faults,
    draft::Panel,
    look::Look,
    scale::{CUT, SLOPE},
    search::Place,
};

const STEP: f64 = 2.0;
// What it costs, against 1 for each px of the way.
/// The main person cut or gone.
const MAIN: f64 = 3000.0;
/// A word that is cut in the middle.
const WORD: f64 = 1200.0;
/// Another face that an edge cuts.
const CUT_FACE: f64 = 300.0;

/// `reach`: how far the picture must reach, from the left side of the panel, because the cut will move.
pub(crate) fn slid(look: &Look, panel: &Panel, place: Place, reach: Option<(f64, f64)>) -> Place {
    let sides = panel.sides;
    let at = |left: f64| Place { left, ..place };
    let words = |left: f64| {
        WORD * f64::from(word_faults(look, panel.width, panel.height, sides, at(left)).words)
    };
    let had = words(place.left);
    let now = people(look, panel, place) + had;
    if now == 0.0 {
        return place;
    }
    let lean = SLOPE * panel.height / 2.0;
    let (from, to) = reach.unwrap_or((0.0, 0.0));
    let high = from.min(if sides.left { -lean } else { 0.0 });
    let low = to.max(panel.width + if sides.right { lean } else { 0.0 }) - place.width;
    let (mut best, mut least) = (place.left, now);
    let mut by = STEP;
    while by <= high - low {
        for left in [place.left - by, place.left + by] {
            if left > high + 0.5 || left < low - 0.5 {
                continue;
            }
            let cost = people(look, panel, at(left)) + by;
            if cost < least {
                let words = words(left);
                if words <= had && cost + words < least {
                    (best, least) = (left, cost + words);
                }
            }
        }
        by += STEP;
    }
    at(best)
}

/// What the faces cost that an edge cuts, and a main person who is gone.
fn people(look: &Look, panel: &Panel, place: Place) -> f64 {
    let (height, middle) = (place.width / look.ratio, panel.height / 2.0);
    let edge = |on: bool, x: f64, y: f64| x + if on { CUT * (y - middle) } else { 0.0 };
    let mut cost = 0.0;
    for (k, face) in look.faces.iter().enumerate() {
        let (from, to) = (
            place.left + face.left * place.width,
            place.left + face.right * place.width,
        );
        let price = if k == 0 { MAIN } else { CUT_FACE };
        // The box of a face is a little larger than the face. That counts for the main person.
        let soft = if k == 0 {
            (0.06 * (to - from)).max(1.5)
        } else {
            1.5
        };
        let ys =
            [face.top, face.bottom].map(|y| (place.top + y * height).max(0.0).min(panel.height));
        let left = ys.map(|y| edge(panel.sides.left, 0.0, y));
        let right = ys.map(|y| edge(panel.sides.right, panel.width, y));
        let gone = to <= left[0].min(left[1]) + 1.0 || from >= right[0].max(right[1]) - 1.0;
        let cut = from < left[0].max(left[1]) - soft || to > right[0].min(right[1]) + soft;
        let counts = if gone { k == 0 } else { cut };
        if counts {
            cost += price;
        }
    }
    cost
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        crop::Leans,
        look::{Area, Face, Picture},
    };

    fn face_at(left: f64) -> Look {
        let whole = Area {
            left: 0.0,
            top: 0.0,
            right: 1.0,
            bottom: 1.0,
        };
        let area = Area {
            left,
            top: 0.2,
            right: left + 0.2,
            bottom: 0.6,
        };
        Look::of(&Picture {
            size: (1280, 720),
            faces: vec![Face { area, eyes: 0.35 }],
            words: Vec::new(),
            middle: (0.5, 0.5),
            own: whole,
            matters: Vec::new(),
        })
    }

    /// A picture 200 px wide behind a panel of 100 px, which shows its left half.
    fn left(look: &Look) -> f64 {
        let panel = Panel {
            width: 100.0,
            height: 112.5,
            sides: Leans::NONE,
            ..Panel::NONE
        };
        let place = Place {
            width: 200.0,
            left: 0.0,
            top: 0.0,
        };
        slid(look, &panel, place, None).left
    }

    #[test]
    fn a_picture_moves_only_when_its_face_is_not_whole_and_no_farther_than_it_must() {
        assert_eq!(left(&face_at(0.1)), 0.0);
        // The face is from 80 to 120 px, and 2.4 px of it may be outside: so 17.6 px bring it into the panel.
        assert_eq!(left(&face_at(0.4)), -18.0);
    }

    #[test]
    fn a_word_goes_whole_or_stays_whole_when_a_picture_slides() {
        let word = |left: f64| Area {
            left,
            top: 0.1,
            right: left + 0.3,
            bottom: 0.2,
        };
        // The word is from 10 to 70 px. 18 px to the left would do for the face, but cut the word. 70 px take all of it away.
        let mut look = face_at(0.4);
        look.words = vec![word(0.05)];
        look.parts = vec![1.0];
        assert_eq!(left(&look), -70.0);
        // A long word that is cut anyway does not hold the face back.
        look.words = vec![Area {
            right: 0.95,
            ..word(0.0)
        }];
        look.faces[0].left = 0.44;
        look.faces[0].right = 0.52;
        assert_eq!(left(&look), -4.0);
        look.faces = face_at(0.4).faces;
        // Without a face only the word counts: from 60 to 120 px it is cut, and 20 px bring it in.
        look.faces.clear();
        look.words = vec![word(0.3)];
        assert_eq!(left(&look), -20.0);
    }
}
