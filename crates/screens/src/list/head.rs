//! The head of a list: where he is, and what he can choose.

use super::Item;
use crate::{
    layout::{CAP, Font, Scale, measure, room},
    pieces::{Mark, Press, Rect, SMALL_MARK, TOUCH, Tone, after_mark, chosen},
};

#[derive(Clone, Debug, PartialEq)]
pub struct Head<Act> {
    pub name: Name,
    pub follow: Option<Follow<Act>>,
    pub filters: Vec<Filter<Act>>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Name {
    Page(String),
    /// What he looks for. He can type here.
    Field {
        typed: String,
        hint: String,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub struct Follow<Act> {
    pub on: bool,
    pub text: String,
    pub label: String,
    pub act: Act,
}

/// Words, not menus: what is chosen is said, and a tap opens the choices in its place.
#[derive(Clone, Debug, PartialEq)]
pub struct Filter<Act> {
    pub label: String,
    pub choices: Vec<(String, Act)>,
    /// The first choice leaves everything in.
    pub on: usize,
    /// Opens the choices.
    pub open: Act,
    pub is_open: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct HeadAt<Act> {
    pub x: f64,
    /// The top of the capitals of the name.
    pub y: f64,
    pub size: f64,
    pub name: Name,
    /// How far he can type.
    pub width: f64,
    pub follow: Option<Press<Act>>,
    pub filters: Vec<FilterWord<Act>>,
    /// Where the rows begin.
    pub bottom: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct FilterWord<Act> {
    pub press: Press<Act>,
    /// The bone under a chosen word.
    pub plate: Option<Rect>,
}

/// Where the cut of a wide list stands at half the height of the window.
pub(super) const LEVEL: f64 = 0.53;

pub(super) fn place<Act: Clone>(
    head: &Head<Act>,
    scale: &Scale,
    beside: bool,
    size: f64,
    items: &[Item<Act>],
) -> HeadAt<Act> {
    let big = scale.focus.size;
    let y = scale.top + if scale.beside { 40.0 } else { 34.0 };
    let when = items.iter().fold(0.0f64, |most, item| {
        most.max(measure(&item.when, size, Font::Text))
    });
    // Titles and the name of the page share one left edge.
    let x = scale.pad
        + if beside && when > 0.0 {
            when + 22.0
        } else {
            0.0
        };
    let mut placed = HeadAt {
        x,
        y: y - CAP * big / 2.0,
        size: big,
        name: head.name.clone(),
        width: (if beside {
            scale.width * (LEVEL - 0.06)
        } else {
            scale.width
        }) - scale.pad
            - x,
        follow: None,
        filters: Vec::new(),
        bottom: y + CAP * big / 2.0 + 2.1 * room(big),
    };
    if let (Some(follow), Name::Page(name)) = (&head.follow, &head.name) {
        let x = x + measure(name, big, Font::Strong) + 1.6 * room(big);
        placed.follow = Some(following(follow, x, y, size));
    }
    if !head.filters.is_empty() {
        filters(&mut placed, &head.filters, scale, beside, size);
    }
    placed
}

pub(super) fn following<Act: Clone>(
    follow: &Follow<Act>,
    x: f64,
    middle: f64,
    size: f64,
) -> Press<Act> {
    let mark = if follow.on { Mark::Check } else { Mark::Plus };
    Press {
        text: follow.text.clone(),
        x,
        middle,
        size,
        font: Font::Strong,
        tone: Tone::Bone,
        mark: Some((mark, SMALL_MARK)),
        label: Some(follow.label.clone()),
        act: follow.act.clone(),
    }
}

/// The width of the word that follows or unfollows, with its icon.
pub(super) fn follow_width<Act>(follow: &Follow<Act>, size: f64) -> f64 {
    SMALL_MARK + after_mark(SMALL_MARK) + measure(&follow.text, size, Font::Strong)
}

fn filters<Act: Clone>(
    head: &mut HeadAt<Act>,
    filters: &[Filter<Act>],
    scale: &Scale,
    beside: bool,
    size: f64,
) {
    let start = if beside { head.x } else { scale.pad };
    let end = scale.width * if beside { LEVEL - 0.06 } else { 1.0 } - scale.pad;
    let plate = chosen(size);
    let next_line = TOUCH - 3.0;
    let open = filters.iter().any(|filter| filter.is_open);
    let mut at = start;
    let mut line = head.bottom + CAP * size / 2.0 - if beside { 2.0 } else { 4.0 }
        + if open { 6.0 } else { 0.0 };
    for filter in filters {
        let one = [(filter.choices[filter.on].0.clone(), filter.open.clone())];
        let choices: &[(String, Act)] = if filter.is_open {
            &filter.choices
        } else {
            &one
        };
        for (i, (text, act)) in choices.iter().enumerate() {
            let on = i == filter.on;
            let stands = filter.is_open && on;
            let quiet = if filter.is_open { !on } else { filter.on == 0 };
            let width = measure(text, size, Font::Text);
            if at + width > end {
                at = start;
                line += next_line;
            }
            let side = if stands { plate.side } else { 0.0 };
            head.filters.push(FilterWord {
                press: Press {
                    text: text.clone(),
                    x: at + side,
                    middle: line,
                    size,
                    font: if stands { Font::Strong } else { Font::Text },
                    tone: match (stands, quiet) {
                        (true, _) => Tone::Night,
                        (_, true) => Tone::Third,
                        _ => Tone::Bone,
                    },
                    mark: None,
                    label: Some(format!("{}: {text}", filter.label)),
                    act: act.clone(),
                },
                plate: stands.then_some(Rect {
                    x: at,
                    y: line - plate.high / 2.0,
                    width: width + 2.0 * side,
                    height: plate.high,
                }),
            });
            at += width + 2.0 * side + 1.9 * room(size);
        }
        if filter.is_open {
            at = start;
            line += next_line;
        }
    }
    head.bottom = line + CAP * size / 2.0 + 3.0 * room(size);
}
