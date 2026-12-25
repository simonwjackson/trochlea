//! The page as it waits: every pattern of rows is tried, and the good ones move for as long as that helps.

use crate::{
    crop::Care,
    draft::{Draft, Lines, Panel, Panels, least},
    rows::{MOST_ROWS, MOST_WALLS, Row, patterns, under, under_at_most},
    scale::{CUT, Scale},
    video::{MOST, Video},
};

const WIDE: f64 = 16.0 / 9.0;
/// A picture that is flatter or taller than this loses too much.
const FLAT: f64 = 2.45;
const TALL: f64 = 1.3;
/// The first video stands alone where it takes no more of the window than this when it is whole.
const ALONE: f64 = 0.5;

/// The area of each tier against an even share, on a small window and on a large one.
const WANT: [(f64, f64); 3] = [(2.0, 2.6), (1.42, 1.45), (0.86, 0.8)];
/// Inside a tier the largest is at most this much larger than the smallest.
const CLOSE: f64 = 1.3;

// What a page costs. Pictures that cut nothing cost 0 to 3 each.
/// A broken tier, and a tier that is not close.
const RANK: f64 = 3600.0;
const SPREAD: f64 = 40.0;
/// A title that loses words.
const WORDY: f64 = 2.6;
/// To put the end farther away, and what it is worth to see all twelve at once.
const LONGER: f64 = 90.0;
const AT_ONCE: f64 = 250.0;
/// For each px that a lit picture lacks to be whole.
const TOO_WIDE: f64 = 2.5;
/// On a wide window the cut runs near the middle, so that both sides hold pictures.
const OFF_CENTRE: f64 = 1500.0;
/// Only in a large upright window: a picture that hardly grows in the light, one that is higher than wide, and the part of the
/// window that a day with fewer videos leaves empty.
const GROWS: f64 = 400.0;
const UPRIGHTS: f64 = 150.0;
const EMPTY: f64 = 400.0;
/// No page at all.
const IMPOSSIBLE: f64 = 1e9;

/// Size tells how strongly a video is recommended, in three tiers. No video is larger than one in a higher tier.
const fn tier(video: usize) -> usize {
    match video {
        0 => 0,
        1..4 => 1,
        _ => 2,
    }
}

/// The least width of a picture that says something.
fn least_width(scale: &Scale) -> f64 {
    112.0 + 53.0 * scale.step
}

/// What a window makes of a page.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Form {
    /// The height that a page has to be seen at once.
    pub window: f64,
    /// The first video stands alone, and every lit picture opens above its row.
    pub alone: bool,
}

impl Form {
    pub fn of(scale: &Scale) -> Self {
        let window = scale.height - scale.top - scale.bottom - scale.foot;
        Self {
            window,
            alone: scale.width / WIDE <= ALONE * window,
        }
    }
}

/// The rows and the cut of a finished page, for a page of nearly the same window to begin with.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Plan {
    rows: Vec<Row>,
    lines: Lines,
    mid: f64,
    width: f64,
    alone: bool,
    long: bool,
}

impl Plan {
    pub fn of(draft: &Draft) -> Self {
        Self {
            rows: draft.rows.clone(),
            lines: draft.lines,
            mid: draft.mid,
            width: draft.scale.width,
            alone: draft.alone,
            long: draft.long,
        }
    }
}

/// The page of a plan in another window, without a search. Nothing when the window asks for another form.
pub(crate) fn like<'a>(
    videos: &'a [Video<'a>],
    scale: &'a Scale,
    plan: &Plan,
) -> Option<Draft<'a>> {
    let Form { window, alone } = Form::of(scale);
    let count: usize = plan.rows.iter().map(|row| row.n).sum();
    let was_upright = Scale {
        width: plan.width,
        ..*scale
    }
    .is_upright();
    let same = alone == plan.alone && (!alone || was_upright == scale.is_upright());
    if !same || count != videos.len() {
        return None;
    }
    let form = (alone, plan.long);
    let (_, mut draft) = start(videos, scale, window, plan.rows.clone(), form, Care::Quick)?;
    let grown = scale.width / plan.width;
    draft.lines = plan.lines;
    draft.lines.cut *= grown;
    draft
        .lines
        .heights
        .iter_mut()
        .for_each(|height| *height *= grown);
    draft
        .lines
        .walls
        .as_flattened_mut()
        .as_flattened_mut()
        .iter_mut()
        .for_each(|wall| *wall *= grown);
    if plan.long {
        draft.mid = plan.mid * grown;
    }
    (draft.cost() < IMPOSSIBLE).then_some(draft)
}

