//! The light on a wide window: what each video needs for it, which is its slot, its words, and the extra height of its row.
//!
//! The extra height follows from the words, and the width of the words from where the row stands. So it is worked out until
//! it holds. `tall` has the light for narrow windows, and `course` does the same for a sheet of a list with less work.

use std::collections::HashMap;

use crate::{
    arrange::Block,
    crop::{Care, Lit, Was, lawful, whole_in_a_slot},
    draft::{Draft, Give, Half, Panel, Panels},
    hold::{Held, WIDE},
    scale::room,
    search::Place,
    titles::Title,
};

/// What a picture beside the lit one keeps of itself at least. More than half, so that its middle stays where he aimed.
pub(crate) const KEEPS: f64 = 0.6;
/// Wider than any side: the picture takes all of it.
const ALL: f64 = 9999.0;
/// How often the extra height may change before it is taken as it is.
pub(crate) const TURNS: usize = 5;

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
    /// What its row must get on top of its own height.
    pub need: f64,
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

/// What is found out about the light, for every video. It outlives the page that it was found for.
#[derive(Clone, Debug, Default)]
pub(crate) struct Work {
    pub titles: Vec<Title>,
    pub held: Vec<Held>,
    pub give: Vec<Give>,
    /// What the row of a video gets on top of its own height while the video is in the light.
    pub open: Vec<Option<f64>>,
    memo: HashMap<Asked, Lit>,
}

impl Work {
    pub fn of(videos: usize) -> Self {
        Self {
            titles: Vec::new(),
            held: vec![Held::NONE; videos],
            give: vec![Give::default(); videos],
            open: vec![None; videos],
            memo: HashMap::new(),
        }
    }
}

/// A page whose lights are worked out.
#[derive(Debug)]
pub(crate) struct Lights<'a> {
    pub draft: Draft<'a>,
    pub work: Work,
    /// For each video, with its words below and above.
    pub slots: Vec<[Slot; 2]>,
}

impl<'a> Lights<'a> {
    pub fn of(draft: Draft<'a>) -> Self {
        let mut lights = Self {
            work: Work::of(draft.videos.len()),
            draft,
            slots: Vec::new(),
        };
        lights.settle();
        lights
    }

