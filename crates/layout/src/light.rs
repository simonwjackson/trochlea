//! What each video needs in the light: its slot, its words, and the extra height of its row.
//!
//! The extra height follows from the words, and the width of the words from where the row stands. So it is worked out until
//! it holds. The crops of the waiting pictures follow from where the cut ever goes, so they are found here too.

use std::collections::HashMap;

use crate::{
    crop::{Crop, Lit, Was, Wish, crop, lawful},
    draft::{Draft, Give, Half, Panel, Panels},
    scale::{SLOPE, room},
    search::{Place, Shift},
    titles::{Title, set},
    video::MOST,
    words::Block,
};

const WIDE: f64 = 16.0 / 9.0;
/// What a picture beside the lit one keeps of itself at least. More than half, so that its middle stays where he aimed.
const KEEPS: f64 = 0.6;
/// Wider than any side: the picture takes all of it.
const ALL: f64 = 9999.0;
/// How often the extra height may change before it is taken as it is.
const TURNS: usize = 5;

/// Whether the words stand under the lit picture or over it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Side {
    Below,
    Above,
}

impl Side {
    pub const BOTH: [Self; 2] = [Self::Below, Self::Above];
}

impl Give {
    pub fn on(&self, side: Side) -> f64 {
        match side {
            Side::Below => self.below,
            Side::Above => self.above,
        }
    }

    fn set(&mut self, side: Side, give: f64) {
        match side {
            Side::Below => self.below = give,
            Side::Above => self.above = give,
        }
    }
}

/// The crop that a waiting picture keeps. `x` is where the picture lies on the page; it never changes.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Held {
    pub place: Place,
    pub people: u32,
    pub x: f64,
}

/// The place of a lit picture, and the block of its words.
#[derive(Clone, Debug)]
pub(crate) struct Slot {
    pub panel: Panel,
    pub place: Place,
    /// The whole picture stands inside the panel, with dark beside it.
    pub inside: bool,
    pub block: Block,
    pub x: f64,
    pub y: f64,
    pub end: Option<f64>,
    /// What its row must get on top of its own height.
    need: f64,
}

/// A panel that a lit picture asks for.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Aim {
    pub video: usize,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

/// The slots that were asked for, in whole px.
type Asked = (usize, Vec<(i32, i32)>);

/// A page whose lights are worked out.
#[derive(Debug)]
pub(crate) struct Lights<'a> {
    pub draft: Draft<'a>,
    pub titles: Vec<Title>,
    pub held: Vec<Held>,
    pub give: [Give; MOST],
    pub open: [f64; MOST],
    /// For each video, with its words below and above.
    pub slots: Vec<[Slot; 2]>,
    memo: HashMap<Asked, Lit>,
}

impl<'a> Lights<'a> {
    pub fn of(draft: Draft<'a>) -> Self {
        let mut lights = Self {
            draft,
            titles: Vec::new(),
            held: Vec::new(),
            give: [Give::default(); MOST],
            open: [0.0; MOST],
            slots: Vec::new(),
            memo: HashMap::new(),
        };
        lights.settle();
        lights
    }

    /// The videos in rows that the cut parts.
    fn parted(&self) -> std::ops::Range<usize> {
        usize::from(self.draft.alone)..self.draft.videos.len()
    }