/// The best page of these videos while nobody has touched it. Nothing for a window that holds none.
pub(crate) fn at_rest<'a>(
    videos: &'a [Video<'a>],
    scale: &'a Scale,
    care: Care,
) -> Option<Draft<'a>> {
    let Form { window, alone } = Form::of(scale);
    let try_all = |all: Vec<Vec<Row>>, long: bool| {
        best(
            all.into_iter()
                .filter_map(|rows| start(videos, scale, window, rows, (alone, long), care)),
            care,
        )
    };
    if alone && scale.is_upright() {
        // Four only where three do not fit. With very large text neither does, and the page rolls as on a phone.
        let at_once = |most| try_all(under_at_most(videos.len() - 1, most), false);
        if let Some(page) = at_once(3).or_else(|| at_once(4)) {
            return Some(page);
        }
    }
    if alone {
        return try_all(under(videos.len() - 1, scale.width), true);
    }
    let all = patterns(
        videos.len(),
        ((scale.width / least_width(scale)) as usize).max(2),
    );
    let whole = try_all(all.clone(), false);
    if whole
        .as_ref()
        .is_some_and(|page| page.total < 90.0 || videos.len() < MOST)
    {
        return whole;
    }
    let long = try_all(all, true);
    match (whole, long) {
        (Some(whole), Some(long)) if whole.total >= long.total + AT_ONCE => Some(long),
        (whole, long) => whole.or(long),
    }
}

/// The first guess for a pattern of rows, and how far one straight cut is from where each row would like it. Nothing when
/// the pattern cannot become a page.
fn start<'a>(
    videos: &'a [Video<'a>],
    scale: &'a Scale,
    window: f64,
    rows: Vec<Row>,
    (alone, long): (bool, bool),
    care: Care,
) -> Option<(f64, Draft<'a>)> {
    let mut heights = [0.0; MOST_ROWS];
    for (r, row) in rows.iter().enumerate() {
        heights[r] = if alone && r == 0 {
            scale.width / videos[0].look.whole.clamp(1.6, 2.1)
        } else {
            scale.width / row.n as f64 / if alone { 2.0 } else { 1.95 }
        };
    }
    // What the row in the light needs, before it is known exactly: the words of the video that asks for the most.
    let side = scale.width / 2.0 - 2.0 * scale.pad - 4.0;
    let words = videos
        .iter()
        .skip(usize::from(alone))
        .map(|video| video.said.arrange(scale, side, 0.0).height);
    let extra = scale.words.top + scale.words.low + words.fold(0.0, f64::max);
    let whole_width = scale.width - 2.0 * scale.pad;
    let words = videos[0].said.arrange(scale, whole_width, 0.0).height;
    let first_words = scale.words.top + words + scale.words.low;
    let mut draft = Draft {
        scale,
        videos,
        window,
        alone,
        long,
        lines: Lines {
            cut: 0.0,
            heights,
            walls: [[[0.0; MOST_WALLS]; 2]; MOST_ROWS],
        },
        mid: if long {
            heights.iter().sum::<f64>() * 0.6
        } else {
            window / 2.0
        },
        caps: [2; MOST_ROWS],
        two: [false; MOST_ROWS],
        extra,
        first: None,
        first_words,
        want: [0.0; MOST],
        title_room: Vec::new(),
        total: 0.0,
        care,
        tall: alone,
        sheet: None,
        rows,
    };
    if !long && !draft.fit() {
        return None;
    }
    draft.want = draft.wanted();
    let wishes = draft.wishes();
    if wishes.is_empty() {
        // One video alone: nothing to part.
        draft.lines.cut = scale.width / 2.0;
        return Some((0.0, draft));
    }
    let count = wishes.len() as f64;
    draft.lines.cut = wishes.iter().sum::<f64>() / count;
    draft.even_walls();
    let away = wishes
        .iter()
        .map(|wish| (wish - draft.lines.cut).powi(2))
        .sum::<f64>()
        / count;
    let away = away.sqrt() / scale.width;
    (away < 0.16).then_some((away, draft))
}

