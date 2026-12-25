//! A list: what he went to on purpose. New, History, Search, a channel.
//!
//! The first page turned around. There the pictures wait in the dark, and the words come with the light. Here the words
//! wait, because he looks for something by its name, and the picture comes with the light. So there is one picture, and it
//! is large enough to mean something. A port of `docs/design/layout/list.mjs`.
//!
//! In a wide window the words stand left of the cut and the picture right of it. It slides along the cut to stay level with
//! its row. In a narrow one the row in the light opens and holds its picture, and Play is what the cut leaves over of it.
//!
//! How a waiting row looks is only in [`row`], so that it can be exchanged.

mod head;
mod place;
mod row;

pub(crate) use row::shortened;

use crate::{
    layout::{Picture, Pictured, Scale, Window, room},
    pieces::{Line, Mark, Plate, Press, Rect, TOUCH, Words},
};

pub use head::{Filter, FilterWord, Follow, Head, HeadAt, Name};
pub use row::{Kind, Run, Runs};

/// What a list shows, with every word ready.
#[derive(Clone, Debug, PartialEq)]
pub struct Content<Act> {
    pub head: Head<Act>,
    pub items: Vec<Item<Act>>,
    /// "More" at the end, or what stands there instead.
    pub more: Option<Ending<Act>>,
    /// The days stand above their rows in a narrow window.
    pub grouped: bool,
    /// Said in the place of the first row, when there is none.
    pub nothing: Option<Nothing<Act>>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Ending<Act> {
    pub text: String,
    pub act: Act,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Nothing<Act> {
    pub what: String,
    pub text: String,
    pub act: Option<(String, Act)>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Item<Act> {
    /// As it is shown: already shortened (D64).
    pub title: String,
    /// Whose it is. Empty on the page of a channel.
    pub by: String,
    /// "Monday", "2 weeks", or "8 min left".
    pub when: String,
    pub state: State,
    /// What stands on Play.
    pub play: Way<Act>,
    /// Opens the channel. Missing when it is not known.
    pub channel: Option<Act>,
    pub follow: Option<Follow<Act>>,
    /// The one way to be rid of it.
    pub away: Option<Away<Act>>,
    pub picture: Option<Picture>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Way<Act> {
    pub text: String,
    pub mark: Option<Mark>,
    pub label: String,
    pub act: Act,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Away<Act> {
    pub text: String,
    /// He pressed once, and the next press does it.
    pub sure: bool,
    pub act: Act,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum State {
    #[default]
    Plain,
    /// He saw this part of it, from 0 to 1.
    Halfway(f64),
    Watched,
    /// Put away a moment ago. Undo stands where Play stood.
    PutAway,
}

impl State {
    /// Its picture has no light.
    #[must_use]
    pub const fn is_dark(self) -> bool {
        matches!(self, Self::Watched | Self::PutAway)
    }
}

/// A finished list with the light on one of its rows. All places are px from the top left corner of the window.
#[derive(Clone, Debug, PartialEq)]
pub struct Listed<Act> {
    pub scale: Scale,
    pub beside: bool,
    /// From where to where the list rolls.
    pub top: f64,
    pub bottom: f64,
    pub length: f64,
    pub lit: Option<usize>,
    /// The words of the list.
    pub size: f64,
    pub lead: f64,
    pub gap: f64,
    pub head: HeadAt<Act>,
    pub rows: Vec<RowAt>,
    /// The days between the rows of a narrow window.
    pub days: Vec<Words>,
    pub more: Option<Press<Act>>,
    pub nothing: Vec<Words>,
    pub nothing_act: Option<Press<Act>>,
    pub shot: Option<Shot<Act>>,
    /// The line that parts words and picture, in a wide window.
    pub cut: Option<Line>,
}

/// A row. Its own places begin at its top left corner.
#[derive(Clone, Debug, PartialEq)]
pub struct RowAt {
    pub x: f64,
    pub y: f64,
    pub height: f64,
    pub on: bool,
    pub waiting: Runs,
    /// The same in the light: the whole title.
    pub shining: Runs,
    /// In a wide window, the time stands in a column of its own, once for each.
    pub when: Option<String>,
}

/// The picture of the video in the light, and what he can do with it.
#[derive(Clone, Debug, PartialEq)]
pub struct Shot<Act> {
    /// `x` and `width` at half its height.
    pub panel: Rect,
    pub cut_left: bool,
    pub cut_right: bool,
    pub crop: Option<Pictured>,
    /// The light reaches as far as he watched.
    pub part: Option<f64>,
    pub dark: bool,
    /// The piece of the cut beside the picture, in a narrow window.
    pub blade: Option<Line>,
    pub plate: Plate<Act>,
    pub presses: Vec<Press<Act>>,
}

/// Finds a place for every word of a list, with the light on this row. Without a light, no row opens.
#[must_use]
pub fn list<Act: Clone>(
    content: &Content<Act>,
    window: &Window,
    lit: Option<usize>,
) -> Listed<Act> {
    let scale = Scale::of(window);
    let beside = scale.beside && window.height >= 420.0;
    let size = 0.8f64.mul_add(scale.large, scale.fact.size);
    let lead = size * 1.26;
    let head = head::place(&content.head, &scale, beside, size, &content.items);
    let listed = Listed {
        beside,
        top: scale.top,
        bottom: window.height - scale.bottom - scale.foot,
        length: 0.0,
        lit: lit.filter(|lit| *lit < content.items.len()),
        size,
        lead,
        // Each row is at least 44 px to a finger.
        gap: (TOUCH - 4.0 - lead).max(1.9 * room(size)),
        head,
        rows: Vec::with_capacity(content.items.len()),
        days: Vec::new(),
        more: None,
        nothing: Vec::new(),
        nothing_act: None,
        shot: None,
        cut: None,
        scale,
    };
    if beside {
        place::beside(listed, content)
    } else {
        place::inline(listed, content)
    }
}