    /// Works out the extra height, the crops and the slots until they agree.
    pub fn settle(&mut self) {
        self.give = [Give::default(); MOST];
        let (scale, count) = (self.draft.scale, self.draft.rows.len());
        if self.draft.alone {
            let words =
                self.draft.videos[0]
                    .said
                    .arrange(scale, scale.width - 2.0 * scale.pad, 0.0);
            let need = scale.words.top + words.height + scale.words.low - self.draft.captions()[0];
            self.draft.first = Some(need.max(20.0));
        }
        let mut open = [None; MOST];
        for _ in 0..TURNS {
            self.set_titles();
            self.hold();
            for i in self.parted() {
                open[i] = Some(self.settled(i, open[i]));
            }
            if self.draft.long {
                self.even(&mut open);
            }
            let most = open
                .iter()
                .flatten()
                .copied()
                .fold(f64::NEG_INFINITY, f64::max);
            let more = self.draft.extra - most;
            self.draft.extra = most;
            if more.abs() < 0.5 {
                break;
            }
            let now: f64 = self.draft.heights().iter().sum();
            let captions: f64 = self.draft.captions().iter().take(count).sum();
            if !self.draft.long && now + captions + most > self.draft.window - 40.0 {
                self.stretch(more);
            }
        }
        // A page that is seen at once gives every row the same, so it never changes its length.
        let extra = self.draft.extra;
        self.open = open.map(|open| open.filter(|_| self.draft.long).unwrap_or(extra));
        if let Some(first) = self.draft.first {
            self.open[0] = first;
        }
        self.slots.clear();
        for i in 0..self.draft.videos.len() {
            let both = Side::BOTH.map(|side| self.slot(i, side, self.open[i]));
            self.slots.push(both);
        }
    }

    /// All rows share so many px more, or fewer.
    pub fn stretch(&mut self, more: f64) {
        let now: f64 = self.draft.heights().iter().sum();
        for height in &mut self.draft.lines.heights {
            *height = *height * (now + more) / now;
        }
    }

    fn set_titles(&mut self) {
        let draft = &mut self.draft;
        if draft.long {
            draft.caps = draft.line_counts(&draft.least_room());
        }
        draft.title_room = draft.room_at_rest();
        let title = |i: usize| {
            let lines = draft.caps[draft.row_of(i)];
            set(
                &draft.videos[i].short,
                draft.scale.title.size,
                draft.title_room[i],
                lines,
            )
        };
        self.titles = (0..draft.videos.len()).map(title).collect();
    }

    /// The crop of every waiting picture. The cut will pass over it, so the picture reaches as far as the cut ever goes, and
    /// faces and words stand inside the part that always stays in sight.
    fn hold(&mut self) {
        let draft = &self.draft;
        let mut held = Vec::with_capacity(draft.videos.len());
        for r in 0..draft.rows.len() {
            let (rest, height) = (draft.tops(0, draft.extra_of(0))[r], draft.lines.heights[r]);
            let reach = self.reach(r, rest);
            draft.row_panels(r, rest, height, 0.0, |panel| {
                held.push(if draft.half_of(panel.video) == Half::Alone {
                    self.first(&panel)
                } else {
                    self.waits(&panel, reach)
                });
            });
        }
        self.held = held;
    }

    /// How far the cut ever goes left and right of where it is when he comes, at the middle of a row.
    fn reach(&self, r: usize, rest: f64) -> (f64, f64) {
        let draft = &self.draft;
        let (extra, last) = (draft.extra_of(r), draft.last());
        let here = draft.tops(r, extra)[r];
        let tops = [
            rest,
            here,
            here + extra,
            draft.tops(last, draft.extra_of(last))[r],
        ];
        let given = || self.give.iter().flat_map(|give| [give.below, give.above]);
        let gives = [given().fold(0.0, f64::min), given().fold(0.0, f64::max)];
        let half = draft.lines.heights[r] / 2.0;
        let lines = || {
            tops.iter()
                .flat_map(|top| gives.map(|give| draft.cut_at(top + half, give)))
        };
        let at = draft.cut_at(rest + half, 0.0);
        (
            lines().fold(f64::INFINITY, f64::min) - at,
            lines().fold(f64::NEG_INFINITY, f64::max) - at,
        )
    }

