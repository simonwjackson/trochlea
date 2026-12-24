//! The words in the place where their picture waited: the tall form. `tall` chooses among these ways by what they leave empty
//! beside them.

use crate::{
    arrange::APART_IN_A_STACK,
    letters::Font,
    scale::{Scale, room},
    words::{Acts, Focus, How, SIZES, Said, Text},
};

/// The smallest title is as large as a waiting one, and the last way out: a lit title should look lit.
const SMALLER: f64 = 190.0;
/// Closer lines, with narrow facts, and what they cost.
const CLOSE_BETWEEN: f64 = 12.0;
const CLOSE_ACT: f64 = 13.0;
const SET_CLOSE: f64 = 7.0;
/// What it costs that Play does not stand right under its title.
const SPANNED: f64 = 5.0;

/// How the words stand.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind {
    /// The title, and beside it Play over "Not for me".
    Beside,
    /// The title over Play, which begins at `down`. `level`: "Not for me" fits beside Play.
    Stack { down: f64, level: bool },
    /// Where two pictures share a side: the title in its own column, Play and "Not for me" on one line under both.
    Span { down: f64, plate: f64, refuse: f64 },
}

/// The room that two pictures of one side have together, for words that begin at `x`.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Span {
    pub from: f64,
    pub to: f64,
    pub x: f64,
    /// Play stands below the titles of the others.
    pub low: f64,
}

/// One way to set the words, from their own corner.
#[derive(Clone, Debug)]
pub(crate) struct Way {
    kind: Kind,
    text: Text,
    pub width: f64,
    pub height: f64,
    pub price: f64,
}

impl Said {
    /// All ways to set the words in the place of their picture.
    pub fn in_place(&self, scale: &Scale, width: f64, span: Option<Span>) -> Vec<Way> {
        let act = &self.small;
        let (column, both) = (act.column(), act.row(APART_IN_A_STACK));
        let gap = 1.9 * room(scale.fact.size) + 4.0;
        let mut ways = Vec::new();
        for close in [false, true] {
            let how = How {
                least: 64.0,
                sizes: SIZES.len(),
                font: if close { Font::Tight } else { Font::Text },
                smaller: SMALLER,
                between: if close {
                    CLOSE_BETWEEN
                } else {
                    scale.words.between
                },
            };
            let to_act = if close { CLOSE_ACT } else { scale.words.act };
            let more = if close { SET_CLOSE } else { 0.0 };
            if act.refuse.is_some() {
                ways.extend(
                    self.texts(scale, how, width - gap - column)
                        .map(|text| Way {
                            kind: Kind::Beside,
                            width: text.width + gap + column,
                            height: text.height.max(act.tall),
                            price: text.price + more,
                            text,
                        }),
                );
            }
            if column <= width {
                let level = act.refuse.is_none() || both <= width;
                ways.extend(self.texts(scale, how, width).map(|text| {
                    let down = text.height + to_act;
                    Way {
                        kind: Kind::Stack { down, level },
                        width: column,
                        height: down + if level { act.high } else { act.tall },
                        price: text.price + more,
                        text,
                    }
                }));
            }
            let Some(span) = span.filter(|span| both <= span.to - span.from) else {
                continue;
            };
            // Play stays under its title, and "Not for me" goes to the side that has room.
            let apart = APART_IN_A_STACK + act.refuse_width();
            let under = span.x + both <= span.to
                || span.x + act.width <= span.to && span.x - apart >= span.from;
            let plate = if under { span.x } else { span.to - both };
            let first = plate + both <= span.to + 0.5;
            let refuse = if first {
                plate + act.width + APART_IN_A_STACK
            } else {
                plate - apart
            };
            ways.extend(self.texts(scale, how, width).map(|text| {
                let down = (text.height + to_act).max(span.low);
                Way {
                    kind: Kind::Span {
                        down,
                        plate,
                        refuse,
                    },
                    width: both,
                    height: down + act.high,
                    price: text.price + more + SPANNED,
                    text,
                }
            }));
        }
        ways
    }

    pub fn place_in(&self, way: &Way, scale: &Scale, (x, y): (f64, f64)) -> Focus {
        let (act, text) = (&self.small, &way.text);
        let (plate_x, plate_y) = match way.kind {
            Kind::Beside => (
                x + way.width - act.column(),
                y + (way.height - act.tall) / 2.0,
            ),
            Kind::Stack { down, .. } => (x, y + down),
            Kind::Span { down, plate, .. } => (plate, y + down),
        };
        let plate_y = (plate_y + 0.5).floor();
        let level = plate_y + act.high / 2.0;
        let refuse = match way.kind {
            Kind::Span { refuse, .. } => (refuse, level),
            Kind::Stack { level: true, .. } => (plate_x + act.width + APART_IN_A_STACK, level),
            _ => (plate_x, act.under(plate_y + act.high)),
        };
        let acts = Acts {
            plate: (plate_x, plate_y),
            leans_left: false,
            refuse,
        };
        let title_y = y + if way.kind == Kind::Beside {
            (way.height - text.height) / 2.0
        } else {
            0.0
        };
        self.focus(text, scale, (x, title_y), act, acts)
    }
}
