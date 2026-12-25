//! A page while it is worked out: rows, heights, and where the cut runs.
//!
//! The cut parts every row and runs on through the titles. It stands still, the upright edges between pictures too. Rows
//! only move up and down when the light comes to them, and slide past the cut as they do.

use crate::{
    crop::{Care, Leans},
    rows::{MOST_ROWS, MOST_WALLS, Row},
    scale::{CUT, Scale, room, slot},
    video::{MOST, Video},
};

/// Left of the cut, right of it, or neither: the first video that stands alone.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub enum Half {
    Left,
    Right,
    Alone,
}

impl Half {
    /// 1 on the left and -1 on the right, for distances that are the same on both sides.
    pub(crate) const fn sign(self) -> f64 {
        match self {
            Self::Left => 1.0,
            Self::Right => -1.0,
            Self::Alone => 0.0,
        }
    }
}

/// The panel of a picture. It is from `x` to `x + width` at half its height.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Panel {
    pub video: usize,
    pub row: usize,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    /// Which of its sides is the cut.
    pub sides: Leans,
}

impl Panel {
    pub const NONE: Self = Self {
        video: 0,
        row: 0,
        x: 0.0,
        y: 0.0,
        width: 0.0,
        height: 0.0,
        sides: Leans::NONE,
    };

    pub fn area(&self) -> f64 {
        self.width * self.height
    }

    pub fn is_cut(&self) -> bool {
        self.sides.left || self.sides.right
    }
}

/// In the order of the videos, unless something else is said.
pub(crate) type Panels = Vec<Panel>;

/// What moves while a page is worked out.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Lines {
    /// Where the cut is at the height `mid`.
    pub cut: f64,
    pub heights: [f64; MOST_ROWS],
    /// The upright edges of each row, left and right of the cut.
    pub walls: [[[f64; MOST_WALLS]; 2]; MOST_ROWS],
}

/// How far the cut gives way for a video in the light, with its words under it and over it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Give {
    pub below: f64,
    pub above: f64,
}

#[derive(Clone, Debug)]
pub(crate) struct Draft<'a> {
    pub scale: &'a Scale,
    pub videos: &'a [Video<'a>],
    pub rows: Vec<Row>,
    /// The height that the page may have to be seen at once.
    pub window: f64,
    /// The first video stands alone.
    pub alone: bool,
    /// The page may be longer than the window.
    pub long: bool,
    pub lines: Lines,
    pub mid: f64,
    /// How many lines the titles of each row have.
    pub caps: [u8; MOST_ROWS],
    /// Rows whose titles need two lines in some light.
    pub two: [bool; MOST_ROWS],
    /// What a row in the light gets on top of its own height.
    pub extra: f64,
    /// The same for a first video that stands alone.
    pub first: Option<f64>,
    /// The height of its words with the room above and below them.
    pub first_words: f64,
    /// The area that each video should have.
    pub want: [f64; MOST],
    pub title_room: Vec<f64>,
    pub total: f64,
    pub care: Care,
    /// A lit picture opens above its row.
    pub tall: bool,
    /// Only for a sheet of a list.
    pub sheet: Option<Sheet>,
}

/// What a sheet of a list has and a page has not.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Sheet {
    /// How many pictures a full row has left and right of the cut. A row that is not full keeps the size of its pictures and
    /// leaves the rest dark.
    pub full: (usize, usize),
    /// Room for a quiet line below the titles.
    pub under: f64,
    /// More rows will follow the last one.
    pub goes_on: bool,
    /// It lies right under the head of the list.
    pub first: bool,
}

