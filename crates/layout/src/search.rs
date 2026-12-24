//! Which part of a picture a panel shows. A picture is cut so that faces and words are whole and have room, or are not there.
//!
//! A panel is `aspect` wide at half its height and 1 high, so one search serves every panel of the same shape.
//!
//! Every place on a grid is tried. What a place costs has parts that depend on how far left the picture lies, parts that
//! depend on how high it lies, and a few that need both. So for each size of the picture the parts of every column and of
//! every row are worked out once. Everything in the price is a loss, so a place is given up as soon as it costs more than
//! the best one so far.

use crate::{
    look::{Area, COLUMNS, Level, Look, ROWS, Strip},
    scale::{CUT, SLOPE},
};

/// Words often stand on a plate that reaches this much of their height past them: it goes with them.
const PLATE: f64 = 0.3;
/// The eyes stand a little above the middle.
const EYE: f64 = 0.42;
/// An edge is felt this far on both sides, as a part of the picture.
const EDGE: f64 = 0.03;
/// The largest picture that is tried, against the smallest one that fills the panel.
const MOST: f64 = 2.2;

/// What a broken promise costs. Wishes about size and place cost 0 to 3.
pub(crate) mod price {
    /// For each twelfth of the outline of a face that is outside, to the power of 0.8.
    pub const FACE: f64 = 13.0;
    /// A face that nearly touches an edge.
    pub const NEAR: f64 = 5.0;
    /// The same as `FACE` for a second face, and for one that is left out.
    pub const HALF: f64 = 8.0;
    pub const AWAY: f64 = 50.0;
    pub const WORDS: f64 = 44.0;
    /// Words nearer to an edge than they need.
    pub const ROOM: f64 = 40.0;
    /// Words that have less room than they are high.
    pub const TIGHT: f64 = 12.0;
    /// The part of the panel that shows the continued margin of a picture, for each tenth of its width or height.
    pub const MARGIN: f64 = 5.0;
    /// How much of what matters is left out, with a face and without one.
    pub const LOST: f64 = 4.0;
    pub const LOST_BLIND: f64 = 9.0;
    /// An edge that cuts through something that stands out, for each side of the panel.
    pub const THROUGH: f64 = 26.0;
    /// What is cut off at the top of a picture without a face, because heads that nobody knows as faces are up there.
    pub const ABOVE: f64 = 14.0;
    /// A face that cannot be whole, and shows no eyes.
    pub const EYES: f64 = 60.0;
    /// A picture of people without one of them.
    pub const NOBODY: f64 = 260.0;
}

/// Where the two sides of a panel will stand, and how much that counts: the cut moves over a picture, and a lit neighbour
/// covers a part of it. In each of these places faces and words are whole, or not there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Shift {
    pub left: f64,
    pub right: f64,
    pub weight: f64,
}

/// No edge moves.
pub(crate) const STILL: [Shift; 1] = [Shift {
    left: 0.0,
    right: 0.0,
    weight: 1.0,
}];

/// Where a picture lies: the width of the whole of it, and its corner from the corner of the panel.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Place {
    pub width: f64,
    pub left: f64,
    pub top: f64,
}

/// A crop that this one moves from. It stays as close to it as it can.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Near {
    pub place: Place,
    pub hold: f64,
}

/// A closer look around a crop that was found before.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Around {
    pub place: Place,
    pub zoom: f64,
    pub across: f64,
    pub down: f64,
}

/// How fine the grid is.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Grid {
    Steps { zooms: u32, across: u32, down: u32 },
    Around(Around),
}

/// A panel that looks for its crop.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Panel<'a> {
    pub aspect: f64,
    /// Whether its left or right side is the cut.
    pub cut_left: bool,
    pub cut_right: bool,
    /// The price of a margin, and how much dearer everything is that is lost. The light never shows less than the dark did.
    pub margin: f64,
    pub dearer: f64,
    pub near: Option<Near>,
    /// How far the picture must reach, when the cut will move over it.
    pub cover: Option<(f64, f64)>,
    pub shifts: &'a [Shift],
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Best {
    pub cost: f64,
    pub place: Place,
}