    fn waits(&self, panel: &Panel, (low, high): (f64, f64)) -> Held {
        let draft = &self.draft;
        let (scale, sides) = (draft.scale, panel.sides);
        let still = |weight: f64| Shift {
            left: 0.0,
            right: 0.0,
            weight,
        };
        let mut moves = Vec::with_capacity(4);
        // Beside the first video, which is in the light when he comes.
        if panel.row == 0 && panel.video > 0 && draft.half_of(panel.video) == draft.half_of(0) {
            let height = panel.height + draft.captions()[0] + scale.grow;
            let aim = Aim {
                video: 0,
                y: 0.0,
                width: height * WIDE,
                height,
            };
            let all = draft.beside(aim, 0.0, 0.0);
            let near = all
                .iter()
                .find(|near| near.video == panel.video)
                .unwrap_or(panel);
            moves.push(Shift {
                left: near.x - panel.x,
                right: near.x + near.width - panel.x - panel.width,
                weight: 1.0,
            });
            moves.push(still(0.5));
        } else {
            moves.push(still(1.0));
        }
        if panel.is_cut() {
            moves.extend([low, high].map(|by| Shift {
                left: if sides.left { by } else { 0.0 },
                right: if sides.right { by } else { 0.0 },
                weight: 0.3,
            }));
        }
        let lean = SLOPE * panel.height / 2.0;
        // The cut is half its width away from a panel, so the panel's own side moves as far as the cut does.
        let reach = (
            if sides.left { low - lean } else { 0.0 },
            if sides.right {
                panel.width + high + lean
            } else {
                panel.width
            },
        );
        let wish = Wish {
            near: None,
            light: false,
            reach: Some(reach),
            moves: Some(&moves),
        };
        Held::on(
            panel,
            &crop(
                draft.videos[panel.video].look,
                panel.width,
                panel.height,
                sides,
                wish,
            ),
        )
    }

    /// The first video that stands alone is whole, waiting and lit: exactly the picture as it was published, without the
    /// margin that small panels need.
    fn first(&self, panel: &Panel) -> Held {
        let look = self.draft.videos[0].look;
        if (panel.width / panel.height - look.whole).abs() < 0.02 {
            let width = panel.width / look.own.width();
            let left = -look.own.left * width;
            return Held {
                place: Place {
                    width,
                    left,
                    top: -look.own.top * width / look.ratio,
                },
                people: u32::try_from(look.faces.len()).unwrap_or(0),
                x: left,
            };
        }
        let wish = Wish {
            near: None,
            light: true,
            reach: None,
            moves: None,
        };
        Held::on(
            panel,
            &crop(look, panel.width, panel.height, panel.sides, wish),
        )
    }

    /// How much the cut must give way for a video: what its side lacks, where it is narrowest beside the words, for Play and
    /// "Not for me".
    fn missing(&self, i: usize, side: Side, open: f64) -> f64 {
        let draft = &self.draft;
        let (scale, r, half) = (draft.scale, draft.row_of(i), draft.half_of(i));
        let need = draft.videos[i].said.actions.column()
            + 2.0
            + scale.cut / 2.0
            + room(scale.focus.size)
            + 1.0;
        let mut y = draft.tops(r, open)[r];
        if side == Side::Below {
            y += draft.lines.heights[r] + draft.captions()[r];
        }
        let wide = if half == Half::Left {
            draft.cut_at(y, 0.0) - scale.pad
        } else {
            scale.width - scale.pad - draft.cut_at(y + open, 0.0)
        };
        half.sign() * (need - wide).max(0.0)
    }

    fn give_way(&mut self, i: usize, open: f64) {
        for side in Side::BOTH {
            let give = self.missing(i, side, open);
            self.give[i].set(side, give);
        }
    }

    /// The extra height that the row of a video needs while it is in the light.
    fn settled(&mut self, i: usize, was: Option<f64>) -> f64 {
        let mut open = was.filter(|_| self.draft.long).unwrap_or(self.draft.extra);
        for _ in 0..TURNS {
            self.give_way(i, open);
            let mut need = f64::NEG_INFINITY;
            for side in Side::BOTH {
                need = need.max(self.slot(i, side, open).need);
            }
            if (need - open).abs() < 0.3 {
                return need;
            }
            open = need;
        }
        open
    }

    /// All videos of a row open it equally far. So when the light goes to a neighbour, nothing moves but the light.
    fn even(&mut self, open: &mut [Option<f64>; MOST]) {
        for r in usize::from(self.draft.alone)..self.draft.rows.len() {
            let row = self.draft.rows[r];
            let all = row.from..row.from + row.n;
            let most = open[all.clone()]
                .iter()
                .flatten()
                .copied()
                .fold(f64::NEG_INFINITY, f64::max);
            for i in all {
                open[i] = Some(most);
                self.give_way(i, most);
            }
        }
    }

