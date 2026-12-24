//! What the search for a crop must know about a picture.

use std::cell::Cell;

use serde::{Deserialize, Serialize};

/// A place in a picture, as parts of its size: 0 is left or top, 1 is right or bottom.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Area {
    pub left: f64,
    pub top: f64,
    pub right: f64,
    pub bottom: f64,
}

impl Area {
    pub(crate) const fn width(&self) -> f64 {
        self.right - self.left
    }

    pub(crate) const fn height(&self) -> f64 {
        self.bottom - self.top
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Face {
    pub area: Area,
    /// How high the eyes are.
    pub eyes: f64,
}

/// What `pictures` found in a thumbnail. All places are parts of `size`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Picture {
    /// Width and height of the file.
    pub size: (u32, u32),
    /// The largest first.
    pub faces: Vec<Face>,
    pub words: Vec<Area>,
    /// The middle of the busiest part.
    pub middle: (f64, f64),
    /// Where the picture itself lies, without the margin that its words got.
    pub own: Area,
    /// How much each part of a grid of 32 x 18 matters, from 0 to 99, line by line. Without it every part matters alike.
    pub matters: Vec<u8>,
}

pub(crate) const COLUMNS: usize = 32;
pub(crate) const ROWS: usize = 18;

/// Sums over the grid of what matters, so that any part of it can be asked in one step. Upright line by upright line,
/// because a strip needs whole ones.
#[derive(Clone, Debug)]
pub(crate) struct Sums(Box<[Strip; COLUMNS + 1]>);

/// The sums from the left edge to one upright line, for every line of the grid. The difference of two is a strip.
pub(crate) type Strip = [f64; ROWS + 1];

/// A height in the grid: the line above it, and how far below that line it is.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Level {
    line: usize,
    part: f64,
}

impl Level {
    pub fn at(y: f64) -> Self {
        let y = (y * ROWS as f64).max(0.0).min(ROWS as f64);
        let line = (y as usize).min(ROWS - 1);
        Self {
            line,
            part: y - line as f64,
        }
    }

    pub fn of(self, strip: &Strip) -> f64 {
        strip[self.line] * (1.0 - self.part) + strip[self.line + 1] * self.part
    }
}

impl Sums {
    fn of(grid: impl Fn(usize) -> f64) -> Self {
        let mut sums = Box::new([[0.0; ROWS + 1]; COLUMNS + 1]);
        for y in 0..ROWS {
            let mut line = 0.0;
            for x in 0..COLUMNS {
                line += grid(y * COLUMNS + x);
                sums[x + 1][y + 1] = sums[x + 1][y] + line;
            }
        }
        Self(sums)
    }

    fn all(&self) -> f64 {
        self.0[COLUMNS][ROWS]
    }

    /// The strip between two upright lines, from 0 to 1.
    pub fn strip(&self, from: f64, to: f64) -> Strip {
        let place = |x: f64| {
            let x = (x * COLUMNS as f64).max(0.0).min(COLUMNS as f64);
            let column = (x as usize).min(COLUMNS - 1);
            (&self.0[column], &self.0[column + 1], x - column as f64)
        };
        let ((a, after_a, f), (b, after_b, g)) = (place(from), place(to));
        std::array::from_fn(|y| {
            b[y] * (1.0 - g) + after_b[y] * g - (a[y] * (1.0 - f) + after_a[y] * f)
        })
    }
}

/// A picture as the search sees it.
#[derive(Clone, Debug)]
pub(crate) struct Look {
    /// Width to height of the file, with its margin.
    pub ratio: f64,
    /// The same of the picture as it was published.
    pub whole: f64,
    pub own: Area,
    /// Up to four. An audience does not count, and a face that the photograph itself cuts ends where the photograph ends.
    pub faces: Vec<Area>,
    /// The height of the tallest face.
    pub tall: f64,
    pub words: Vec<Area>,
    /// The area of all words together, and which part of it each has.
    pub mass: f64,
    pub parts: Vec<f64>,
    /// Where the middle of a crop should be.
    pub x: f64,
    pub y: f64,
    pub sums: Sums,
    /// The same with what stands out counting more.
    pub hard: Sums,
    pub all: f64,
    /// Where on the grid the last crop was found. The next one is mostly near it.
    pub last: Cell<u32>,
}

impl Look {
    pub fn of(picture: &Picture) -> Self {
        let own = picture.own;
        let tallest = picture
            .faces
            .iter()
            .map(|face| face.area.height())
            .fold(0.0, f64::max);
        let counts =
            |face: &&Face| face.area.height() >= 0.6 * tallest && face.area.height() >= 0.05;
        let people: Vec<&Face> = picture.faces.iter().filter(counts).take(4).collect();
        let faces: Vec<Area> = people
            .iter()
            .map(|Face { area, .. }| Area {
                left: own.left.max(area.left),
                top: own.top.max(area.top),
                right: own.right.min(area.right),
                bottom: own.bottom.min(area.bottom),
            })
            .collect();
        let (x, y) = if faces.is_empty() {
            picture.middle
        } else {
            let left = faces
                .iter()
                .map(|face| face.left)
                .fold(f64::INFINITY, f64::min);
            let right = faces
                .iter()
                .map(|face| face.right)
                .fold(f64::NEG_INFINITY, f64::max);
            let eyes: f64 = people.iter().map(|face| face.eyes).sum();
            ((left + right) / 2.0, eyes / people.len() as f64)
        };
        let ratio = f64::from(picture.size.0) / f64::from(picture.size.1);
        let mass: f64 = picture
            .words
            .iter()
            .map(|word| word.width() * word.height())
            .sum();
        let mass = if mass == 0.0 { 1.0 } else { mass };
        let grid = |at: usize| {
            picture
                .matters
                .get(at)
                .map_or(1.0, |value| f64::from(*value))
        };
        let sums = Sums::of(grid);
        Self {
            ratio,
            whole: ratio * own.width() / own.height(),
            own,
            tall: faces.iter().map(Area::height).fold(0.0, f64::max),
            faces,
            words: picture.words.clone(),
            parts: picture
                .words
                .iter()
                .map(|word| word.width() * word.height() / mass)
                .collect(),
            mass,
            x,
            y,
            // A picture in which nothing matters loses everything everywhere.
            all: sums.all().max(1.0),
            last: Cell::new(0),
            hard: Sums::of(|at| grid(at) * grid(at) / 99.0),
            sums,
        }
    }
}