/// Points around a face.
const RING_POINTS: usize = 12;

struct Ring {
    x: [f64; RING_POINTS],
    y: [f64; RING_POINTS],
}

fn ring() -> &'static Ring {
    static RING: std::sync::LazyLock<Ring> = std::sync::LazyLock::new(|| {
        let turn = |k: usize| k as f64 * std::f64::consts::PI / 6.0;
        Ring {
            x: std::array::from_fn(|k| 0.5 + turn(k).cos() / 2.0),
            y: std::array::from_fn(|k| 0.5 + turn(k).sin() / 2.0),
        }
    });
    &RING
}

/// `out` to the power of 0.8, for each number of points that are outside.
fn outside_price(out: usize) -> f64 {
    static PRICES: std::sync::LazyLock<[f64; RING_POINTS + 1]> =
        std::sync::LazyLock::new(|| std::array::from_fn(|out| (out as f64).powf(0.8)));
    PRICES[out]
}

/// Everything about one distance of the picture to the left.
struct Column {
    left: f64,
    cost: f64,
    /// What matters between the two sides of the panel, and what stands out there.
    seen: Strip,
    hard: Strip,
    /// What stands out around the left and the right side, and how wide that is. Nothing where the picture ends.
    sides: [Option<(Strip, f64)>; 2],
    /// How much of the picture lies between the sides.
    wide: f64,
}

/// Everything about one height of the picture.
struct Row {
    top: f64,
    cost: f64,
    from: Level,
    to: Level,
    high: f64,
    /// The same as `Column::sides`, for the upper and the lower edge.
    edges: [Option<(Level, Level, f64)>; 2],
}

/// A face at one height, for one shift.
#[derive(Clone, Copy)]
struct FaceRow {
    /// For each point of its outline: the least that the left side of the face may be, and the most.
    low: [f64; RING_POINTS],
    high: [f64; RING_POINTS],
    /// How far it is from the upper or lower edge.
    level: [f64; RING_POINTS],
    lowest: f64,
    highest: f64,
    closest: f64,
}

/// A word at one height, for one shift.
#[derive(Clone, Copy)]
struct WordRow {
    /// Beyond these it is not there at all.
    gone_left: f64,
    gone_right: f64,
    /// Between these it is whole.
    low: f64,
    high: f64,
    level: f64,
    plate: f64,
    tall: f64,
}

/// Room for the numbers of a search, so that thousands of searches ask for memory once.
#[derive(Default)]
pub(crate) struct Scratch {
    columns: Vec<Column>,
    rows: Vec<Row>,
    faces: Vec<FaceRow>,
    words: Vec<Option<WordRow>>,
    near_edge: Vec<Cramped>,
}

/// A word that has less room than the largest need, or is cut.
struct Cramped {
    inside: f64,
    /// 0 when it is whole.
    cut: f64,
    weight: f64,
    high: f64,
}

struct Search<'a> {
    look: &'a Look,
    panel: &'a Panel<'a>,
    needs: &'a [f64],
    /// The panel with both its slanted corners: where it begins, and how wide it is.
    start: f64,
    wide: f64,
    /// The same with everything that the picture must cover.
    from: f64,
    cover: f64,
    eye: f64,
    dear: f64,
    lost: f64,
    word_lost: f64,
}

impl<'a> Search<'a> {
    fn new(look: &'a Look, panel: &'a Panel<'a>, needs: &'a [f64]) -> Self {
        let corner = SLOPE / 2.0;
        let start = if panel.cut_left { -corner } else { 0.0 };
        let wide = panel.aspect + if panel.cut_right { corner } else { 0.0 } - start;
        let from = panel.cover.map_or(start, |cover| start.min(cover.0));
        let to = (start + wide).max(panel.cover.map_or(0.0, |cover| cover.1));
        let someone = !look.faces.is_empty();
        Self {
            look,
            panel,
            needs,
            start,
            wide,
            from,
            cover: to - from,
            eye: if someone { EYE } else { 0.5 },
            // Without a face nobody knows what matters, so as much as possible stays in sight.
            dear: if someone { 1.2 } else { 4.0 },
            lost: panel.dearer
                * if someone {
                    price::LOST
                } else {
                    price::LOST_BLIND
                },
            // Words that are left out are a small loss, or a large one when they are the picture.
            word_lost: panel.dearer * if someone { 1.5 } else { 7.0 },
        }
    }