    /// Works out the extra height, the crops and the slots until they agree.
    pub fn settle(&mut self) {
        let (videos, count) = (self.draft.videos.len(), self.draft.rows.len());
        for r in 0..count {
            self.begin(r);
        }
        let turns = if self.draft.care == Care::Full {
            TURNS
        } else {
            2
        };
        for _ in 0..turns {
            self.work.titles = self.draft.set_titles();
            // Every crop first, because the cut gives way for all videos of the page.
            for r in 0..count {
                self.hold_row(r);
            }
            for r in 0..count {
                self.settle_row(r);
            }
            let most = self.most_open();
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
        if !self.draft.long {
            // A page that is seen at once gives every row the same, so it never changes its length.
            self.work.open.fill(Some(self.draft.extra));
        }
        self.slots.clear();
        for i in 0..videos {
            let open = self.work.open[i].unwrap_or(self.draft.extra);
            let both = Side::BOTH.map(|side| self.slot(i, side, open));
            self.slots.push(both);
        }
    }

    /// Forgets what a row needs in the light, but not what was found for its slots.
    pub fn begin(&mut self, r: usize) {
        let all = self.draft.rows[r].videos();
        self.work.give[all.clone()].fill(Give::default());
        self.work.open[all].fill(None);
    }

    /// The crops of the waiting pictures of a row.
    pub fn hold_row(&mut self, r: usize) {
        let held = self.draft.hold_row(r, self.reach(r));
        self.work.held[self.draft.rows[r].videos()].copy_from_slice(&held);
    }

    /// What the videos of a row need in the light. On a page that may be long all videos of a row open it equally far. So when
    /// the light goes to a neighbour, nothing moves but the light.
    pub fn settle_row(&mut self, r: usize) {
        let all = self.draft.rows[r].videos();
        for i in all.clone() {
            let open = self.settled(i, self.work.open[i]);
            self.work.open[i] = Some(open);
        }
        if !self.draft.long {
            return;
        }
        let most = highest(&self.work.open[all.clone()]);
        for i in all {
            self.work.open[i] = Some(most);
            self.give_way(i, most);
        }
    }

    /// What the row that needs the most gets, of those that are worked out.
    pub fn most_open(&self) -> f64 {
        highest(&self.work.open)
    }

    /// All rows share so many px more, or fewer.
    pub fn stretch(&mut self, more: f64) {
        let now: f64 = self.draft.heights().iter().sum();
        for height in &mut self.draft.lines.heights {
            *height = *height * (now + more) / now;
        }
    }

    /// How far the cut ever goes left and right of where it is when he comes, at the middle of a row.
    fn reach(&self, r: usize) -> (f64, f64) {
        let draft = &self.draft;
        let rest = draft.tops(0, draft.extra)[r];
        let (extra, last) = (draft.extra_of(r), draft.last());
        let here = draft.tops(r, extra)[r];
        let tops = [
            rest,
            here,
            here + extra,
            draft.tops(last, draft.extra_of(last))[r],
        ];
        let given = || {
            self.work
                .give
                .iter()
                .flat_map(|give| [give.below, give.above])
        };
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

    /// How much the cut must give way for a video: what its side lacks, where it is narrowest beside the words, for Play and
    /// "Not for me".
    pub fn missing(&self, i: usize, side: Side, open: f64) -> f64 {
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
            self.work.give[i].set(side, give);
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

    /// The slot of a lit picture and the block of its words. The law chooses the slot: the best one in which no face and no
    /// word is cut.
    pub fn slot(&mut self, i: usize, side: Side, open: f64) -> Slot {
        let draft = &self.draft;
        let (look, give) = (draft.videos[i].look, self.work.give[i].on(side));
        let row = Opened::of(draft, i, side, open, give);
        let slots = row.shapes();
        let whole = |slot: &(f64, f64)| (slot.0.round() as i32, slot.1.round() as i32);
        let asked = (i, slots.iter().map(whole).collect());
        let found = *self.work.memo.entry(asked).or_insert_with(|| {
            let held = &self.work.held[i];
            let was = Was {
                place: held.place,
                people: held.people,
            };
            let sides = row.lit(row.height, row.height * WIDE).sides;
            lawful(look, &slots, sides, was, draft.care)
        });
        row.words((found.width, found.height), found.crop.place, found.inside)
    }

    /// What the row of a video needs at most, whatever slot the law chooses. That takes no look at the picture.
    ///
    /// It is not always the highest slot: beside a lower picture there is more room, and the words may take a larger title
    /// that needs more than the picture left.
    pub fn need_at_most(&self, i: usize, side: Side, open: f64) -> f64 {
        let give = self.work.give[i].on(side);
        let row = Opened::of(&self.draft, i, side, open, give);
        let slots = row.shapes();
        let sides = row.lit(slots[0].1, slots[0].0).sides;
        // How wide a picture is changes nothing for the words, so each height counts once.
        let mut sizes = vec![whole_in_a_slot(self.draft.videos[i].look, &slots, sides)];
        for slot in slots {
            if sizes.iter().all(|size| (size.1 - slot.1).abs() > 1e-9) {
                sizes.push(slot);
            }
        }
        let nowhere = Place {
            width: 0.0,
            left: 0.0,
            top: 0.0,
        };
        let need = |size: (f64, f64)| row.words(size, nowhere, false).need;
        sizes.into_iter().map(need).fold(0.0, f64::max)
    }
}

fn highest(open: &[Option<f64>]) -> f64 {
    open.iter()
        .flatten()
        .copied()
        .fold(f64::NEG_INFINITY, f64::max)
}

/// The row of a video while the video is in the light.
struct Opened<'a> {
    draft: &'a Draft<'a>,
    video: usize,
    side: Side,
    open: f64,
    give: f64,
    top: f64,
    height: f64,
    caption: f64,
}

impl<'a> Opened<'a> {
    fn of(draft: &'a Draft<'a>, video: usize, side: Side, open: f64, give: f64) -> Self {
        let r = draft.row_of(video);
        Self {
            draft,
            video,
            side,
            open,
            give,
            top: draft.tops(r, open)[r],
            height: draft.lines.heights[r],
            caption: draft.captions()[r],
        }
    }

    /// How much higher than its row and its title a picture is.
    fn over(&self, high: f64) -> f64 {
        (high - (self.height + self.caption - self.draft.scale.gut - 2.0)).max(0.0)
    }

    /// The panel that a lit picture of this height gets when it wants to be so wide.
    fn lit(&self, high: f64, width: f64) -> Panel {
        let y = if self.side == Side::Below {
            self.top
        } else {
            self.top + self.open - self.over(high)
        };
        let aim = Aim {
            video: self.video,
            y,
            width,
            height: high,
        };
        self.draft.lit(aim, self.give)
    }

    fn shapes(&self) -> Vec<(f64, f64)> {
        let ratio = self.draft.videos[self.video].look.ratio;
        let most = self.height + self.caption + self.draft.scale.grow;
        shapes(ratio, self.height, most, &|high, width| {
            self.lit(high, width)
        })
    }

    /// The words beside a picture of this size.
    fn words(&self, (width, high): (f64, f64), place: Place, inside: bool) -> Slot {
        let Self {
            draft,
            side,
            open,
            top,
            height,
            caption,
            ..
        } = *self;
        let (scale, half) = (draft.scale, draft.half_of(self.video));
        let panel = self.lit(high, width);
        let (row, bottom) = (draft.rows[panel.row], panel.y + panel.height);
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
            |y: f64| draft.cut_at(y, self.give),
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
        let block = draft.videos[self.video]
            .said
            .arrange(scale, end - start, spare);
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
            let over = self.over(panel.height);
            let need = scale.words.low - 12.0 + block.height + scale.words.top + over;
            (panel.y - scale.words.top - block.height, need)
        };
        Slot {
            panel,
            place,
            inside,
            x: wish.max(start).min(start.max(end - block.width)),
            y,
            need,
            block,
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
        let (mut side, mut all) = (Panels::new(), Panels::new());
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
