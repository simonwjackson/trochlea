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
    /// Where on the grid. Of two places with the same cost the first one is taken, in whatever order they were tried.
    pub number: u32,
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

/// One distance of the picture to the left. What takes time is worked out when somebody needs it.
#[derive(Clone, Copy)]
struct Column {
    /// Its place on the grid.
    number: u32,
    left: f64,
    cost: f64,
    /// The sides of the panel, as parts of the picture.
    from: f64,
    to: f64,
    /// Where `Scratch::seen` has the rest.
    seen: Option<usize>,
}

/// One height of the picture.
#[derive(Clone, Copy)]
struct Row {
    /// Its place on the grid.
    number: u32,
    top: f64,
    cost: f64,
    /// Where `Scratch::cuts` has the rest.
    cuts: Option<usize>,
}

/// What a column leaves out and cuts through.
struct Seen {
    /// What matters between the two sides of the panel, from the top of the picture down.
    matters: Strip,
    /// What the column loses of it, however high the picture lies.
    lost: f64,
    edges: Option<Edges>,
}

/// What stands out between the sides, and around each of them with how wide that is. Nothing where the picture ends.
struct Edges {
    between: Strip,
    sides: [Option<(Strip, f64)>; 2],
}

/// Where a row cuts the picture.
#[derive(Clone, Copy)]
struct Cuts {
    /// What the row loses of the picture, however far left that lies.
    lost: f64,
    from: Level,
    to: Level,
    high: f64,
    /// What stands out around the upper and the lower edge.
    edges: [Option<(Level, Level, f64)>; 2],
    /// Where `Scratch::faces` and `Scratch::words` have what this row does to them.
    known: Option<(usize, usize)>,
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

/// Room for the numbers of a search, so that thousands of searches ask for memory once. All but `sizes` is about one size
/// of the picture.
#[derive(Default)]
pub(crate) struct Scratch {
    sizes: Vec<Size>,
    /// The cheapest first.
    columns: Vec<Column>,
    rows: Vec<Row>,
    seen: Vec<Seen>,
    cuts: Vec<Cuts>,
    faces: Vec<FaceRow>,
    words: Vec<Option<WordRow>>,
    cramped: Vec<Cramped>,
}

/// One size of the picture, and what it costs wherever the picture lies.
#[derive(Clone, Copy)]
struct Size {
    number: u32,
    width: f64,
    cost: f64,
}

/// A word that has less room than it needs, or is cut.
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
    /// The largest first.
    needs: &'a [f64],
    grid: Grid,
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
    fn new(look: &'a Look, panel: &'a Panel<'a>, needs: &'a [f64], grid: Grid) -> Self {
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
            grid,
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

    fn column(&self, width: f64, left: f64, number: u32) -> Column {
        let (look, panel) = (self.look, self.panel);
        let end = self.start + self.wide;
        let beyond = (left + look.own.left * width - self.start).max(0.0) / self.wide
            + (end - left - look.own.right * width).max(0.0) / self.wide;
        let near = panel.near.map_or(0.0, |near| {
            let was = near.place.left + look.x * near.place.width;
            near.hold * 3.0 * (left + look.x * width - was).abs() / panel.aspect
        });
        Column {
            number,
            left,
            cost: 1.5 * ((left + look.x * width) / panel.aspect - 0.5).abs()
                + panel.margin * 10.0 * beyond
                + near,
            from: (self.start - left) / width,
            to: (end - left) / width,
            seen: None,
        }
    }

    fn seen(&self, column: &Column) -> Seen {
        let matters = self.look.sums.strip(column.from, column.to);
        Seen {
            lost: self.lost * (1.0 - matters[ROWS] / self.look.all),
            matters,
            edges: None,
        }
    }

    fn edges(&self, column: &Column) -> Edges {
        let hard = &self.look.hard;
        let side = |at: f64| (hard.strip(at - EDGE, at + EDGE), (at + EDGE) - (at - EDGE));
        Edges {
            between: hard.strip(column.from, column.to),
            sides: [
                (column.from > 0.012).then(|| side(column.from)),
                (column.to < 0.988).then(|| side(column.to)),
            ],
        }
    }

    fn row(&self, width: f64, top: f64, number: u32) -> Row {
        let (look, panel) = (self.look, self.panel);
        let height = width / look.ratio;
        let beyond = (top + look.own.top * height).max(0.0)
            + (1.0 - top - look.own.bottom * height).max(0.0);
        let near = panel.near.map_or(0.0, |near| {
            let was = near.place.top + look.y * near.place.width / look.ratio;
            near.hold * 2.0 * (top + look.y * height - was).abs()
        });
        let above = if self.someone() {
            0.0
        } else {
            price::ABOVE * (-top / height).max(0.0)
        };
        Row {
            number,
            top,
            cost: (top + look.y * height - self.eye).abs()
                + panel.margin * 10.0 * beyond
                + near
                + above,
            cuts: None,
        }
    }

    fn cuts(&self, width: f64, top: f64) -> Cuts {
        let (look, height) = (self.look, width / self.look.ratio);
        let (from, to) = (-top / height, (1.0 - top) / height);
        let edge = |at: f64| {
            let (from, to) = (at - EDGE, at + EDGE);
            (Level::at(from), Level::at(to), to - from)
        };
        let levels = (Level::at(from), Level::at(to));
        let seen = levels.1.of(&look.whole_strip) - levels.0.of(&look.whole_strip);
        Cuts {
            lost: self.lost * (1.0 - seen / look.all),
            from: levels.0,
            to: levels.1,
            high: to - from,
            edges: [
                (from > 0.012).then(|| edge(from)),
                (to < 0.988).then(|| edge(to)),
            ],
            known: None,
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

    /// What the four sides of the panel cut through.
    fn through(column: &Column, edges: &Edges, row: &Cuts, mut cost: f64) -> f64 {
        const WHOLE: f64 = (COLUMNS * ROWS) as f64 * 99.0;
        for (strip, wide) in edges.sides.iter().flatten() {
            let through = row.to.of(strip) - row.from.of(strip);
            cost += price::THROUGH * through / (wide * row.high * WHOLE).max(1e-6);
        }
        for (from, to, high) in row.edges.iter().flatten() {
            let through = to.of(&edges.between) - from.of(&edges.between);
            cost += price::THROUGH * through / ((column.to - column.from) * high * WHOLE).max(1e-6);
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
            if cost > limit {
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
                if inside < self.needs[0] {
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

/// What is known before a search.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Start {
    Anywhere,
    /// This place of the grid is good, because it was the best one for words that need nearly the same.
    At(u32),
    /// Only places that are as good as this one count.
    From(Best),
}

/// The best crops for a panel: one for each distance in `needs`, the largest first, that words must keep from every edge.
pub(crate) fn search<const N: usize>(
    look: &Look,
    panel: &Panel,
    needs: &[f64; N],
    grid: Grid,
    start: Start,
    scratch: &mut Scratch,
) -> [Best; N] {
    // Without words it does not matter what words need.
    let asked = if look.words.is_empty() {
        &needs[..1]
    } else {
        needs
    };
    let search = Search::new(look, panel, asked, grid);
    let nowhere = Best {
        cost: f64::INFINITY,
        place: Place {
            width: 0.0,
            left: 0.0,
            top: 0.0,
        },
        number: u32::MAX,
    };
    let mut best = [nowhere; N];
    let found = &mut best[..asked.len()];
    match start {
        Start::Anywhere => {}
        Start::At(number) => search.try_one(scratch, number, found),
        Start::From(known) => found.fill(Best {
            number: u32::MAX,
            ..known
        }),
    }
    search.try_all(scratch, found);
    if asked.len() < N {
        best = [best[0]; N];
    }
    best
}

/// What a place may cost at most to be the best one for any need.
fn worst(best: &[Best]) -> f64 {
    best.iter()
        .map(|best| best.cost)
        .fold(f64::NEG_INFINITY, f64::max)
}

impl Search<'_> {
    fn sizes(&self) -> u32 {
        match self.grid {
            Grid::Steps { zooms, .. } => zooms + 1,
            Grid::Around(_) => 9,
        }
    }

    fn size(&self, number: u32) -> Size {
        let width = match self.grid {
            Grid::Steps { zooms, .. } => {
                self.base() * (1.0 + (MOST - 1.0) * f64::from(number) / f64::from(zooms))
            }
            Grid::Around(around) => {
                let step = around.zoom * (f64::from(number) - 4.0) / 4.0;
                self.base().max(around.place.width * (1.0 + step))
            }
        };
        Size {
            number,
            width,
            cost: self.zoom_cost(width),
        }
    }

    /// Lays out the columns and rows of a size.
    fn lay_out(&self, size: Size, scratch: &mut Scratch) {
        let (width, high) = (size.width, size.width / self.look.ratio);
        scratch.columns.clear();
        scratch.rows.clear();
        scratch.seen.clear();
        scratch.cuts.clear();
        scratch.faces.clear();
        scratch.words.clear();
        let mut column = |n: u32, left: f64| scratch.columns.push(self.column(width, left, n));
        let mut row = |n: u32, top: f64| scratch.rows.push(self.row(width, top, n));
        match self.grid {
            Grid::Steps { across, down, .. } => {
                let (free_x, free_y) = (width - self.cover, high - 1.0);
                let steps = |free: f64, most: u32| if free < 0.004 { 0 } else { most };
                for n in 0..=steps(free_x, across) {
                    column(n, self.from - free_x * f64::from(n) / f64::from(across));
                }
                for n in 0..=steps(free_y, down) {
                    row(n, -free_y * f64::from(n) / f64::from(down));
                }
            }
            Grid::Around(around) => {
                let was = around.place;
                let grown = width / was.width - 1.0;
                let left = was.left - self.look.x * was.width * grown;
                let top = was.top - self.look.y * was.width / self.look.ratio * grown;
                let furthest = self.from + self.cover - width;
                for n in 0..9 {
                    let step = |much: f64| much * (f64::from(n) - 4.0) / 4.0;
                    column(n, self.from.min(furthest.max(left + step(around.across))));
                    row(n, 0f64.min((1.0 - high).max(top + step(around.down))));
                }
            }
        }
    }

    /// Tries the place of the grid that has this number.
    fn try_one(&self, scratch: &mut Scratch, number: u32, best: &mut [Best]) {
        let size = self.size(number >> 16);
        self.lay_out(size, scratch);
        let (column, row) = ((number >> 8 & 0xff) as usize, (number & 0xff) as usize);
        if column < scratch.columns.len() && row < scratch.rows.len() {
            self.try_place(scratch, size, column, row, best);
        }
    }

    /// Tries the places of every size, the cheapest first.
    ///
    /// Everything in a price is a loss. So a place is given up as soon as it costs more than the best one so far, and with
    /// it all sizes, columns and rows that are dearer before anything is worked out for them.
    fn try_all(&self, scratch: &mut Scratch, best: &mut [Best]) {
        let mut sizes = std::mem::take(&mut scratch.sizes);
        sizes.clear();
        sizes.extend((0..self.sizes()).map(|number| self.size(number)));
        sizes.sort_unstable_by(|a, b| a.cost.total_cmp(&b.cost));
        for size in &sizes {
            if size.cost > worst(best) {
                break;
            }
            self.lay_out(*size, scratch);
            scratch
                .columns
                .sort_unstable_by(|a, b| a.cost.total_cmp(&b.cost));
            scratch
                .rows
                .sort_unstable_by(|a, b| a.cost.total_cmp(&b.cost));
            let least_row = scratch.rows[0].cost;
            for c in 0..scratch.columns.len() {
                let so_far = size.cost + scratch.columns[c].cost;
                if so_far + least_row > worst(best) {
                    break;
                }
                for r in 0..scratch.rows.len() {
                    if so_far + scratch.rows[r].cost > worst(best) {
                        break;
                    }
                    self.try_place(scratch, *size, c, r, best);
                }
            }
        }
        scratch.sizes = sizes;
    }

    /// Takes a place for every need that it is best for.
    fn try_place(&self, scratch: &mut Scratch, size: Size, c: usize, r: usize, best: &mut [Best]) {
        let limit = worst(best);
        let (column, row) = (scratch.columns[c], scratch.rows[r]);
        let mut cost = size.cost + column.cost + row.cost;
        let cuts = row.cuts.unwrap_or_else(|| {
            scratch.cuts.push(self.cuts(size.width, row.top));
            scratch.rows[r].cuts = Some(scratch.cuts.len() - 1);
            scratch.cuts.len() - 1
        });
        let cuts = &mut scratch.cuts[cuts];
        if cost + cuts.lost > limit {
            return;
        }
        let seen = column.seen.unwrap_or_else(|| {
            scratch.seen.push(self.seen(&column));
            scratch.columns[c].seen = Some(scratch.seen.len() - 1);
            scratch.seen.len() - 1
        });
        let seen = &mut scratch.seen[seen];
        if cost + seen.lost > limit {
            return;
        }
        let matters = cuts.to.of(&seen.matters) - cuts.from.of(&seen.matters);
        cost += self.lost * (1.0 - matters / self.look.all);
        if cost > limit {
            return;
        }
        let edges = seen.edges.get_or_insert_with(|| self.edges(&column));
        cost = Self::through(&column, edges, cuts, cost);
        if cost > limit {
            return;
        }
        let (faces, words) = *cuts.known.get_or_insert_with(|| {
            let at = (scratch.faces.len(), scratch.words.len());
            self.know(size.width, row.top, &mut scratch.faces, &mut scratch.words);
            at
        });
        let shifts = self.panel.shifts.len();
        let faces = &scratch.faces[faces..faces + self.look.faces.len() * shifts];
        cost = self.faces(size.width, column.left, row.top, faces, limit, cost);
        if cost > limit {
            return;
        }
        scratch.cramped.clear();
        if !self.look.words.is_empty() {
            let words = &scratch.words[words..words + self.look.words.len() * shifts];
            cost = self.words(size.width, column.left, words, &mut scratch.cramped, cost);
            if cost > limit {
                return;
            }
        }
        let place = Place {
            width: size.width,
            left: column.left,
            top: row.top,
        };
        let number = size.number << 16 | column.number << 8 | row.number;
        for (best, need) in best.iter_mut().zip(self.needs) {
            let mut cost = cost;
            for word in scratch.cramped.iter().filter(|word| word.inside < *need) {
                // Letters under 6 px are texture.
                let tiny = if word.high < need * 0.57 { 0.12 } else { 1.0 };
                let lost = if word.cut > 0.0 {
                    word.cut
                } else {
                    price::ROOM * (0.25 + 0.75 * (need - word.inside) / need)
                };
                cost += word.weight * lost * tiny;
                if cost > best.cost {
                    break;
                }
            }
            if cost < best.cost || cost == best.cost && number < best.number {
                *best = Best {
                    cost,
                    place,
                    number,
                };
            }
        }
    }

    /// What the height of a row does to faces and words.
    fn know(
        &self,
        width: f64,
        top: f64,
        faces: &mut Vec<FaceRow>,
        words: &mut Vec<Option<WordRow>>,
    ) {
        let shifts = self.panel.shifts;
        for face in &self.look.faces {
            faces.extend(
                shifts
                    .iter()
                    .map(|shift| self.face_row(face, shift, width, top)),
            );
        }
        for shift in shifts {
            let row = |word| self.word_row(word, shift, width, top);
            words.extend(self.look.words.iter().map(row));
        }
    }
}
