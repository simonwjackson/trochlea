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

/// So near to an edge of the panel, in panel heights, the picture ends there. Its words stand as its maker put them: only an
/// edge that we cut asks for room.
const ENDS: f64 = 0.002;
/// Room beside an edge that asks for none.
const PLENTY: f64 = 9.0;

/// For sums that round.
const HAIR: f64 = 1e-6;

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
    /// Words nearer to an edge than they need, when that edge cuts the picture.
    pub const ROOM: f64 = 10.0;
    /// Words that have less room than they are high.
    pub const TIGHT: f64 = 12.0;
    /// The part of the panel that shows the continued margin of a picture, for each tenth of its width or height.
    pub const MARGIN: f64 = 5.0;
    /// How much of what matters is left out, with a face and without one.
    pub const LOST: f64 = 12.0;
    pub const LOST_BLIND: f64 = 40.0;
    /// Where the search is strict: a word that is cut in the middle, and the main person cut or gone.
    pub const HALF_WORD: f64 = 1e5;
    pub const NO_PERSON: f64 = 1e4;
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
    /// In the first of `shifts` no word is cut in the middle, and the main person stays. What breaks that wins only when
    /// nothing keeps it.
    pub strict: bool,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Best {
    pub cost: f64,
    pub place: Place,
    /// Where on the grid. Of two places with the same cost the first one is taken, in whatever order they were tried.
    pub number: u32,
}

/// Points around a face.
pub(crate) const RING_POINTS: usize = 12;

pub(crate) struct Ring {
    pub x: [f64; RING_POINTS],
    pub y: [f64; RING_POINTS],
}

pub(crate) fn ring() -> &'static Ring {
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

/// One distance of the picture to the left.
#[derive(Clone, Copy)]
struct Column {
    /// Its place on the grid.
    number: u32,
    left: f64,
    cost: f64,
    /// The sides of the panel, as parts of the picture.
    from: f64,
    to: f64,
    /// What it costs at least that a side cuts faces, however high the picture lies.
    sure: f64,
    /// Words that are in sight here if the row shows them, and those that a side cuts then. One bit for each word.
    shows: u64,
    cuts: u64,
}

/// What a column cuts through, from the top of the picture down.
struct Edges {
    /// What stands out between the sides, and how much an edge above or below costs there.
    between: Strip,
    price: f64,
    /// What stands out around both sides together. A side where the picture ends cuts through nothing.
    sides: Strip,
}

/// One height of the picture.
#[derive(Clone, Copy)]
struct Row {
    /// Its place on the grid.
    number: u32,
    top: f64,
    cost: f64,
    /// Where it cuts the picture.
    from: Level,
    to: Level,
    /// What an edge at the side costs, for each part that stands out.
    price: f64,
    /// Around the upper and the lower edge. Twice the same level where the picture ends.
    edges: [(Level, Level); 2],
    /// What it costs at least that the upper or lower edge cuts faces.
    sure: f64,
    /// Words that this row shows if the column does, and those of them that its upper or lower edge cuts.
    shows: u64,
    cuts: u64,
    /// Where `Scratch::faces` and `Scratch::words` have what this row does to them, when somebody asked.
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
    faces: Vec<FaceRow>,
    words: Vec<Option<WordRow>>,
    cramped: Vec<Cramped>,
    /// What each word costs at least when it is cut, for this size.
    cut_prices: Vec<f64>,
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
    /// Where it may not be cut in the middle at all.
    strict: bool,
}

impl Cramped {
    /// What it costs when words need so much room.
    fn price(&self, need: f64) -> f64 {
        self.at_least(need, need)
    }

    /// What it costs at least for all needs between these two.
    fn at_least(&self, least: f64, most: f64) -> f64 {
        let is_cut = self.cut > 0.0;
        let price = if is_cut {
            self.cut
        } else {
            price::ROOM * (0.25 + 0.75 * (least - self.inside) / least)
        };
        let tiny = tiny(self.high, most);
        let half = if self.strict && is_cut && tiny == 1.0 {
            price::HALF_WORD
        } else {
            0.0
        };
        self.weight * price * tiny + half
    }
}

