//! A piece of the page, and how much of each pixel lies in it.

use super::curve::mix;
use crate::layout::CUT;

/// A piece with a level top and a level end. Its sides may lean, each by itself.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Shape {
    pub top: f64,
    pub end: f64,
    /// Where the sides are at the top, and at the end.
    pub left: (f64, f64),
    pub right: (f64, f64),
}

/// `x`, `y` and `z` of a line: how far a pixel lies inside of it is `x * its x + y * its y + z`.
pub(crate) type Edge = [f32; 3];

impl Shape {
    pub const fn upright(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            top: y,
            end: y + height,
            left: (x, x),
            right: (x + width, x + width),
        }
    }

    /// `x` and `width` are those at half the height. Each side is upright, or a piece of the cut.
    pub fn panel(x: f64, y: f64, width: f64, height: f64, leans: (bool, bool)) -> Self {
        let side = |x: f64, leans: bool| {
            let lean = if leans { CUT * height / 2.0 } else { 0.0 };
            (x - lean, x + lean)
        };
        Self {
            top: y,
            end: y + height,
            left: side(x, leans.0),
            right: side(x + width, leans.1),
        }
    }

    pub fn between(&self, to: &Self, part: f64) -> Self {
        let both =
            |from: (f64, f64), to: (f64, f64)| (mix(from.0, to.0, part), mix(from.1, to.1, part));
        Self {
            top: mix(self.top, to.top, part),
            end: mix(self.end, to.end, part),
            left: both(self.left, to.left),
            right: both(self.right, to.right),
        }
    }

    pub fn lower(&self, by: f64) -> Self {
        Self {
            top: self.top + by,
            end: self.end + by,
            ..*self
        }
    }

    pub fn is_empty(&self) -> bool {
        let wide = (self.right.0 - self.left.0).max(self.right.1 - self.left.1);
        self.end - self.top < 1e-3 || wide < 1e-3
    }

    /// The smallest upright box around it: left, top, right, end.
    pub fn bounds(&self) -> [f64; 4] {
        [
            self.left.0.min(self.left.1),
            self.top,
            self.right.0.max(self.right.1),
            self.end,
        ]
    }

    pub fn holds(&self, x: f64, y: f64) -> bool {
        if y < self.top || y > self.end {
            return false;
        }
        let part = (y - self.top) / (self.end - self.top).max(1e-9);
        (mix(self.left.0, self.left.1, part)..=mix(self.right.0, self.right.1, part)).contains(&x)
    }

    /// Left, right, top and end, for a screen with so many pixels for each px.
    #[allow(clippy::cast_possible_truncation)] // A graphics chip counts in single precision.
    pub fn edges(&self, pixels: f64) -> [Edge; 4] {
        let height = (self.end - self.top).max(1e-6);
        let side = |(top, end): (f64, f64), inside: f64| {
            let lean = (end - top) / height;
            let long = inside / lean.hypot(1.0);
            let away = lean.mul_add(self.top, -top) * pixels;
            [long as f32, (-lean * long) as f32, (away * long) as f32]
        };
        [
            side(self.left, 1.0),
            side(self.right, -1.0),
            [0.0, 1.0, (-self.top * pixels) as f32],
            [0.0, -1.0, (self.end * pixels) as f32],
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn inside(edge: Edge, x: f32, y: f32) -> f32 {
        edge[0].mul_add(x, edge[1].mul_add(y, edge[2]))
    }

    #[test]
    fn a_leaning_side_goes_through_its_middle() {
        let shape = Shape::panel(100.0, 50.0, 160.0, 90.0, (false, true));
        assert_eq!(shape.left, (100.0, 100.0));
        assert!((shape.right.0 - (260.0 - CUT * 45.0)).abs() < 1e-9);
        for pixels in [1.0, 2.5] {
            let at = |v: f64| (v * pixels) as f32;
            let [left, right, top, end] = shape.edges(pixels);
            // The middle of the right side lies on its line, and a point beside it as far away as it is.
            assert!(inside(right, at(260.0), at(95.0)).abs() < 1e-2);
            let beside = f64::from(inside(right, at(250.0), at(95.0)));
            assert!((beside - 10.0 * pixels * 8f64.to_radians().cos()).abs() < 1e-2);
            assert!((f64::from(inside(left, at(103.0), at(60.0))) - 3.0 * pixels).abs() < 1e-2);
            assert!((f64::from(inside(top, at(103.0), at(60.0))) - 10.0 * pixels).abs() < 1e-2);
            assert!((f64::from(inside(end, at(103.0), at(60.0))) - 80.0 * pixels).abs() < 1e-2);
        }
    }

    #[test]
    fn a_finger_hits_what_he_sees() {
        let shape = Shape::panel(100.0, 50.0, 160.0, 90.0, (false, true));
        // Near the cut, a place at the top is outside and the same place at the end is inside.
        assert!(!shape.holds(258.0, 52.0) && shape.holds(258.0, 138.0));
        assert!(!shape.holds(150.0, 49.0) && !shape.holds(99.0, 60.0));
    }
}