    /// The slot of a lit picture and the block of its words. The law chooses the slot: the best one in which no face and no
    /// word is cut.
    fn slot(&mut self, i: usize, side: Side, open: f64) -> Slot {
        let draft = &self.draft;
        let (scale, r, half) = (draft.scale, draft.row_of(i), draft.half_of(i));
        if half == Half::Alone {
            return self.slot_alone();
        }
        let (video, give) = (&draft.videos[i], self.give[i].on(side));
        let (top, height, caption) = (
            draft.tops(r, open)[r],
            draft.lines.heights[r],
            draft.captions()[r],
        );
        let over = |high: f64| (high - (height + caption - scale.gut - 2.0)).max(0.0);
        let lit = |high: f64, width: f64| {
            let y = if side == Side::Below {
                top
            } else {
                top + open - over(high)
            };
            let aim = Aim {
                video: i,
                y,
                width,
                height: high,
            };
            draft.lit(aim, give)
        };
        let slots = shapes(
            video.look.ratio,
            height,
            height + caption + scale.grow,
            &lit,
        );
        let asked = (
            i,
            slots
                .iter()
                .map(|slot| (slot.0.round() as i32, slot.1.round() as i32))
                .collect(),
        );
        let found = *self.memo.entry(asked).or_insert_with(|| {
            let held = &self.held[i];
            let was = Was {
                place: held.place,
                people: held.people,
            };
            lawful(video.look, &slots, lit(height, height * WIDE).sides, was)
        });
        let panel = lit(found.height, found.width);
        let (row, bottom) = (draft.rows[r], panel.y + panel.height);
        let neighbours = if half == Half::Left {
            row.k
        } else {
            row.n - row.k
        } > 1;
        // The words get the whole side, but never come nearer to the cut than the room that letters need.
        let (from, tall) = if side == Side::Below {
            let titles = if neighbours {
                top + height + caption - 1.5 * room(scale.title.size)
            } else {
                0.0
            };
            (bottom.max(titles) + scale.words.top, open)
        } else {
            let from = top + scale.words.low - 12.0;
            (from, panel.y - from - scale.words.top)
        };
        let (edge, clear) = (
            |y: f64| draft.cut_at(y, give),
            scale.cut / 2.0 + room(scale.focus.size) + 1.0,
        );
        let (start, end) = if half == Half::Left {
            (scale.pad, edge(from).min(edge(from + tall)) - clear)
        } else {
            (
                edge(from).max(edge(from + tall.max(60.0))) + clear,
                scale.width - scale.pad,
            )
        };
        let spare = if side == Side::Below {
            top + height + caption + open - from - scale.words.low
        } else {
            panel.y - scale.words.top - top - scale.words.low + 12.0
        };
        let block = video.said.arrange(scale, end - start, spare);
        let wish = if panel.sides.left {
            start
        } else {
            panel.x + scale.pad
        };
        let (y, need) = if side == Side::Below {
            (
                from,
                from - top + block.height + scale.words.low - height - caption,
            )
        } else {
            let need = scale.words.low - 12.0 + block.height + scale.words.top + over(panel.height);
            (panel.y - scale.words.top - block.height, need)
        };
        Slot {
            panel,
            place: found.crop.place,
            inside: found.inside,
            x: wish.max(start).min(start.max(end - block.width)),
            y,
            end: None,
            need,
            block,
        }
    }

    /// The first video that stands alone takes no more room in the light than it has.
    fn slot_alone(&self) -> Slot {
        let (draft, held) = (&self.draft, &self.held[0]);
        let (scale, height) = (draft.scale, draft.lines.heights[0]);
        let mut panel = Panel::NONE;
        draft.row_panels(0, 0.0, height, 0.0, |first| panel = first);
        Slot {
            panel,
            place: Place {
                left: held.x,
                ..held.place
            },
            inside: false,
            block: draft.videos[0]
                .said
                .arrange(scale, scale.width - 2.0 * scale.pad, 0.0),
            x: scale.pad,
            y: height + scale.words.top,
            end: Some(scale.width - scale.pad),
            need: 0.0,
        }
    }
}