/// The best of these pages, after they have moved: first in large steps, then in small ones.
fn best<'a>(found: impl Iterator<Item = (f64, Draft<'a>)>, care: Care) -> Option<Draft<'a>> {
    let mut all: Vec<(f64, Draft)> = found.collect();
    all.sort_by(|a, b| a.0.total_cmp(&b.0));
    all.truncate(if care == Care::Full { 34 } else { 3 });
    let mut all: Vec<Draft> = all.into_iter().map(|(_, draft)| draft).collect();
    for draft in &mut all {
        draft.cost();
        draft.polish(&[24.0, 9.0]);
    }
    all.sort_by(|a, b| a.total.total_cmp(&b.total));
    all.truncate(5);
    for draft in &mut all {
        draft.polish(&[6.0, 2.0, 1.0]);
    }
    let best = all
        .into_iter()
        .reduce(|best, next| if next.total < best.total { next } else { best });
    best.filter(|best| best.total < IMPOSSIBLE / 10.0)
}

impl Draft<'_> {
    /// The rows that the cut parts.
    fn cut_rows(&self) -> std::ops::Range<usize> {
        usize::from(self.alone)..self.rows.len()
    }

    /// Makes a page fit that is seen at once: its rows share what the words leave. With few videos it ends before the
    /// window does. False when the pattern cannot fit.
    fn fit(&mut self) -> bool {
        if self.alone {
            return self.fit_under();
        }
        let count = self.rows.len();
        let captions = self.captions();
        let free = self.window - captions.iter().take(count).sum::<f64>() - self.extra;
        let now: f64 = self.heights().iter().sum();
        let width = self.scale.width;
        let lowest: f64 = self
            .rows
            .iter()
            .map(|row| width / row.n as f64 / 2.75)
            .sum();
        // With few videos the pictures are as wide as they are published, and one that has a row for itself takes most of it.
        let ratio = if self.videos.len() < MOST { WIDE } else { 1.5 };
        let part = |row: &Row| if row.n == 1 { 0.6 } else { 1.0 / row.n as f64 };
        let highest: f64 = self.rows.iter().map(|row| width * part(row) / ratio).sum();
        if free < lowest || self.videos.len() == MOST && free > highest * 1.05 {
            return false;
        }
        for height in &mut self.lines.heights[..count] {
            *height = *height * free.min(highest) / now;
        }
        true
    }

    /// The same under a first video that stands alone and keeps its height. A full day takes no rows that would leave the foot
    /// of the window empty.
    fn fit_under(&mut self) -> bool {
        let (count, full) = (self.rows.len(), self.videos.len() == MOST);
        let captions = self.captions();
        let free = self.window
            - self.lines.heights[0]
            - captions.iter().take(count).sum::<f64>()
            - self.first_opens();
        let ratio = if full { 1.45 } else { WIDE };
        let all = |ratio: f64| -> f64 {
            let height = |row: &Row| self.scale.width / row.n as f64 / ratio;
            self.rows[1..].iter().map(height).sum()
        };
        let (lowest, highest) = (all(2.75), all(ratio));
        if free < lowest || full && free > highest * 1.05 {
            return false;
        }
        let low = &mut self.lines.heights[1..count];
        let part = free.min(highest) / low.iter().sum::<f64>();
        low.iter_mut().for_each(|height| *height *= part);
        true
    }

    fn wanted(&self) -> [f64; MOST] {
        let first = usize::from(self.alone);
        let mut want = [0.0; MOST];
        for (i, want) in want.iter_mut().enumerate().take(self.videos.len()) {
            let (small, large) = WANT[tier(i)];
            let later = if tier(i) > 0 {
                0.985f64.powi(i as i32)
            } else {
                1.0
            };
            *want = (small + (large - small) * self.scale.step) * later;
        }
        let area = self.heights()[first..].iter().sum::<f64>() * self.scale.width;
        let all: f64 = want[first..].iter().sum();
        for want in &mut want {
            *want = area * *want / all;
        }
        if self.alone {
            want[0] = self.lines.heights[0] * self.scale.width;
        }
        want
    }

    /// Where the cut would stand if every row had its own, brought to one height.
    fn wishes(&self) -> Vec<f64> {
        let tops = self.tops(0, self.extra_of(0));
        let wish = |r: usize| {
            let row = self.rows[r];
            let wide: Vec<f64> = self.want[row.from..row.from + row.n]
                .iter()
                .map(|want| want.sqrt())
                .collect();
            if row.n == 1 {
                return self.scale.width * 0.6;
            }
            let middle = tops[r] + self.lines.heights[r] / 2.0;
            self.scale.width * wide[..row.k].iter().sum::<f64>() / wide.iter().sum::<f64>()
                - CUT * (middle - self.mid)
        };
        self.cut_rows().map(wish).collect()
    }

    /// The upright edges of each row, evenly on both sides of the cut.
    fn even_walls(&mut self) {
        let tops = self.tops(0, self.extra_of(0));
        for r in self.cut_rows() {
            let row = self.rows[r];
            let at = self.cut_at(tops[r] + self.lines.heights[r] / 2.0, 0.0);
            for (side, from, to, count) in [
                (0, 0.0, at, row.k),
                (1, at, self.scale.width, row.n - row.k),
            ] {
                for j in 1..count.max(1) {
                    self.lines.walls[r][side][j - 1] = from + (to - from) * j as f64 / count as f64;
                }
            }
        }
    }

    /// What the page costs. It also decides how many lines the titles have, and makes the rows fit the window again.
    fn cost(&mut self) -> f64 {
        self.total = self.cost_up_to(f64::INFINITY);
        self.total
    }

    /// The same, or any number above `most` when it costs more than that. Everything is a loss, so the sum is given up when
    /// it is there. What takes longest comes last.
    fn cost_up_to(&mut self, most: f64) -> f64 {
        let (last, first) = (self.last(), usize::from(self.alone));
        let (down, up) = (self.waiting(0, self.extra), self.waiting(last, self.extra));
        let down_rooms = self.rooms(&down);
        let least = least(&down_rooms, &self.rooms(&up));
        self.title_room = if self.alone {
            self.room_at_rest()
        } else {
            down_rooms
        };
        self.caps = self.line_counts(&least);
        if !self.long && !self.fit() {
            return IMPOSSIBLE;
        }
        // The narrowest that each picture gets, and the middle between that and the widest.
        let mut widths = [(0.0, 0.0); MOST];
        for (width, (down, up)) in widths.iter_mut().zip(down.iter().zip(up.iter())) {
            let low = down.width.min(up.width);
            *width = (low, (low + down.width.max(up.width)) / 2.0);
            if down.video >= first && (low < 40.0 || down.height < 34.0) {
                return IMPOSSIBLE;
            }
        }
        let mut cost = self.tiers_price(&down, &up) + self.rows_price(&down, &up);
        if cost > most {
            return cost;
        }
        for panel in &down[first..] {
            let (i, video) = (panel.video, &self.videos[panel.video]);
            let caps = self.caps[panel.row];
            cost += self.shape_price(i, widths[i].1, panel.height)
                + WORDY / 2.0
                    * (video.title_price(self.title_room[i], caps)
                        + video.title_price(least[i], caps));
        }
        if self.care == Care::Quick {
            return cost;
        }
        // First those that are known, because looking at a picture takes long.
        let mut unknown = [None; MOST];
        for (panel, unknown) in down[first..].iter().zip(&mut unknown) {
            let (low, middle) = widths[panel.video];
            match self.videos[panel.video].known_crop_price(low, middle, panel) {
                Some(price) => cost += price,
                None => *unknown = Some(panel),
            }
        }
        for panel in unknown.iter().flatten() {
            if cost > most {
                return cost;
            }
            let (low, middle) = widths[panel.video];
            cost += self.videos[panel.video].crop_price(low, middle, panel);
        }
        cost
    }

    /// What the rows cost, the cut, and the length of the page.
    fn rows_price(&self, down: &Panels, up: &Panels) -> f64 {
        let scale = self.scale;
        let upright = self.alone && scale.is_upright();
        let mut cost = if upright {
            self.upright_price(down, up)
        } else {
            0.0
        };
        // A picture that is alone on its side is as wide as its side. If it cannot be whole in the light without a higher
        // row, every row pays for that.
        if !self.alone {
            let captions = self.captions();
            for panel in down.iter() {
                let Row { from, n, k } = self.rows[panel.row];
                let beside = if panel.video < from + k { k } else { n - k };
                if beside == 1 {
                    let most = panel.height + captions[panel.row] + scale.grow;
                    cost += TOO_WIDE
                        * (panel.width / self.videos[panel.video].look.whole - most).max(0.0);
                }
            }
        }
        for pair in self.heights().windows(2) {
            if pair[1] > pair[0] * 1.02 {
                cost += 30.0 * (pair[1] / pair[0]).ln();
            }
        }
        if self.alone && !self.long && self.videos.len() < MOST {
            let empty = 1.0 - self.length(self.extra_of(0)) / self.window;
            cost += EMPTY * empty.max(0.0);
        }
        if scale.width > 900.0 && !upright {
            cost += OFF_CENTRE * ((self.lines.cut / scale.width - 0.5).abs() - 0.08).max(0.0);
        }
        if self.long {
            cost += LONGER * (self.length(self.extra_of(0)) / self.window).max(1.0).ln();
            if !self.alone {
                let first = self.lines.heights[0] + self.extra + 60.0;
                cost += 120.0 * (first / (0.76 * self.window)).ln().max(0.0);
            }
        }
        cost
    }

    /// In a large upright window a waiting picture is at most half as large as in the light, and no narrower than it is high.
    fn upright_price(&self, down: &Panels, up: &Panels) -> f64 {
        let price = |(down, up): (&Panel, &Panel)| {
            let whole = self.videos[down.video].look.whole.clamp(1.3, 2.1);
            let lit = self.lit_width().powi(2) / whole;
            let narrow = down.width.min(up.width);
            GROWS * (2.1 * down.area() / lit).ln().max(0.0)
                + UPRIGHTS * (1.15 * down.height / narrow).ln().max(0.0)
        };
        down.iter().zip(up).skip(1).map(price).sum()
    }

    fn shape_price(&self, i: usize, width: f64, height: f64) -> f64 {
        let (off, ratio) = ((width * height / self.want[i]).ln(), width / height);
        let over = |part: f64| if part > 1.0 { part.ln() } else { 0.0 };
        let from_wide = (ratio / WIDE).ln().abs();
        let low = 72.0 + 40.0 * self.scale.step;
        off.abs() * if self.alone { 1.0 } else { 3.0 }
            + 1.6 * from_wide * from_wide.sqrt()
            + 150.0 * over(ratio / FLAT)
            + 34.0 * over(TALL / ratio)
            + 30.0 * over(least_width(self.scale) / width)
            + 60.0 * over(low / height)
    }

    /// The tiers hold wherever the light is: with every row down (it is in the first), with none down (in the last), and
    /// with only the lower ones down.
    fn tiers_price(&self, down: &Panels, up: &Panels) -> f64 {
        let areas = [down, up].map(|panels| {
            let mut areas = [0.0; MOST];
            for panel in panels.iter() {
                areas[panel.video] = panel.area();
            }
            areas
        });
        let count = self.videos.len();
        let mut cost = 0.0;
        for (upper, lower) in [(0, 0), (1, 1), (1, 0)] {
            for t in [0, 1] {
                let (mut low, mut high, mut end) = (1e9f64, 0.0f64, 0);
                for i in (0..count).filter(|i| tier(*i) == t) {
                    low = low.min(areas[upper][i]);
                    end = down[i].row;
                }
                for i in
                    (0..count).filter(|i| tier(*i) > t && (upper == lower || down[*i].row > end))
                {
                    high = high.max(areas[lower][i]);
                }
                if high * 1.01 > low {
                    cost += RANK / 3.0 * (0.05 + (high * 1.01 / low).ln());
                }
            }
        }
        for area in &areas {
            for t in [1, 2] {
                let of_tier = || (0..count).filter(|i| tier(*i) == t).map(|i| area[i]);
                if of_tier().nth(1).is_some() {
                    let (low, high) = (
                        of_tier().fold(f64::INFINITY, f64::min),
                        of_tier().fold(0.0, f64::max),
                    );
                    cost += SPREAD * (high / low / CLOSE).ln().max(0.0);
                }
            }
        }
        cost
    }

    /// Moves the cut, the rows and the edges by these steps, for as long as that makes the page better.
    fn polish(&mut self, steps: &[f64]) {
        let mut now = self.cost();
        let rows = self.cut_rows();
        if rows.is_empty() {
            return;
        }
        let (first, last) = (rows.start, rows.end - 1);
        for &step in steps {
            for _ in 0..6 {
                let mut moved = false;
                for by in [-step, step] {
                    moved |= self.attempt(&mut now, |lines| lines.cut += by);
                    for r in rows.clone() {
                        if self.long {
                            moved |= self.attempt(&mut now, |lines| lines.heights[r] += by / 2.0);
                        }
                        for q in rows.clone().filter(|q| *q != r && by > 0.0) {
                            moved |= self.attempt(&mut now, |lines| {
                                lines.heights[r] += by;
                                lines.heights[q] -= by;
                            });
                        }
                    }
                    if self.long {
                        let all = rows.clone();
                        moved |= self.attempt(&mut now, |lines| {
                            lines.heights[all]
                                .iter_mut()
                                .for_each(|height| *height += by / 2.0);
                        });
                    }
                    // A higher row and a moved edge at once: one alone would make a neighbour too small for its tier.
                    let edges = |row: Row| [row.k.max(1) - 1, (row.n - row.k).max(1) - 1];
                    for (side, count) in edges(self.rows[first]).into_iter().enumerate() {
                        if count > 0 {
                            let long = self.long;
                            moved |= self.attempt(&mut now, |lines| {
                                lines.heights[first] += step;
                                if !long {
                                    lines.heights[last] -= step;
                                }
                                lines.walls[first][side][if side == 1 { count - 1 } else { 0 }] +=
                                    by;
                            });
                        }
                    }
                    for r in rows.clone() {
                        for (side, count) in edges(self.rows[r]).into_iter().enumerate() {
                            for j in 0..count {
                                moved |=
                                    self.attempt(&mut now, |lines| lines.walls[r][side][j] += by);
                            }
                        }
                    }
                }
                if !moved {
                    break;
                }
            }
        }
        self.cost();
    }

    fn attempt(&mut self, now: &mut f64, change: impl FnOnce(&mut Lines)) -> bool {
        let before = self.lines;
        change(&mut self.lines);
        let next = self.cost_up_to(*now - 0.01);
        if next < *now - 0.01 {
            *now = next;
            return true;
        }
        self.lines = before;
        false
    }
}
