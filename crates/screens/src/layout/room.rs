//! The numbers of the design guide that `crates/layout` keeps to itself.

use trochlea_layout::{CUT, Scale};

/// How far the cut leans, without the direction.
pub(crate) const SLOPE: f64 = CUT.abs();
/// Asap: capitals and the tails, as parts of the type size.
pub(crate) const CAP: f64 = 0.70;
pub(crate) const DOWN: f64 = 0.212;

/// The room around letters: the height of the capitals, never under 10 px. Every distance to text starts here (D67).
pub(crate) const fn room(size: f64) -> f64 {
    (CAP * size).max(10.0)
}

/// How high Play is.
pub(crate) fn plate(scale: &Scale) -> f64 {
    4.0f64.mul_add(scale.step, 40.0) * scale.large.min(1.25)
}

/// How far light falls around a picture.
pub(crate) fn reach(scale: &Scale) -> f64 {
    80.0f64.mul_add(scale.step, 130.0)
}
