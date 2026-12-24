//! What every page is made of: words, plates, and words that can be pressed. Plain data in px, without a toolkit.

use crate::layout::{CAP, CUT, Font, SLOPE, Scale, measure, room};

/// A finger needs this much (D67, and the guide).
pub(crate) const TOUCH: f64 = 48.0;
/// The least height of anything that can be pressed.
pub(crate) const HIT: f64 = 44.0;
/// A word can be pressed this far beside its letters.
const BESIDE: f64 = 8.0;

/// How bright something is. The colours are in `ui/tokens.slint`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    Bone,
    Second,
    Third,
    Gone,
    Night,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mark {
    Play,
    Search,
    New,
    History,
    Settings,
    Shut,
    Back,
    Plus,
    Check,
    Away,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

/// One or more lines of text. `y` is the top of the first capitals.
#[derive(Clone, Debug, PartialEq)]
pub struct Words {
    pub lines: Vec<String>,
    pub x: f64,
    pub y: f64,
    pub size: f64,
    pub lead: f64,
    pub font: Font,
    pub tone: Tone,
}

/// A word that can be pressed, with its icon.
#[derive(Clone, Debug, PartialEq)]
pub struct Press<Act> {
    pub text: String,
    pub x: f64,
    /// The middle of the capitals.
    pub middle: f64,
    pub size: f64,
    pub font: Font,
    pub tone: Tone,
    pub mark: Option<(Mark, f64)>,
    /// What a screen reader says, when the word alone says too little.
    pub label: Option<String>,
    pub act: Act,
}

/// The icon of a pressed word that is no larger than its letters.
pub(crate) const SMALL_MARK: f64 = 16.0;

/// From an icon to its word.
pub(crate) const fn after_mark(size: f64) -> f64 {
    if size > SMALL_MARK { 8.0 } else { 5.0 }
}

impl<Act> Press<Act> {
    /// The icon with the gap behind it.
    pub(crate) fn mark_width(&self) -> f64 {
        self.mark.map_or(0.0, |(_, size)| size + after_mark(size))
    }

    pub(crate) fn width(&self) -> f64 {
        self.mark_width() + measure(&self.text, self.size, self.font)
    }

    /// Where a finger finds it.
    #[must_use]
    pub fn hit(&self) -> Rect {
        let width = self.width();
        // A short word answers a little farther beside its letters.
        let beside = BESIDE.max((HIT - width) / 2.0);
        Rect {
            x: self.x - beside,
            y: self.middle - HIT / 2.0,
            width: width + 2.0 * beside,
            height: HIT,
        }
    }
}

/// The one thing to do on a page: a piece of bone. One or both of its sides are the cut.
#[derive(Clone, Debug, PartialEq)]
pub struct Plate<Act> {
    pub text: String,
    pub mark: Option<(Mark, f64)>,
    pub size: f64,
    /// Around the whole piece.
    pub rect: Rect,
    pub leans: Lean,
    pub label: Option<String>,
    pub act: Act,
}

/// Which sides of a plate are the cut.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lean {
    Left,
    Right,
    Both,
}

/// A chosen word stands on a small plate. How far it reaches past the word, and how high it is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Chosen {
    pub side: f64,
    pub high: f64,
}

pub(crate) fn chosen(size: f64) -> Chosen {
    let need = room(size);
    Chosen {
        side: (need + 4.0).ceil(),
        high: (CAP * size + 2.0 * need).ceil() + 5.0,
    }
}

/// The letters on a plate.
pub(crate) fn plate_size(scale: &Scale) -> f64 {
    (if scale.beside { 17.0 } else { 16.0 }) * scale.large.min(1.25)
}

/// The one cut of a page: x at a height.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Line {
    /// Where it stands at `y`.
    pub x: f64,
    pub y: f64,
    pub top: f64,
    pub end: f64,
    /// Where it catches light.
    pub light: Option<(f64, f64)>,
}

impl Line {
    #[must_use]
    pub fn at(&self, y: f64) -> f64 {
        self.x + CUT * (y - self.y)
    }
}

/// How far the foot of something that leans stands from its head.
pub(crate) fn foot(height: f64) -> f64 {
    SLOPE * height
}
