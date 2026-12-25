//! The pictures and their light. They lie under everything that the toolkit draws.
//!
//! Slint has no clip that leans, and here nearly every edge leans and moves. So the graphics chip draws the pictures with
//! a painter of our own, [`Painter`], before Slint draws its words. The files are read and made smaller apart from the
//! window's thread, in [`Album`]. A picture that is not there yet shows its own colours, from the smallest of its files.

mod album;
mod curve;
mod painter;
mod shape;

use std::{path::PathBuf, sync::Arc};

pub(crate) use album::{Album, Got, Want};
pub(crate) use curve::{
    FADE, GLOW_GOES_TALL, GLOW_TALL, LIGHT, LONGEST, ROW, ROW_TALL, SWEEP, mix,
};
pub(crate) use painter::Painter;
pub(crate) use shape::Shape;

use crate::pieces::Rect;

pub(crate) type File = Arc<PathBuf>;

/// Where all of a picture lies, in px of the page.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Lies {
    pub left: f64,
    pub top: f64,
    pub width: f64,
}

impl Lies {
    pub fn between(&self, to: &Self, part: f64) -> Self {
        Self {
            left: mix(self.left, to.left, part),
            top: mix(self.top, to.top, part),
            width: mix(self.width, to.width, part),
        }
    }

    pub fn lower(&self, by: f64) -> Self {
        Self {
            top: self.top + by,
            ..*self
        }
    }
}

#[derive(Clone, Debug)]
pub(crate) enum Paint {
    Picture {
        file: File,
        /// Its colours, until it is there.
        until: Option<File>,
        lies: Lies,
        /// 1 as it is in the file, and 0 is black.
        bright: f64,
    },
    /// Light around a box, in the colours of its picture.
    Glow {
        file: File,
        around: Rect,
        reach: f64,
    },
    Plain([f32; 3]),
    /// A colour that comes out of the dark at its top, and goes back into it at its end.
    Bead([f32; 3]),
}

/// One thing on the ground. They are drawn in their order.
#[derive(Clone, Debug)]
pub(crate) struct Piece {
    pub shape: Shape,
    /// Only what lies in here too.
    pub within: Option<Shape>,
    pub paint: Paint,
    pub strength: f64,
}

impl Piece {
    pub const fn new(shape: Shape, paint: Paint) -> Self {
        Self {
            shape,
            within: None,
            paint,
            strength: 1.0,
        }
    }

    pub const fn within(mut self, shape: Shape) -> Self {
        self.within = Some(shape);
        self
    }

    pub const fn strength(mut self, strength: f64) -> Self {
        self.strength = strength;
        self
    }

    /// The light that falls on the bare ground around a box.
    pub fn glow(file: File, around: Rect, reach: f64) -> Self {
        let shape = Shape::upright(
            around.x - reach,
            around.y - reach,
            2.0f64.mul_add(reach, around.width),
            2.0f64.mul_add(reach, around.height),
        );
        Self::new(
            shape,
            Paint::Glow {
                file,
                around,
                reach,
            },
        )
    }
}

/// Everything on the ground at one moment.
#[derive(Clone, Debug, Default)]
pub(crate) struct Drawing {
    pub pieces: Vec<Piece>,
    /// It is only seen between these two heights of the window.
    pub from: f64,
    pub to: f64,
    /// It lies across an upright window, a quarter turned clockwise.
    pub turned: bool,
}
