//! The strip of moments. Time is true everywhere in it: a skipped part is as wide as it was long, and stays dark.

use crate::pieces::Rect;

/// What is known of a moment out of the video.
#[derive(Clone, Copy, Debug)]
pub struct Known<'a> {
    /// In seconds.
    pub at: f64,
    /// Its largest face, as parts of the picture: left, top, width and height.
    pub face: Option<[f64; 4]>,
    pub contrast: f64,
    pub look: &'a [[u8; 3]],
}

/// A piece of the video that one moment stands for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cell {
    /// In seconds.
    pub from: f64,
    pub to: f64,
    /// In px, at half the height of the strip.
    pub left: f64,
    pub right: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Strip {
    pub rect: Rect,
    pub cells: Vec<Cell>,
    /// Where the time is, in px.
    pub now: f64,
    /// In seconds.
    pub length: f64,
}

/// The moment in a cell.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shown {
    pub moment: usize,
    pub face: Option<[f64; 4]>,
}

/// A face that is smaller than this part of the height is no reason to choose a moment.
const LARGE: f64 = 0.2;
/// Two moments whose colours are nearer than this look the same.
const SAME: f64 = 28.0;
/// Between two moments.
const GAP: f64 = 3.0;

pub(super) fn strip(rect: Rect, length: f64, cuts: &[(f64, f64)], now: f64) -> Strip {
    let length = length.max(1.0);
    let wish = rect.height * ((rect.width - 450.0) / 1400.0 + 1.05).clamp(1.05, 1.42);
    let px = rect.width / length;
    let mut cells = Vec::new();
    let mut from = 0.0;
    for (cut, end) in cuts.iter().copied().chain([(length, length)]) {
        let (cut, end) = (cut.clamp(from, length), end.clamp(from, length));
        let wide = (cut - from) * px;
        if wide > 0.0 {
            let count = (wide / wish).round().max(1.0);
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // A few pictures.
            let whole = count as u32;
            for k in 0..whole {
                let part = |k: u32| f64::from(k) / count;
                let time = |k: u32| (cut - from).mul_add(part(k), from);
                let place = |k: u32| wide.mul_add(part(k), from * px);
                cells.push(Cell {
                    from: time(k),
                    to: time(k + 1),
                    left: place(k) + if k > 0 { GAP / 2.0 } else { 0.0 },
                    right: place(k + 1) - if k + 1 < whole { GAP / 2.0 } else { 0.0 },
                });
            }
        }
        from = end.max(from);
    }
    Strip {
        rect,
        cells,
        now: now.clamp(0.0, length) * px,
        length,
    }
}

impl Strip {
    /// The second of the video at a place of the strip.
    #[must_use]
    pub fn at(&self, x: f64) -> f64 {
        (x / self.rect.width).clamp(0.0, 1.0) * self.length
    }

    /// The other way.
    #[must_use]
    pub fn x(&self, second: f64) -> f64 {
        (second / self.length).clamp(0.0, 1.0) * self.rect.width
    }
}

/// Which moment stands for each piece of the video: the one with the largest face, else the one with the most contrast. One
/// that looks like a moment that is in the strip already steps back, so every picture says something new. Where the time is
/// now stands what is on the screen.
#[must_use]
pub fn moments(strip: &Strip, known: &[Known], now: f64) -> Vec<Option<Shown>> {
    let large = |known: &Known| known.face.map_or(0.0, |face| face[3]);
    let nearest = |to: f64| {
        let far = |i: &usize| (known[*i].at - to).abs();
        (0..known.len()).min_by(|a, b| far(a).total_cmp(&far(b)))
    };
    let mut taken: Vec<usize> = Vec::new();
    let cell = |cell: &Cell| {
        let inside = |i: &usize| known[*i].at >= cell.from && known[*i].at < cell.to;
        let score = |i: usize| {
            let new = taken
                .iter()
                .all(|other| differs(known[*other].look, known[i].look));
            let face = large(&known[i]);
            let face = if face >= LARGE { face } else { 0.0 };
            f64::from(u8::from(new)).mul_add(1000.0, face * 100.0) + known[i].contrast / 100.0
        };
        let is_now = now >= cell.from && now < cell.to;
        let best = (0..known.len())
            .filter(inside)
            .reduce(|a, b| if score(b) > score(a) { b } else { a });
        let moment = if is_now { nearest(now) } else { best }
            .or_else(|| nearest(f64::midpoint(cell.from, cell.to)))?;
        taken.push(moment);
        Some(Shown {
            moment,
            face: known[moment].face.filter(|face| face[3] >= LARGE),
        })
    };
    strip.cells.iter().map(cell).collect()
}

fn differs(one: &[[u8; 3]], other: &[[u8; 3]]) -> bool {
    let sum: u32 = one
        .iter()
        .flatten()
        .zip(other.iter().flatten())
        .map(|(a, b)| u32::from(a.abs_diff(*b)))
        .sum();
    let count = (one.len().min(other.len()) * 3).max(1);
    f64::from(sum) / count as f64 > SAME
}
