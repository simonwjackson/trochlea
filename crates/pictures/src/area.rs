//! Places in a picture, as parts of its size: 0 is left or top, 1 is right or bottom.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Area {
    pub left: f64,
    pub top: f64,
    pub right: f64,
    pub bottom: f64,
}

impl Area {
    pub(crate) const fn new(left: f64, top: f64, width: f64, height: f64) -> Self {
        Self {
            left,
            top,
            right: left + width,
            bottom: top + height,
        }
    }

    #[must_use]
    pub const fn width(&self) -> f64 {
        self.right - self.left
    }

    #[must_use]
    pub const fn height(&self) -> f64 {
        self.bottom - self.top
    }

    #[must_use]
    pub const fn middle(&self) -> (f64, f64) {
        (
            f64::midpoint(self.left, self.right),
            f64::midpoint(self.top, self.bottom),
        )
    }

    /// How much of this one lies in the other, from 0 to 1.
    pub(crate) fn covered_by(&self, other: &Self) -> f64 {
        let width = self.right.min(other.right) - self.left.max(other.left);
        let height = self.bottom.min(other.bottom) - self.top.max(other.top);
        width.max(0.0) * height.max(0.0) / (self.width() * self.height()).max(1e-9)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Face {
    pub area: Area,
    /// How high the eyes are.
    pub eyes: f64,
}