    fn someone(&self) -> bool {
        !self.look.faces.is_empty()
    }

    /// The left side of the panel at a height, and the right one.
    fn left(&self, y: f64) -> f64 {
        if self.panel.cut_left {
            CUT * (y - 0.5)
        } else {
            0.0
        }
    }

    fn right(&self, y: f64) -> f64 {
        self.panel.aspect
            + if self.panel.cut_right {
                CUT * (y - 0.5)
            } else {
                0.0
            }
    }

    /// The smallest picture that fills the panel.
    fn base(&self) -> f64 {
        self.cover.max(self.look.ratio)
    }

    /// What a size of the picture costs, wherever it lies.
    fn zoom_cost(&self, width: f64) -> f64 {
        let height = width / self.look.ratio;
        let seen = self.wide / (width * height);
        let tall = if self.someone() {
            self.look.tall * height
        } else {
            0.34
        };
        let near = self.panel.near.map_or(0.0, |near| {
            near.hold * 9.0 * (width / near.place.width.max(self.base()) - 1.0).abs()
        });
        self.dear * (1.0 - seen)
            + 10.0 * (0.5 - seen).max(0.0)
            + 3.0 * (0.34 - tall).max(0.0)
            + near
    }

    fn column(&self, width: f64, left: f64) -> Column {
        let (look, panel) = (self.look, self.panel);
        let end = self.start + self.wide;
        let beyond = (left + look.own.left * width - self.start).max(0.0) / self.wide
            + (end - left - look.own.right * width).max(0.0) / self.wide;
        let near = panel.near.map_or(0.0, |near| {
            let was = near.place.left + look.x * near.place.width;
            near.hold * 3.0 * (left + look.x * width - was).abs() / panel.aspect
        });
        let (from, to) = ((self.start - left) / width, (end - left) / width);
        let side = |at: f64| {
            (
                look.hard.strip(at - EDGE, at + EDGE),
                (at + EDGE) - (at - EDGE),
            )
        };
        Column {
            left,
            cost: 1.5 * ((left + look.x * width) / panel.aspect - 0.5).abs()
                + panel.margin * 10.0 * beyond
                + near,
            seen: look.sums.strip(from, to),
            hard: look.hard.strip(from, to),
            sides: [
                (from > 0.012).then(|| side(from)),
                (to < 0.988).then(|| side(to)),
            ],
            wide: to - from,
        }
    }

    fn row(&self, width: f64, top: f64) -> Row {
        let (look, panel) = (self.look, self.panel);
        let height = width / look.ratio;
        let beyond = (top + look.own.top * height).max(0.0)
            + (1.0 - top - look.own.bottom * height).max(0.0);
        let near = panel.near.map_or(0.0, |near| {
            let was = near.place.top + look.y * near.place.width / look.ratio;
            near.hold * 2.0 * (top + look.y * height - was).abs()
        });
        let (from, to) = (-top / height, (1.0 - top) / height);
        let above = if self.someone() {
            0.0
        } else {
            price::ABOVE * from.max(0.0)
        };
        let edge = |at: f64| {
            (
                Level::at(at - EDGE),
                Level::at(at + EDGE),
                (at + EDGE) - (at - EDGE),
            )
        };
        Row {
            top,
            cost: (top + look.y * height - self.eye).abs()
                + panel.margin * 10.0 * beyond
                + near
                + above,
            from: Level::at(from),
            to: Level::at(to),
            high: to - from,
            edges: [
                (from > 0.012).then(|| edge(from)),
                (to < 0.988).then(|| edge(to)),
            ],
        }
    }