impl Draft<'_> {
    pub fn last(&self) -> usize {
        self.rows.len() - 1
    }

    pub fn heights(&self) -> &[f64] {
        &self.lines.heights[..self.rows.len()]
    }

    /// The height of the titles under each row.
    pub fn captions(&self) -> [f64; MOST_ROWS] {
        let mut captions = [0.0; MOST_ROWS];
        let goes_on = self.sheet.is_some_and(|sheet| sheet.goes_on);
        for (r, caption) in captions.iter_mut().enumerate().take(self.rows.len()) {
            let slot = slot(self.scale.title, self.caps[r]);
            let own = if r == self.last() && !goes_on {
                (slot.above + slot.letters).ceil() + 3.0
            } else {
                slot.all
            };
            *caption = own + self.under();
        }
        captions
    }

    fn under(&self) -> f64 {
        self.sheet.map_or(0.0, |sheet| sheet.under)
    }

    /// What the row in the light gets on top of its own height, when nothing else is said.
    pub fn extra_of(&self, row: usize) -> f64 {
        if self.alone && row == 0 {
            self.first.unwrap_or(60.0)
        } else {
            self.extra
        }
    }

    /// What a first video that stands alone needs under it for its words, on top of the place of its title.
    pub fn first_opens(&self) -> f64 {
        (self.first_words - self.captions()[0]).max(20.0)
    }

    /// How wide a lit picture is that opens above its row. In a large upright window the full width would push the first
    /// video out of sight.
    pub fn lit_width(&self) -> f64 {
        const SHARE: f64 = 0.75;
        self.scale.width * if self.scale.is_upright() { SHARE } else { 1.0 }
    }

    /// Where each row begins, when the row `lit` is `open` px higher.
    pub fn tops(&self, lit: usize, open: f64) -> [f64; MOST_ROWS] {
        let captions = self.captions();
        let (mut tops, mut y) = ([0.0; MOST_ROWS], 0.0);
        for r in 0..self.rows.len() {
            tops[r] = y;
            y += self.lines.heights[r] + captions[r] + if r == lit { open } else { 0.0 };
        }
        tops
    }

    pub fn length(&self, open: f64) -> f64 {
        let captions = self.captions();
        self.heights().iter().sum::<f64>()
            + captions.iter().take(self.rows.len()).sum::<f64>()
            + open
    }

    /// Where the cut is at the height `y`. Only where the side in the light is narrower than Play and its words need does
    /// it give way, by what is missing and no more.
    pub fn cut_at(&self, y: f64, give: f64) -> f64 {
        self.lines.cut + give + CUT * (y - self.mid)
    }

    pub fn row_of(&self, video: usize) -> usize {
        self.rows
            .iter()
            .position(|row| video < row.from + row.n)
            .unwrap_or(0)
    }

    pub fn half_of(&self, video: usize) -> Half {
        let r = self.row_of(video);
        if self.alone && r == 0 {
            Half::Alone
        } else if video < self.rows[r].from + self.rows[r].k {
            Half::Left
        } else {
            Half::Right
        }
    }

    /// The panels of a waiting row at the height `y`, one after the other.
    pub fn row_panels(&self, r: usize, y: f64, height: f64, give: f64, mut put: impl FnMut(Panel)) {
        let Row { from, n, k } = self.rows[r];
        let whole = Panel {
            video: from,
            row: r,
            x: 0.0,
            y,
            width: self.scale.width,
            height,
            sides: Leans::NONE,
        };
        if self.alone && r == 0 {
            put(whole);
            return;
        }
        let (gap, half) = (self.scale.gut / 2.0, self.scale.cut / 2.0);
        let cut = self.cut_at(y + height / 2.0, give);
        for j in 0..n {
            let right = j >= k;
            let at = if right { j - k } else { j };
            let (left_count, right_count) = self.sheet.map_or((k, n - k), |sheet| sheet.full);
            let count = if right { right_count } else { left_count };
            let walls = &self.lines.walls[r][usize::from(right)];
            let x = match (right, at) {
                (true, 0) => cut + half,
                (false, 0) => 0.0,
                _ => walls[at - 1] + gap,
            };
            let end = if !right && at + 1 == k {
                cut - half
            } else if at + 1 < count {
                walls[at] - gap
            } else {
                self.scale.width
            };
            put(Panel {
                video: from + j,
                x,
                width: end - x,
                sides: Leans {
                    left: right && at == 0,
                    right: !right && at + 1 == k,
                },
                ..whole
            });
        }
    }

    /// All panels while the light is on the row `lit`, which is `open` px higher.
    pub fn waiting(&self, lit: usize, open: f64) -> Panels {
        let tops = self.tops(lit, open);
        let mut panels = Panels::with_capacity(self.videos.len());
        for (r, top) in tops.iter().enumerate().take(self.rows.len()) {
            self.row_panels(r, *top, self.lines.heights[r], 0.0, |panel| {
                panels.push(panel)
            });
        }
        panels
    }

    /// Where the title of a panel begins and ends. It stands under its picture, keeps clear of the cut on its way down, and
    /// ends before the next picture begins.
    pub fn caption(&self, panel: &Panel, give: f64) -> (f64, f64) {
        let scale = self.scale;
        let (need, half) = (room(scale.title.size) + 1.0, scale.cut / 2.0);
        let top = panel.y + panel.height;
        let two = slot(scale.title, 2);
        let (above, below) = (
            self.cut_at(top, give),
            self.cut_at(top + two.above + two.letters + self.under(), give),
        );
        let start = if panel.sides.left {
            (above.max(below) + half + need).max(above + half + scale.pad)
        } else {
            panel.x + scale.pad
        };
        let end = if panel.sides.right {
            above.min(below) - half - need
        } else {
            panel.x + panel.width - scale.right
        };
        (start, end)
    }

    /// The room of every title, for panels in the order of the videos.
    pub fn rooms(&self, panels: &Panels) -> Vec<f64> {
        let room = |panel: &Panel| {
            let (start, end) = self.caption(panel, 0.0);
            end - start
        };
        panels.iter().map(room).collect()
    }

    /// The room of every title as he sees it first. Where the light later leaves a title less, it breaks anew.
    pub fn room_at_rest(&self) -> Vec<f64> {
        self.rooms(&self.waiting(0, self.extra_of(0)))
    }

    /// The least room that a title gets while its row waits: when rows slide down along the cut, one side loses some.
    pub fn least_room(&self) -> Vec<f64> {
        let last = self.last();
        let (down, up) = (
            self.rooms(&self.waiting(0, self.extra)),
            self.rooms(&self.waiting(last, self.extra_of(last))),
        );
        least(&down, &up)
    }

    /// One line of titles only where every title of the row stands whole on one line. Else the row has two, also when that
    /// is only so while the row is pushed down: the second line comes before any "…".
    pub fn line_counts(&self, least: &[f64]) -> [u8; MOST_ROWS] {
        let mut caps = [2; MOST_ROWS];
        for (r, row) in self.rows.iter().enumerate() {
            let fits = |i: usize| self.videos[i].title_price(least[i], 1) <= crate::titles::WHOLE;
            if !self.two[r] && (row.from..row.from + row.n).all(fits) {
                caps[r] = 1;
            }
        }
        caps
    }
}

pub(crate) fn least(down: &[f64], up: &[f64]) -> Vec<f64> {
    down.iter()
        .zip(up)
        .map(|(down, up)| down.min(*up))
        .collect()
}
