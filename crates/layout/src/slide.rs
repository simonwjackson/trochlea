//! A waiting picture that the light narrows slides sideways, without zoom, until a face is whole and none is cut. A face comes
//! before words. When all is well it does not move, and it never moves farther than it must.

use crate::{
    crop::faults,
    draft::Panel,
    look::Look,
    scale::{CUT, SLOPE},
    search::Place,
};

const STEP: f64 = 2.0;
// What it costs, against 1 for each px of the way.
const CUT_FACE: f64 = 1000.0;
const NOBODY: f64 = 600.0;
const WORD: f64 = 12.0;

/// `reach`: how far the picture must reach, from the left side of the panel, because the cut will move.
pub(crate) fn slid(look: &Look, panel: &Panel, place: Place, reach: Option<(f64, f64)>) -> Place {
    if look.faces.is_empty() {
        return place;
    }
    let now = people(look, panel, place);
    if now == 0.0 {
        return place;
    }
    let (lean, sides) = (SLOPE * panel.height / 2.0, panel.sides);
    let (from, to) = reach.unwrap_or((0.0, 0.0));
    let high = from.min(if sides.left { -lean } else { 0.0 });
    let low = to.max(panel.width + if sides.right { lean } else { 0.0 }) - place.width;
    let at = |left: f64| Place { left, ..place };
    let words = |left: f64| {
        WORD * f64::from(faults(look, panel.width, panel.height, sides, at(left)).words)
    };
    let (mut best, mut least) = (place.left, now + words(place.left));
    let mut by = STEP;
    while by <= high - low {
        for left in [place.left - by, place.left + by] {
            if left > high + 0.5 || left < low - 0.5 {
                continue;
            }
            let cost = people(look, panel, at(left)) + by;
            if cost < least {
                let cost = cost + words(left);
                if cost < least {
                    (best, least) = (left, cost);
                }
            }
        }
        by += STEP;
    }
    at(best)
}

/// Faces that an edge cuts, and whether anybody is whole.
fn people(look: &Look, panel: &Panel, place: Place) -> f64 {
    let (height, middle) = (place.width / look.ratio, panel.height / 2.0);
    let edge = |on: bool, x: f64, y: f64| x + if on { CUT * (y - middle) } else { 0.0 };
    let (mut cut, mut whole) = (0.0, false);
    for face in &look.faces {
        let (from, to) = (
            place.left + face.left * place.width,
            place.left + face.right * place.width,
        );
        let ys =
            [face.top, face.bottom].map(|y| (place.top + y * height).max(0.0).min(panel.height));
        let left = ys.map(|y| edge(panel.sides.left, 0.0, y));
        let right = ys.map(|y| edge(panel.sides.right, panel.width, y));
        if to <= left[0].min(left[1]) + 1.0 || from >= right[0].max(right[1]) - 1.0 {
            continue;
        }
        if from >= left[0].max(left[1]) - 1.5 && to <= right[0].min(right[1]) + 1.5 {
            whole = true;
        } else {
            cut += 1.0;
        }
    }
    CUT_FACE * cut + if whole { 0.0 } else { NOBODY }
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
        // The face is from 80 to 120 px, so 18.5 px bring it into the panel.
        assert_eq!(left(&face_at(0.4)), -20.0);
    }
}
