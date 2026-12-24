//! What a page must know about a video, and what is worked out once for each.

use serde::{Deserialize, Serialize};

use crate::{
    crop::{Prices, Sides},
    look::{Look, Picture},
    scale::Scale,
    titles::{self, Needs, shorten},
    words::Said,
};

/// A page has at most this many videos (D11).
pub(crate) const MOST: usize = 12;

/// What is special about a video.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum State {
    #[default]
    Plain,
    /// It opens in the browser (D49). A small arrow stands behind its title.
    Browser,
    /// "Not for me". Its picture is out, and Undo stands where Play stood.
    Refused,
}

/// A video with its words. The screens write all of them; the layout only finds room for them.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Shape {
    /// The creator's title. It is shortened here (D64).
    pub title: String,
    /// Whose it is.
    pub who: String,
    /// Why he sees it. May be empty.
    pub why: String,
    /// What stands on Play: the length, or "Undo".
    pub act: String,
    /// "Not for me", when that can be said.
    pub refuse: Option<String>,
    pub state: State,
    pub picture: Picture,
}

/// What is known of a video in every window.
#[derive(Debug)]
pub(crate) struct Known {
    shape: Shape,
    look: Look,
    prices: Prices,
}

impl Known {
    pub fn of(shape: Shape) -> Self {
        Self {
            look: Look::of(&shape.picture),
            prices: Prices::default(),
            shape,
        }
    }
}

/// A video on its way to a page of one window.
#[derive(Debug)]
pub(crate) struct Video<'a> {
    /// The title under its picture.
    pub short: String,
    pub look: &'a Look,
    pub said: Said,
    prices: &'a Prices,
    needs: Needs,
}

impl<'a> Video<'a> {
    pub fn of(known: &'a Known, scale: &Scale) -> Self {
        let shape = &known.shape;
        let title = shorten(&shape.title);
        let mut short = title.to_owned();
        if shape.state == State::Browser {
            short.push_str("\u{a0}↗");
        }
        Self {
            needs: titles::needs(&short, scale.title.size),
            said: Said::of(shape, title, scale),
            look: &known.look,
            prices: &known.prices,
            short,
        }
    }

    pub fn title_price(&self, width: f64, lines: u8) -> f64 {
        titles::price(&self.needs, width, lines)
    }

    /// The same as `crop_price` when no picture must be looked at for it.
    pub fn known_crop_price(&self, width: f64, height: f64, sides: Sides) -> Option<f64> {
        self.prices.known(width, height, sides)
    }

    pub fn crop_price(&self, width: f64, height: f64, sides: Sides) -> f64 {
        self.prices.price(self.look, width, height, sides)
    }
}
