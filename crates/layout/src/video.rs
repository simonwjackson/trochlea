//! What a page must know about a video, and what is worked out once for each.

use std::cell::Cell;

use serde::{Deserialize, Serialize};

use crate::{
    crop::{Leans, Prices},
    draft::Panel,
    look::{Look, Picture},
    scale::Scale,
    titles::{self, Needs, shorten},
    under::Says,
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

/// A video in a list, with the quiet line under its title.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Listed {
    pub shape: Shape,
    pub says: Says,
}

/// What is known of a video in every window.
#[derive(Clone, Debug)]
pub(crate) struct Known {
    shape: Shape,
    look: Look,
    prices: Prices,
    under: Option<Says>,
}

impl Known {
    pub fn of(shape: Shape) -> Self {
        Self {
            look: Look::of(&shape.picture),
            prices: Prices::default(),
            under: None,
            shape,
        }
    }

    pub fn listed(Listed { shape, says }: Listed) -> Self {
        Self {
            under: Some(says),
            ..Self::of(shape)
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
    /// Only in a list.
    pub under: Option<&'a Says>,
    prices: &'a Prices,
    asked: Cell<[Asked; 2]>,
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
            said: Said::of(shape, title, scale, known.under.is_some()),
            look: &known.look,
            under: known.under.as_ref(),
            prices: &known.prices,
            asked: Cell::default(),
            short,
        }
    }

    pub fn title_price(&self, width: f64, lines: u8) -> f64 {
        titles::price(&self.needs, width, lines)
    }

    /// What it costs to show the picture in a panel that is as narrow as `low` in some light, and `middle` on the way.
    pub fn crop_price(&self, low: f64, middle: f64, panel: &Panel) -> f64 {
        let price = |width: f64| {
            let Panel { height, sides, .. } = *panel;
            self.prices.price(self.look, width, height, sides)
        };
        0.6 * price(low) + 0.4 * price(middle)
    }

    /// The same when no picture must be looked at for it. Most moves of a page leave most panels as they are, so the last
    /// two answers are kept.
    pub fn known_crop_price(&self, low: f64, middle: f64, panel: &Panel) -> Option<f64> {
        let asked = (low, middle, panel.height, panel.sides);
        let [last, before] = self.asked.get();
        for (known, price) in [last, before].into_iter().flatten() {
            if known == asked {
                return Some(price);
            }
        }
        let price = |width: f64| self.prices.known(width, panel.height, panel.sides);
        let price = 0.6 * price(low)? + 0.4 * price(middle)?;
        self.asked.set([Some((asked, price)), last]);
        Some(price)
    }
}

/// The widths, the height and the sides of a panel, and what it costs.
type Asked = Option<((f64, f64, f64, Leans), f64)>;