    fn face_row(&self, face: &Area, shift: &Shift, width: f64, top: f64) -> FaceRow {
        let height = width / self.look.ratio;
        let (wide, start, high) = (
            face.width() * width,
            top + face.top * height,
            face.height() * height,
        );
        let ring = ring();
        let y: [f64; RING_POINTS] = std::array::from_fn(|k| start + ring.y[k] * high);
        let low: [f64; RING_POINTS] =
            std::array::from_fn(|k| self.left(y[k]) + shift.left - ring.x[k] * wide);
        let far: [f64; RING_POINTS] =
            std::array::from_fn(|k| self.right(y[k]) + shift.right - ring.x[k] * wide);
        let level: [f64; RING_POINTS] = std::array::from_fn(|k| y[k].min(1.0 - y[k]));
        FaceRow {
            low,
            high: far,
            level,
            lowest: low.iter().copied().fold(f64::NEG_INFINITY, f64::max),
            highest: far.iter().copied().fold(f64::INFINITY, f64::min),
            closest: level.iter().copied().fold(f64::INFINITY, f64::min),
        }
    }

    /// Nothing when the word lies above or below the panel.
    fn word_row(&self, word: &Area, shift: &Shift, width: f64, top: f64) -> Option<WordRow> {
        let height = width / self.look.ratio;
        let (start, end) = (top + word.top * height, top + word.bottom * height);
        let plate = PLATE * (end - start);
        if end + plate <= 0.0 || start - plate >= 1.0 {
            return None;
        }
        let (from, to) = (start.max(0.0), end.min(1.0));
        let (left, right) = (
            (self.left(from), self.left(to)),
            (self.right(from), self.right(to)),
        );
        Some(WordRow {
            gone_left: left.0.min(left.1) + shift.left,
            gone_right: right.0.max(right.1) + shift.right,
            low: left.0.max(left.1) + shift.left,
            high: right.0.min(right.1) + shift.right,
            level: start.min(1.0 - end),
            plate,
            tall: (end - start).min(0.2),
        })
    }

    /// What the four sides of the panel cut through, and how much of what matters they leave out.
    fn matter(&self, column: &Column, row: &Row, limit: f64, mut cost: f64) -> f64 {
        let seen = row.to.of(&column.seen) - row.from.of(&column.seen);
        cost += self.lost * (1.0 - seen / self.look.all);
        if cost >= limit {
            return cost;
        }
        const WHOLE: f64 = (COLUMNS * ROWS) as f64 * 99.0;
        for (strip, wide) in column.sides.iter().flatten() {
            let through = row.to.of(strip) - row.from.of(strip);
            cost += price::THROUGH * through / (wide * row.high * WHOLE).max(1e-6);
        }
        for (from, to, high) in row.edges.iter().flatten() {
            let through = to.of(&column.hard) - from.of(&column.hard);
            cost += price::THROUGH * through / (column.wide * high * WHOLE).max(1e-6);
        }
        cost
    }

    /// What is lost of the faces. `rows` holds one for each face and shift.
    fn faces(
        &self,
        width: f64,
        left: f64,
        top: f64,
        rows: &[FaceRow],
        limit: f64,
        mut cost: f64,
    ) -> f64 {
        let height = width / self.look.ratio;
        let shifts = self.panel.shifts;
        let mut nobody = self.someone();
        for ((k, face), rows) in self
            .look
            .faces
            .iter()
            .enumerate()
            .zip(rows.chunks_exact(shifts.len()))
        {
            let at = left + face.left * width;
            let mut worst = 0;
            for (row, shift) in rows.iter().zip(shifts) {
                let gap = row.closest.min(at - row.lowest).min(row.highest - at);
                let out = if gap < -0.006 {
                    let outside = |point: &usize| {
                        row.level[*point]
                            .min(at - row.low[*point])
                            .min(row.high[*point] - at)
                            < -0.006
                    };
                    (0..RING_POINTS).filter(outside).count()
                } else {
                    0
                };
                if out > 0 {
                    cost += shift.weight
                        * if out == RING_POINTS && k > 0 {
                            price::AWAY * self.panel.dearer.powi(2)
                        } else {
                            outside_price(out) * if k > 0 { price::HALF } else { price::FACE }
                        };
                } else {
                    let own = face.top < 0.02
                        || face.bottom > 0.98
                        || face.left < 0.02
                        || face.right > 0.98;
                    if gap < 0.03 && !own {
                        cost += shift.weight * if k > 0 { 2.0 } else { price::NEAR };
                    }
                }
                worst = worst.max(out);
                if shift.weight >= 0.9 && out < 5 {
                    nobody = false;
                }
            }
            // A face that cannot be whole still shows its eyes; a whole one its hair.
            let (start, high) = (top + face.top * height, face.height() * height);
            if worst > 0 && k == 0 {
                cost += price::EYES * ((start + 0.42 * high - 0.48).abs() - 0.12).max(0.0);
            } else if worst == 0 {
                cost += 2.5 * (0.2 * high - start).max(0.0);
            }
            if cost >= limit {
                return cost;
            }
        }
        if nobody { cost + price::NOBODY } else { cost }
    }

