//! A video that does not play: the picture waits in the dark, one sentence says what is wrong, one says what happens next,
//! and one plate goes on.

use super::{Kind, Watch};
use crate::{
    layout::{CAP, Font, lines, measure, room},
    pieces::{Mark, Rect, Tone, Words},
};

/// Something he can do about it. The first one stands on bone.
#[derive(Clone, Debug, PartialEq)]
pub struct Way<Act> {
    pub text: String,
    pub mark: Option<Mark>,
    pub act: Act,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Stuck<Act> {
    /// What is wrong, and what happens next.
    pub words: Vec<Words>,
    /// Each way with its place.
    pub ways: Vec<(Way<Act>, Rect)>,
    pub size: f64,
    /// The dark behind the words, from here down to the foot of the window. Without it they stand below the picture.
    pub band: Option<f64>,
    pub back: (f64, f64),
}

fn broken(text: &str, width: f64, (size, font): (f64, Font)) -> Vec<String> {
    let wide = |text: &str| measure(text, size, font);
    let fits = (1..=6)
        .map_while(|n| lines(text, n, wide))
        .find(|found| found.width <= width);
    fits.map_or_else(|| vec![text.to_owned()], |found| found.lines)
}

#[must_use]
pub fn stuck<Act: Clone>(watch: &Watch, what: &str, next: &str, ways: &[Way<Act>]) -> Stuck<Act> {
    let Watch {
        scale,
        picture,
        size,
        pad,
        ..
    } = *watch;
    let need = room(size);
    let around = watch.kind == Kind::Around;
    let letters = size + 1.0;
    let high = ((CAP * letters + 2.0 * room(letters)).ceil() + 4.0).max(44.0);
    let big = 3.0f64.mul_add(scale.step, size + 3.0);
    let split = scale.width * 0.56;
    let width = if around {
        2.0f64.mul_add(-pad, scale.width)
    } else {
        split - pad - 80.0
    };
    let what = broken(what, width, (big, Font::Strong));
    let next = broken(next, width, (size, Font::Text));
    let tall = |lines: &[String], size: f64, lead: f64| {
        (lines.len().saturating_sub(1) as f64).mul_add(lead, CAP * size)
    };
    let second = tall(&what, big, big * 1.2) + 1.5 * need;
    let all = second + tall(&next, size, size * 1.35);
    // The plate and the other ways: beside each other as long as they fit, else below each other. From their own corner.
    let begins = if around { pad } else { split };
    let (mut at, mut down) = (begins, 0.0);
    let place = |(i, way): (usize, &Way<Act>)| {
        let (font, sides) = if i == 0 {
            (Font::Strong, 44.0)
        } else {
            (Font::Text, 0.0)
        };
        let mark = way.mark.map_or(0.0, |_| 1.15f64.mul_add(size, 8.0));
        let wide = (measure(&way.text, letters, font) + mark + sides).ceil();
        if i > 0 && at + wide > scale.width - 8.0 {
            (at, down) = (begins, down + high);
        }
        let rect = Rect {
            x: at,
            y: down,
            width: wide,
            height: high,
        };
        at += wide + 26.0;
        (way.clone(), rect)
    };
    let mut ways: Vec<(Way<Act>, Rect)> = ways.iter().enumerate().map(place).collect();
    let deep = ways.last().map_or(0.0, |(_, rect)| rect.y + high);
    let below = picture.y + picture.height;
    let (x, top) = if around {
        // On a small phone the words come nearer to the picture, or stand on its foot.
        let last = scale.height - scale.bottom - 6.0 - (all + 2.4 * need + deep);
        (pad, (below + 2.6 * need + 10.0).min(last))
    } else {
        (
            pad + 45.0,
            scale.height - scale.bottom - 26.0 - all.max(deep + 6.0),
        )
    };
    let y = if around {
        top + all + 2.4 * need
    } else {
        top + all / 2.0 - deep / 2.0
    };
    for (_, rect) in &mut ways {
        rect.y += y;
    }
    let words = |lines, y, size: f64, lead, font, tone| Words {
        lines,
        x,
        y,
        size,
        lead,
        font,
        tone,
    };
    Stuck {
        words: vec![
            words(what, top, big, big * 1.2, Font::Strong, Tone::Bone),
            words(
                next,
                top + second,
                size,
                size * 1.35,
                Font::Text,
                Tone::Second,
            ),
        ],
        ways,
        size: letters,
        band: if around {
            (top < below + need).then_some(top - need)
        } else {
            Some(top - 26.0)
        },
        back: if around {
            watch.back
        } else {
            (pad + 11.0, top + CAP * big / 2.0)
        },
    }
}
