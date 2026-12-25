//! What a page needs of `crates/layout`, and the one number of the light that belongs to the screens.

pub use trochlea_layout::{
    Area, CUT, Face, Font, Picture, Pictured, Scale, Shape, State, Window, measure,
};
pub(crate) use trochlea_layout::{
    CAP, Cut, DOWN, Day, Focus, Leans, Page, SLOPE, Shown, Side, Stand, crop, lines, room, shorten,
};

/// How far light falls around a picture.
pub(crate) fn reach(scale: &Scale) -> f64 {
    80.0f64.mul_add(scale.step, 130.0)
}