    /// What is lost of the words, whatever they need. Those that are cut or have little room go into `cramped`.
    fn words(
        &self,
        width: f64,
        left: f64,
        rows: &[Option<WordRow>],
        cramped: &mut Vec<Cramped>,
        mut cost: f64,
    ) -> f64 {
        cramped.clear();
        let most = self.needs[0];
        let mut crammed = 0.0f64;
        for (z, (rows, shift)) in rows
            .chunks_exact(self.look.words.len())
            .zip(self.panel.shifts)
            .enumerate()
        {
            for (word, row) in self.look.words.iter().zip(rows) {
                let (start, end) = (left + word.left * width, left + word.right * width);
                let there = row.filter(|row| {
                    end + row.plate > row.gone_left && start - row.plate < row.gone_right
                });
                let Some(row) = there else {
                    cost += shift.weight * self.word_lost * word.width() * word.height()
                        / self.look.mass;
                    continue;
                };
                // The guide's search keeps these two as smaller numbers, so the edges are the same here.
                let inside = f64::from(row.level.min(start - row.low).min(row.high - end) as f32);
                let cut = if inside < -0.004 {
                    f64::from((price::WORDS * (0.6 + 8.0 * word.height())) as f32)
                } else {
                    0.0
                };
                // Large letters want more room, as much as they are high.
                if z == 0 && inside < row.tall {
                    crammed = crammed.max((row.tall - inside) / 0.2);
                }
                if inside < most {
                    cramped.push(Cramped {
                        inside,
                        cut,
                        weight: shift.weight * self.panel.dearer,
                        high: word.height() * width / self.look.ratio,
                    });
                }
            }
        }
        cost + price::TIGHT * crammed.min(1.0)
    }
}

/// The best crops for a panel: one for each distance in `needs`, the largest first, that words must keep from an edge.
pub(crate) fn search(
    look: &Look,
    panel: &Panel,
    needs: &[f64],
    grid: Grid,
    scratch: &mut Scratch,
) -> Vec<Best> {
    let search = Search::new(look, panel, needs);
    let nowhere = Best {
        cost: f64::INFINITY,
        place: Place {
            width: 0.0,
            left: 0.0,
            top: 0.0,
        },
    };
    let mut best = vec![nowhere; needs.len()];
    match grid {
        Grid::Steps {
            zooms,
            across,
            down,
        } => {
            for zoom in 0..=zooms {
                let width =
                    search.base() * (1.0 + (MOST - 1.0) * f64::from(zoom) / f64::from(zooms));
                let (free_x, free_y) = (width - search.cover, width / look.ratio - 1.0);
                let steps = |free: f64, most: u32| if free < 0.004 { 0 } else { most };
                let lefts = (0..=steps(free_x, across))
                    .map(|i| search.from - free_x * f64::from(i) / f64::from(across));
                let tops =
                    (0..=steps(free_y, down)).map(|j| -free_y * f64::from(j) / f64::from(down));
                try_all(&search, width, lefts, tops, &mut best, scratch);
            }
        }
        Grid::Around(around) => {
            let was = around.place;
            for i in -4..=4 {
                let step = |much: f64, n: i32| much * f64::from(n) / 4.0;
                let width = search.base().max(was.width * (1.0 + step(around.zoom, i)));
                let grown = width / was.width;
                let left = was.left - look.x * was.width * (grown - 1.0);
                let top = was.top - look.y * was.width / look.ratio * (grown - 1.0);
                let furthest = search.from + search.cover - width;
                let lefts =
                    (-4..=4).map(|j| search.from.min(furthest.max(left + step(around.across, j))));
                let tops = (-4..=4)
                    .map(|k| 0f64.min((1.0 - width / look.ratio).max(top + step(around.down, k))));
                try_all(&search, width, lefts, tops, &mut best, scratch);
            }
        }
    }
    best
}