impl Held {
    fn on(panel: &Panel, crop: &Crop) -> Self {
        Self {
            place: crop.place,
            people: crop.faults.people,
            x: panel.x + crop.place.left,
        }
    }
}

/// The shapes that a lit picture may take, the best first. Beside others it takes room from them, and a little more where
/// the cut takes a corner of it. Alone on its side it is as wide as its side, and as high as the whole picture asks for.
fn shapes(ratio: f64, height: f64, most: f64, lit: &impl Fn(f64, f64) -> Panel) -> Vec<(f64, f64)> {
    let ratio = ratio.clamp(1.5, 1.9);
    let full = lit(most, ALL).width;
    let shape = |high: f64, wide: f64| {
        let high = high.max(height);
        (lit(high, wide).width, high)
    };
    if lit(height, 0.0).width < full - 2.0 {
        let part = |k: f64| {
            [0.0, 0.13, 0.26].map(|more| shape(most * k, height.max(most * k) * (ratio + more)))
        };
        [1.0, 0.93, 0.86, 0.79].into_iter().flat_map(part).collect()
    } else {
        let whole = full / ratio;
        let part = |k: f64| shape(if k > 1.0 { whole } else { most.min(whole) } * k, ALL);
        [1.0, 0.94, 1.04, 1.08, 1.14, 1.2].map(part).to_vec()
    }
}

impl Draft<'_> {
    /// The lit panel. The others on its side get narrower, but the pictures in them hold still, and no edge of the lit panel
    /// moves inwards: so it never leaves the finger.
    fn lit(&self, aim: Aim, give: f64) -> Panel {
        let all = self.beside(aim, give, aim.y);
        all.iter()
            .find(|panel| panel.video == aim.video)
            .copied()
            .unwrap_or(Panel::NONE)
    }

    /// The lit panel and the others on its side, whose row waits at `row_y`.
    pub fn beside(&self, aim: Aim, give: f64, row_y: f64) -> Panels {
        let (r, half) = (self.row_of(aim.video), self.half_of(aim.video));
        let (mut side, mut all) = (Panels::none(), Panels::none());
        self.row_panels(r, row_y, self.lines.heights[r], give, |panel| {
            if self.half_of(panel.video) == half {
                side.push(panel);
            }
        });
        let mut at = Panel::NONE;
        self.row_panels(r, aim.y, aim.height, give, |panel| {
            if panel.video == aim.video {
                at = panel;
            }
        });
        if side.len() < 2 {
            all.push(at);
            return all;
        }
        let (scale, left) = (self.scale, half == Half::Left);
        let edge = |y: f64| self.cut_at(y, give) - half.sign() * scale.cut / 2.0;
        let outer = if left { 0.0 } else { scale.width };
        let space =
            (edge(aim.y + aim.height / 2.0) - outer).abs() - (side.len() - 1) as f64 * scale.gut;
        let others: f64 = side
            .iter()
            .filter(|panel| panel.video != aim.video)
            .map(|panel| panel.width)
            .sum();
        let width = aim
            .width
            .max(at.width)
            .min(at.width.max(space - KEEPS * others));
        let part = (space - width) / others;
        // From the outer edge to the cut.
        let mut x = outer;
        for n in 0..side.len() {
            let panel = side[if left { n } else { side.len() - 1 - n }];
            let on = panel.video == aim.video;
            let own = if on { width } else { panel.width * part };
            let mut next = Panel {
                x: if left { x } else { x - own },
                width: own,
                ..panel
            };
            x += half.sign() * (own + scale.gut);
            if on {
                (next.y, next.height) = (aim.y, aim.height);
            } else if panel.is_cut() {
                let edge = edge(row_y + panel.height / 2.0);
                if left {
                    next.width = edge - next.x;
                } else {
                    next.width = next.x + next.width - edge;
                    next.x = edge;
                }
            }
            all.push(next);
        }
        all
    }
}