/// Letters under 6 px are texture.
fn tiny(high: f64, need: f64) -> f64 {
    if high < need * 0.57 { 0.12 } else { 1.0 }
}

/// What it costs to cut a word. The guide's search keeps it as a smaller number.
fn cut_price(word: &Area) -> f64 {
    f64::from((price::WORDS * (0.6 + 8.0 * word.height())) as f32)
}

/// What it costs that an edge of this length, as a part of the picture, cuts through something, for each part that stands
/// out around it.
fn through(length: f64) -> f64 {
    price::THROUGH / (length * 2.0 * EDGE * (COLUMNS * ROWS) as f64 * 99.0)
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
    /// The same for each part of what matters.
    lost_part: f64,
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
        let lost = panel.dearer
            * if someone {
                price::LOST
            } else {
                price::LOST_BLIND
            };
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
            lost,
            lost_part: lost / look.all,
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
            sure: 0.0,
            shows: 0,
            cuts: 0,
        }
    }

    fn edges(&self, column: &Column) -> Edges {
        let hard = &self.look.hard;
        let side = |at: f64, cuts: bool| {
            let far = if cuts { EDGE } else { 0.0 };
            hard.strip(at - far, at + far)
        };
        let (left, right) = (
            side(column.from, column.from > 0.012),
            side(column.to, column.to < 0.988),
        );
        Edges {
            between: hard.strip(column.from, column.to),
            price: through(column.to - column.from),
            sides: std::array::from_fn(|y| left[y] + right[y]),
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
        let (from, to) = (-top / height, (1.0 - top) / height);
        let above = if self.someone() {
            0.0
        } else {
            price::ABOVE * from.max(0.0)
        };
        let edge = |at: f64, cuts: bool| {
            let far = if cuts { EDGE } else { 0.0 };
            (Level::at(at - far), Level::at(at + far))
        };
        Row {
            number,
            top,
            cost: (top + look.y * height - self.eye).abs()
                + panel.margin * 10.0 * beyond
                + near
                + above,
            from: Level::at(from),
            to: Level::at(to),
            price: through(to - from),
            edges: [edge(from, from > 0.012), edge(to, to < 0.988)],
            sure: 0.0,
            shows: 0,
            cuts: 0,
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

    /// How far a word is from the upper or the lower edge, of those that cut the picture.
    fn level(&self, start: f64, end: f64, top: f64, height: f64) -> f64 {
        let above = if top > -ENDS { PLENTY } else { start };
        let below = if top + height < 1.0 + ENDS {
            PLENTY
        } else {
            1.0 - end
        };
        above.min(below)
    }

    /// Whether the picture ends at the left and at the right side of the panel, for one shift. A side that leans always cuts.
    fn ends(&self, shift: &Shift, left: f64, width: f64) -> (bool, bool) {
        let panel = self.panel;
        (
            !panel.cut_left && left > shift.left - ENDS,
            !panel.cut_right && left + width < panel.aspect + shift.right + ENDS,
        )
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
            level: self.level(start, end, top, height),
            plate,
            tall: (end - start).min(0.2),
        })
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
            for (z, (row, shift)) in rows.iter().zip(shifts).enumerate() {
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
                if self.panel.strict && k == 0 && z == 0 && out > 1 {
                    cost += price::NO_PERSON;
                }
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

    /// What is lost of the words, whatever they need. Those that are cut or have little room go into `cramped`. Any number
    /// above `limit` when it is more than that for every need.
    fn words(
        &self,
        width: f64,
        left: f64,
        rows: &[Option<WordRow>],
        cramped: &mut Vec<Cramped>,
        limit: f64,
        mut cost: f64,
    ) -> f64 {
        cramped.clear();
        let look = self.look;
        let (most, least) = (self.needs[0], self.needs[self.needs.len() - 1]);
        let (mut crammed, mut sure) = (0.0f64, 0.0);
        for (z, (rows, shift)) in rows
            .chunks_exact(look.words.len())
            .zip(self.panel.shifts)
            .enumerate()
        {
            let (ends_left, ends_right) = self.ends(shift, left, width);
            for ((word, part), row) in look.words.iter().zip(&look.parts).zip(rows) {
                let (start, end) = (left + word.left * width, left + word.right * width);
                let there = row.filter(|row| {
                    end + row.plate > row.gone_left && start - row.plate < row.gone_right
                });
                let Some(row) = there else {
                    cost += shift.weight * self.word_lost * part;
                    continue;
                };
                // The guide's search keeps this as a smaller number, so the edges are the same here.
                let before = if ends_left { PLENTY } else { start - row.low };
                let behind = if ends_right { PLENTY } else { row.high - end };
                let inside = f64::from(row.level.min(before).min(behind) as f32);
                let cut = if inside < -0.004 {
                    cut_price(word)
                } else {
                    0.0
                };
                // Large letters want more room, as much as they are high.
                if z == 0 && inside < row.tall {
                    crammed = crammed.max((row.tall - inside) / 0.2);
                }
                if inside < most {
                    let word = Cramped {
                        inside,
                        cut,
                        weight: shift.weight * self.panel.dearer,
                        high: word.height() * width / look.ratio,
                        strict: self.panel.strict && z == 0,
                    };
                    if inside < least {
                        sure += word.at_least(least, most);
                        if cost + sure > limit + HAIR {
                            return f64::INFINITY;
                        }
                    }
                    cramped.push(word);
                }
            }
        }
        cost + price::TIGHT * crammed.min(1.0)
    }
}

impl Best {
    pub const NONE: Self = Self {
        cost: f64::INFINITY,
        place: Place {
            width: 0.0,
            left: 0.0,
            top: 0.0,
        },
        number: u32::MAX,
    };
}

/// What is known before a search. It never changes what is found, only how soon.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Start<'a> {
    /// These places of the grid may be good, because they were the best ones for nearly the same panel.
    At(&'a [u32]),
    /// Only places that are as good as this one count.
    From(Best),
}

/// Looks for the best crops for a panel: one for each distance in `needs`, the largest first, that words must keep from every
/// edge.
pub(crate) fn search(
    look: &Look,
    panel: &Panel,
    needs: &[f64],
    grid: Grid,
    start: Start,
    scratch: &mut Scratch,
    best: &mut [Best],
) {
    // Without words it does not matter what words need.
    let asked = if look.words.is_empty() {
        1
    } else {
        needs.len()
    };
    let search = Search::new(look, panel, &needs[..asked], grid);
    let found = &mut best[..asked];
    match start {
        Start::At(numbers) => {
            found.fill(Best::NONE);
            for number in numbers {
                search.try_one(scratch, *number, found);
            }
        }
        Start::From(known) => found.fill(Best {
            number: u32::MAX,
            ..known
        }),
    }
    search.try_all(scratch, found);
    let first = best[0];
    best[asked..].fill(first);
}

/// What a place may cost at most to be the best one for any need.
fn worst(best: &[Best]) -> f64 {
    best.iter()
        .map(|best| best.cost)
        .fold(f64::NEG_INFINITY, f64::max)
}

impl Scratch {
    /// Leaves out the columns and rows that cost more than `most` with the best row or column that there is, and sorts the
    /// others, the cheapest first. False when nothing is left.
    fn trim(&mut self, most: f64) -> bool {
        let (columns, rows) = (&mut self.columns, &mut self.rows);
        let least_column = columns
            .iter()
            .map(|column| column.cost)
            .fold(f64::INFINITY, f64::min);
        let least_row = rows
            .iter()
            .map(|row| row.cost)
            .fold(f64::INFINITY, f64::min);
        columns.retain(|column| column.cost + column.sure + least_row <= most);
        rows.retain(|row| row.cost + row.sure + least_column <= most);
        columns.sort_unstable_by(|a, b| (a.cost + a.sure).total_cmp(&(b.cost + b.sure)));
        rows.sort_unstable_by(|a, b| (a.cost + a.sure).total_cmp(&(b.cost + b.sure)));
        !columns.is_empty() && !rows.is_empty()
    }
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

    /// Works out for every column and row what they cost because they certainly cut faces.
    fn mark_faces(&self, size: Size, scratch: &mut Scratch) {
        let (width, high) = (size.width, size.width / self.look.ratio);
        let Some(shift) = self.panel.shifts.first() else {
            return;
        };
        // A slanted side is somewhere between these at every height of the panel.
        let lean = |slanted: bool| if slanted { SLOPE / 2.0 } else { 0.0 };
        let from = shift.left - lean(self.panel.cut_left);
        let to = self.panel.aspect + shift.right + lean(self.panel.cut_right);
        let away = price::AWAY * self.panel.dearer.powi(2);
        let ring = ring();
        // The price of all points between `start` and `start + long` that are not between `from` and `to`.
        let price =
            |k: usize, points: &[f64; RING_POINTS], start: f64, long: f64, from: f64, to: f64| {
                let (from, to) = (from - 0.006 - HAIR, to + 0.006 + HAIR);
                if start >= from && start + long <= to {
                    return 0.0;
                }
                let outside =
                    |point: &&f64| start + **point * long < from || start + **point * long > to;
                let price = outside_price(points.iter().filter(outside).count());
                shift.weight
                    * if k > 0 {
                        (price::HALF * price).min(away)
                    } else {
                        price::FACE * price
                    }
            };
        for (k, face) in self.look.faces.iter().enumerate() {
            for column in &mut scratch.columns {
                let start = column.left + face.left * width;
                column.sure += price(k, &ring.x, start, face.width() * width, from, to);
            }
            for row in &mut scratch.rows {
                let start = row.top + face.top * high;
                row.sure += price(k, &ring.y, start, face.height() * high, 0.0, 1.0);
            }
        }
    }

    /// Marks for every column and row which words they show and which ones they cut. Together the marks tell of nearly every
    /// place at once whether it cuts a word, and most places do.
    fn mark_words(&self, size: Size, scratch: &mut Scratch) {
        let (width, high) = (size.width, size.width / self.look.ratio);
        let Some(shift) = self.panel.shifts.first() else {
            return;
        };
        // A slanted side is somewhere between these at every height of the panel.
        let lean = |slanted: bool| if slanted { SLOPE / 2.0 } else { 0.0 };
        let (left, right) = (lean(self.panel.cut_left), lean(self.panel.cut_right));
        let (from, to) = (shift.left, self.panel.aspect + shift.right);
        scratch.cut_prices.clear();
        for (n, word) in self.look.words.iter().take(64).enumerate() {
            let tall = word.height() * high;
            let plate = PLATE * tall;
            let price = shift.weight * self.panel.dearer * cut_price(word);
            scratch.cut_prices.push(price * tiny(tall, self.needs[0]));
            for column in &mut scratch.columns {
                let (start, end) = (
                    column.left + word.left * width,
                    column.left + word.right * width,
                );
                let shows = end + plate > from + left + HAIR && start - plate < to - right - HAIR;
                let (ends_left, ends_right) = self.ends(shift, column.left, width);
                let cut = !ends_left && start < from - left - 0.004 - HAIR
                    || !ends_right && end > to + right + 0.004 + HAIR;
                column.shows |= u64::from(shows) << n;
                column.cuts |= u64::from(cut) << n;
            }
            for row in &mut scratch.rows {
                let (start, end) = (row.top + word.top * high, row.top + word.bottom * high);
                let shows = end + plate > HAIR && start - plate < 1.0 - HAIR;
                let cut = self.level(start, end, row.top, high) < -0.004 - HAIR;
                row.shows |= u64::from(shows) << n;
                row.cuts |= u64::from(cut) << n;
            }
        }
    }

    /// Tries the place of the grid that has this number.
    fn try_one(&self, scratch: &mut Scratch, number: u32, best: &mut [Best]) {
        let size = self.size(number >> 16);
        self.lay_out(size, scratch);
        self.mark_faces(size, scratch);
        self.mark_words(size, scratch);
        scratch
            .columns
            .retain(|column| column.number == number >> 8 & 0xff);
        scratch.rows.retain(|row| row.number == number & 0xff);
        self.try_size(scratch, size, best);
    }

    /// Tries the places of every size, the cheapest first.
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
            self.mark_faces(*size, scratch);
            if !scratch.trim(worst(best) - size.cost + HAIR) {
                continue;
            }
            self.mark_words(*size, scratch);
            self.try_size(scratch, *size, best);
        }
        scratch.sizes = sizes;
    }

    /// Tries the places that are laid out.
    ///
    /// Everything in a price is a loss. So a place is given up as soon as it costs more than the best one so far, and with
    /// it all columns and rows that are dearer.
    fn try_size(&self, scratch: &mut Scratch, size: Size, best: &mut [Best]) {
        let Scratch {
            columns,
            rows,
            faces,
            words,
            cramped,
            cut_prices,
            ..
        } = scratch;
        let shifts = self.panel.shifts.len();
        let (faces_in_row, words_in_row) = (
            self.look.faces.len() * shifts,
            self.look.words.len() * shifts,
        );
        let least_row = rows.first().map_or(0.0, |row| row.cost + row.sure);
        let mut limit = worst(best);
        for column in columns.iter() {
            let so_far = size.cost + column.cost;
            if so_far + least_row > limit + HAIR {
                continue;
            }
            let (mut matters, mut edges) = (None, None);
            for row in rows.iter_mut() {
                let cost = so_far + row.cost;
                if cost + row.sure > limit + HAIR {
                    break;
                }
                let mut cut = column.shows & row.shows & (column.cuts | row.cuts);
                let mut sure = cost + column.sure.max(row.sure);
                while cut != 0 && sure <= limit + HAIR {
                    sure += cut_prices[cut.trailing_zeros() as usize];
                    cut &= cut - 1;
                }
                if sure > limit + HAIR {
                    continue;
                }
                let matters: &Strip =
                    matters.get_or_insert_with(|| self.look.sums.strip(column.from, column.to));
                let seen = row.to.of(matters) - row.from.of(matters);
                let mut cost = cost + self.lost - self.lost_part * seen;
                if cost > limit {
                    continue;
                }
                let edges: &Edges = edges.get_or_insert_with(|| self.edges(column));
                cost += row.price * (row.to.of(&edges.sides) - row.from.of(&edges.sides));
                if cost > limit {
                    continue;
                }
                let between =
                    |(from, to): (Level, Level)| to.of(&edges.between) - from.of(&edges.between);
                cost += edges.price * (between(row.edges[0]) + between(row.edges[1]));
                if cost > limit {
                    continue;
                }
                let (face, word) = *row.known.get_or_insert_with(|| {
                    let at = (faces.len(), words.len());
                    self.know(size.width, row.top, faces, words);
                    at
                });
                let faces = &faces[face..face + faces_in_row];
                cost = self.faces(size.width, column.left, row.top, faces, limit, cost);
                if cost > limit {
                    continue;
                }
                cramped.clear();
                if words_in_row > 0 {
                    let words = &words[word..word + words_in_row];
                    cost = self.words(size.width, column.left, words, cramped, limit, cost);
                    if cost > limit {
                        continue;
                    }
                }
                let place = Place {
                    width: size.width,
                    left: column.left,
                    top: row.top,
                };
                let number = size.number << 16 | column.number << 8 | row.number;
                self.settle(best, cost, cramped, place, number);
                limit = worst(best);
            }
        }
    }

    /// Takes a place for every need that it is best for.
    fn settle(&self, best: &mut [Best], cost: f64, cramped: &[Cramped], place: Place, number: u32) {
        for (best, need) in best.iter_mut().zip(self.needs) {
            let mut cost = cost;
            for word in cramped.iter().filter(|word| word.inside < *need) {
                cost += word.price(*need);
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