/// Tries one size of the picture at all these places, column by column.
fn try_all(
    search: &Search,
    width: f64,
    lefts: impl Iterator<Item = f64>,
    tops: impl Iterator<Item = f64>,
    best: &mut [Best],
    scratch: &mut Scratch,
) {
    let worst = |best: &[Best]| {
        best.iter()
            .map(|best| best.cost)
            .fold(f64::NEG_INFINITY, f64::max)
    };
    let mut limit = worst(best);
    let whole = search.zoom_cost(width);
    if whole >= limit {
        return;
    }
    let Scratch {
        columns,
        rows,
        faces,
        words,
        near_edge,
    } = scratch;
    rows.clear();
    rows.extend(tops.map(|top| search.row(width, top)));
    let least_row = rows
        .iter()
        .map(|row| row.cost)
        .fold(f64::INFINITY, f64::min);
    columns.clear();
    for left in lefts {
        columns.push(search.column(width, left));
    }
    let shifts = search.panel.shifts;
    let (faces_in_row, words_in_row) = (
        search.look.faces.len() * shifts.len(),
        search.look.words.len() * shifts.len(),
    );
    faces.clear();
    words.clear();
    for row in rows.iter() {
        for face in &search.look.faces {
            faces.extend(
                shifts
                    .iter()
                    .map(|shift| search.face_row(face, shift, width, row.top)),
            );
        }
        for shift in shifts {
            words.extend(
                search
                    .look
                    .words
                    .iter()
                    .map(|word| search.word_row(word, shift, width, row.top)),
            );
        }
    }
    for column in columns.iter() {
        let so_far = whole + column.cost;
        if so_far + least_row >= limit {
            continue;
        }
        for (n, row) in rows.iter().enumerate() {
            let cost = so_far + row.cost;
            if cost >= limit {
                continue;
            }
            let cost = search.matter(column, row, limit, cost);
            if cost >= limit {
                continue;
            }
            let faces = &faces[n * faces_in_row..(n + 1) * faces_in_row];
            let mut cost = search.faces(width, column.left, row.top, faces, limit, cost);
            if cost >= limit {
                continue;
            }
            near_edge.clear();
            if words_in_row > 0 {
                let words = &words[n * words_in_row..(n + 1) * words_in_row];
                cost = search.words(width, column.left, words, near_edge, cost);
                if cost >= limit {
                    continue;
                }
            }
            let place = Place {
                width,
                left: column.left,
                top: row.top,
            };
            for (best, need) in best.iter_mut().zip(search.needs) {
                let mut cost = cost;
                for word in near_edge.iter().filter(|word| word.inside < *need) {
                    // Letters under 6 px are texture.
                    let tiny = if word.high < need * 0.57 { 0.12 } else { 1.0 };
                    let lost = if word.cut > 0.0 {
                        word.cut
                    } else {
                        price::ROOM * (0.25 + 0.75 * (need - word.inside) / need)
                    };
                    cost += word.weight * lost * tiny;
                    if cost >= best.cost {
                        break;
                    }
                }
                if cost < best.cost {
                    *best = Best { cost, place };
                }
            }
            limit = worst(best);
        }
    }
}
