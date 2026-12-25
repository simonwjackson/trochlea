//! Speed, sharpness and captions: rows of words without a heading, because every word says what it is. What is chosen
//! stands on bone. On a phone held upright they take the place of the keys, under the thumb. Elsewhere they stand over the
//! strip on the right, cut on their left side.

use super::{Kind, Watch};
use crate::{
    layout::{Font, SLOPE, measure, room},
    pieces::{Rect, chosen},
};

/// A word that he can choose.
#[derive(Clone, Debug, PartialEq)]
pub struct Choice<Act> {
    pub text: String,
    pub on: bool,
    pub act: Act,
    pub x: f64,
    /// Half the height of its capitals.
    pub middle: f64,
    pub width: f64,
    /// Where a finger finds it, from where and how wide.
    pub hit: (f64, f64),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Menu<Act> {
    pub choices: Vec<Choice<Act>>,
    /// How far the bone reaches past a chosen word, and how high it is.
    pub side: f64,
    pub high: f64,
    /// The dark behind them, when they stand on the picture. Its left side leans.
    pub over: Option<Rect>,
    /// What closes it.
    pub shut: (f64, f64),
    /// How much of each row is out of sight. It rolls sideways.
    pub rolls: f64,
    pub top: f64,
    pub height: f64,
}

/// Each row is a list of words, whether each is chosen, and what it does.
#[must_use]
pub fn menu<Act: Clone>(watch: &Watch, rows: &[Vec<(String, bool, Act)>]) -> Menu<Act> {
    let size = watch.size;
    let plate = chosen(size);
    let line = (46.0 * (size / 17.0).max(1.0)).max(plate.high + 12.0);
    let around = watch.kind == Kind::Around;
    let (count, strip) = (rows.len() as f64, watch.strip.rect);
    // On a small phone the rows move together, but each keeps enough for a finger. What still finds no room goes over the
    // strip, which nobody needs meanwhile.
    let (from, foot) = (
        strip.y + strip.height,
        watch.scale.height - watch.scale.bottom,
    );
    let line = if around {
        line.min((foot - from) / count.max(1.0))
            .max(plate.high.max(44.0))
    } else {
        line
    };
    let gap = if around { 1.35 } else { 1.7 } * room(size);
    let width =
        |text: &str, on: bool| measure(text, size, if on { Font::Strong } else { Font::Text });
    // Each word gets at least 44 px for a finger, however short it is.
    let step = |text: &str, on: bool| {
        let sides = if on { 2.0 * plate.side } else { 0.0 };
        (width(text, on) + sides + gap).max(44.0)
    };
    let wide = |row: &Vec<(String, bool, Act)>| -> f64 {
        row.iter().map(|(text, on, _)| step(text, *on)).sum::<f64>() - gap
    };
    let widest = rows.iter().map(wide).fold(0.0, f64::max);
    let all = watch.scale.width;
    let (left, top) = if around {
        (watch.pad, (from + 8.0).min(foot - count * line))
    } else {
        (
            all - widest - watch.pad - plate.side,
            // In a low window it goes over the time, and that is all it needs.
            (strip.y - watch.tab.height - watch.tab.lift - 12.0 - count * line - 14.0)
                .max(watch.scale.top + 2.0),
        )
    };
    let below = if around { 0.0 } else { 7.0 };
    let mut choices = Vec::new();
    for (i, row) in rows.iter().enumerate() {
        let mut x = left;
        for (text, on, act) in row {
            let side = if *on { plate.side } else { 0.0 };
            let (word, step) = (width(text, *on), step(text, *on));
            choices.push(Choice {
                text: text.clone(),
                on: *on,
                act: act.clone(),
                x: x + side,
                middle: (i as f64 + 0.5).mul_add(line, top) + below,
                width: word,
                hit: if *on {
                    (x - 4.0, (word + 2.0 * side + 8.0).max(44.0))
                } else {
                    (x - gap / 2.0, step)
                },
            });
            x += step;
        }
    }
    let height = count.mul_add(line, if around { 0.0 } else { 14.0 });
    let beside = 1.8f64.mul_add(room(size), SLOPE * height);
    Menu {
        choices,
        side: plate.side,
        high: plate.high,
        over: (!around).then_some(Rect {
            x: left - beside,
            y: top,
            width: all - left + beside,
            height,
        }),
        shut: if around {
            (watch.tune.0, (count - 0.5).mul_add(line, top))
        } else {
            watch.tune
        },
        // The last words end before the key that closes it.
        rolls: if around {
            (left + widest + 64.0 - all + watch.pad).max(0.0)
        } else {
            0.0
        },
        top,
        height,
    }
}
