//! Where a picture lies in the panel of a list.
//!
//! For now the picture fills the panel, and what it must lose is taken where neither a face nor a word is. The search for
//! the best crop is in `crates/layout`.

use trochlea_layout::{Area, Picture, Pictured};

use super::SLOPE;

/// Which sides of a panel are the cut.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Leans {
    pub left: bool,
    pub right: bool,
}

/// `width` is that of the panel at half its height.
pub(crate) fn crop(picture: &Picture, width: f64, height: f64, leans: Leans) -> Pictured {
    let lean = |leans: bool| if leans { SLOPE * height / 2.0 } else { 0.0 };
    let (start, wide) = (
        -lean(leans.left),
        width + lean(leans.left) + lean(leans.right),
    );
    let ratio = f64::from(picture.size.0) / f64::from(picture.size.1.max(1));
    // The margin that the words got is not shown when there is room without it.
    let own = &picture.own;
    let (part_x, part_y) = (own.right - own.left, own.bottom - own.top);
    let whole = (wide / part_x).max(height * ratio / part_y);
    let high = whole / ratio;
    let kept = kept(picture);
    let across = held(
        (kept.left * whole, kept.right * whole),
        (own.left * whole, own.right * whole),
        wide,
    );
    let down = held(
        (kept.top * high, kept.bottom * high),
        (own.top * high, own.bottom * high),
        height,
    );
    Pictured {
        width: whole,
        left: start - across,
        top: -down,
        inside: false,
    }
}

/// What should stay in sight: every face and every word, or else the busiest part.
fn kept(picture: &Picture) -> Area {
    let (x, y) = picture.middle;
    let faces = picture.faces.iter().map(|face| face.area);
    faces
        .chain(picture.words.iter().copied())
        .reduce(|a, b| Area {
            left: a.left.min(b.left),
            top: a.top.min(b.top),
            right: a.right.max(b.right),
            bottom: a.bottom.max(b.bottom),
        })
        .unwrap_or(Area {
            left: x,
            top: y,
            right: x,
            bottom: y,
        })
}

/// Where a window of this size begins, so that `kept` stands in its middle and the window stays inside of `own`.
fn held(kept: (f64, f64), own: (f64, f64), size: f64) -> f64 {
    let wish = f64::midpoint(kept.0, kept.1) - size / 2.0;
    wish.min(own.1 - size).max(own.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use trochlea_layout::Face;

    const WHOLE: Area = Area {
        left: 0.0,
        top: 0.0,
        right: 1.0,
        bottom: 1.0,
    };

    fn picture(faces: Vec<Face>) -> Picture {
        Picture {
            size: (1280, 720),
            faces,
            words: Vec::new(),
            middle: (0.5, 0.5),
            own: WHOLE,
            matters: Vec::new(),
        }
    }

    #[test]
    fn a_panel_of_the_same_shape_shows_all_of_it() {
        let none = Leans {
            left: false,
            right: false,
        };
        let crop = crop(&picture(Vec::new()), 320.0, 180.0, none);
        assert_eq!((crop.width, crop.left, crop.top), (320.0, 0.0, 0.0));
    }

    #[test]
    fn a_narrow_panel_keeps_the_face() {
        let area = Area {
            left: 0.7,
            top: 0.2,
            right: 0.9,
            bottom: 0.6,
        };
        let right = Leans {
            left: false,
            right: true,
        };
        let crop = crop(
            &picture(vec![Face { area, eyes: 0.35 }]),
            180.0,
            180.0,
            right,
        );
        let at = |x: f64| crop.left + x * crop.width;
        assert!(at(0.7) > 0.0 && at(0.9) < 180.0 - SLOPE * 90.0, "{crop:?}");
        assert!(crop.left + crop.width >= 180.0 && crop.left <= 0.0);
    }
}
