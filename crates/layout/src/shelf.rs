//! Lists as pictures: New, Search, a channel (D69). Every video has its picture, and all of them are the same size, because a
//! list is no ranking.
//!
//! It is the first page without its search: equal rows, one cut, one light. New is only a quiet line under each title.
//!
//! A leaning cut cannot run on for ever. After about as many rows as it needs to cross a quarter of the window it ends, and a
//! new one begins on the next sheet, like the pages of endless mode. A sheet never holds videos of two loads that settle
//! together, so nothing moves when more come.

use crate::{
    course::Course,
    crop::Care,
    draft::{Draft, Lines, Sheet as Extra},
    light::{Lights, Side},
    rest::Form,
    rows::{MOST_ROWS, MOST_WALLS, Row},
    scale::{SLOPE, Scale, Window, slot},
    stand::{Asleep, Opening, Seen, Stand, opens},
    tall::{Found, Tall, rolls},
    video::{Known, Listed, Video},
};

/// Between two sheets.
const APART: f64 = 34.0;
/// Width of a waiting picture over its height, at half the height of its sheet.
const FLAT: f64 = 1.9;
/// The part of the window that one cut may cross from its top to its end.
const CROSS: f64 = 0.28;
/// Videos that come at once.
const LOAD: usize = 20;

/// The videos of a list, for any window.
#[derive(Clone, Debug, Default)]
pub struct List {
    videos: Vec<(u64, Known)>,
    /// Every video that comes or changes gets a new number. So a sheet knows whether it is still true.
    next: u64,
}

impl List {
    /// The next load: twenty at once.
    pub fn add(&mut self, videos: Vec<Listed>) {
        for video in videos {
            self.next += 1;
            self.videos.push((self.next, Known::listed(video)));
        }
    }

    /// The video at this place says something else, for example that it is put away. Nothing when there is none.
    pub fn change(&mut self, at: usize, video: Listed) {
        if let Some(old) = self.videos.get_mut(at) {
            self.next += 1;
            *old = (self.next, Known::listed(video));
        }
    }

    #[must_use]
    pub const fn len(&self) -> usize {
        self.videos.len()
    }

    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.videos.is_empty()
    }

    /// The list as it waits. `goes_on`: more videos can be loaded. Then only full rows are shown, and the rest waits for the
    /// next load. Sheets of `last` that are still true are taken over, so the next load costs only its own sheets.
    #[must_use]
    pub fn shelf(&self, window: &Window, goes_on: bool, last: Option<Shelf>) -> Shelf {
        self.lay_out(window, goes_on, last, Care::Full)
    }

    /// Nearly the same in less time, for a window that changes its size, until `shelf` is there.
    #[must_use]
    pub fn quick(&self, window: &Window, goes_on: bool) -> Shelf {
        self.lay_out(window, goes_on, None, Care::Quick)
    }

    fn lay_out(&self, window: &Window, goes_on: bool, last: Option<Shelf>, care: Care) -> Shelf {
        let scale = Scale::of(window);
        let rule = Rule::of(&scale, goes_on);
        let step = if rule.tall { rule.across } else { rule.sheet() };
        let shown = if goes_on {
            self.len() / step * step
        } else {
            self.len()
        };
        let last = last.filter(|last| last.scale == scale && last.care == care);
        let mut old = last.map_or_else(Vec::new, |last| last.sheets).into_iter();
        let mut sheets = Vec::new();
        for from in (0..shown).step_by(rule.sheet()) {
            let videos = &self.videos[from..shown.min(from + rule.sheet())];
            let numbers: Vec<u64> = videos.iter().map(|video| video.0).collect();
            let same =
                |old: &Sheet| old.numbers == numbers && old.goes_on == rule.goes_on(numbers.len());
            sheets.push(match old.next().filter(same) {
                Some(old) => old,
                None => Sheet::of(&scale, &rule, videos, (from, numbers), care),
            });
        }
        Shelf {
            scale,
            rule,
            care,
            shown,
            sheets,
        }
    }

    /// The list with the light on a video, and its words on this side. In the tall form they always stand below. Only this
    /// video is worked out, and on a wide window those beside it. Nothing when the shelf does not show it.
    #[must_use]
    pub fn light(&self, shelf: &mut Shelf, video: usize, side: Side) -> Option<Lit> {
        let sheet = shelf
            .sheets
            .iter()
            .position(|sheet| sheet.videos().contains(&video))?;
        let Shelf {
            scale,
            rule,
            care,
            sheets,
            ..
        } = shelf;
        let videos = self.videos.get(sheets[sheet].videos())?;
        let stand = sheets[sheet].light(scale, rule, videos, video, side, *care);
        Some(Lit { sheet, stand })
    }

    /// Where the light goes when he taps a video, so that its picture or its row stays under the finger. `before` is what he
    /// sees now, `scroll` how far the list is rolled, and `height` how much of it is in sight.
    #[must_use]
    pub fn opens(
        &self,
        shelf: &mut Shelf,
        before: &Lit,
        video: usize,
        scroll: f64,
        height: f64,
    ) -> Option<(Lit, Opening)> {
        let below = self.light(shelf, video, Side::Below)?;
        let at = video - shelf.sheets[below.sheet].from;
        let was = shelf.waits(before, below.sheet, at);
        let seen = |lit: &Lit| Seen {
            by: shelf.tops(Some(lit))[lit.sheet],
            length: shelf.length(Some(lit)),
        };
        if shelf.rule.tall {
            let opening = rolls(was.row, &below.stand, seen(&below), scroll, height);
            return Some((below, opening));
        }
        let first = (below.sheet, below.stand.row);
        let now = (before.sheet, before.stand.row);
        let (seen_below, tapped) = (
            seen(&below),
            (was.picture, now.cmp(&first), before.stand.side),
        );
        let above = self.light(shelf, video, Side::Above)?;
        let seen_above = Seen {
            by: shelf.tops(Some(&above))[above.sheet],
            length: shelf.length(Some(&above)),
        };
        let next = [(&below.stand, seen_below), (&above.stand, seen_above)];
        let opening = opens(tapped, next, scroll, height);
        let lit = if opening.side == Side::Below {
            below
        } else {
            above
        };
        Some((lit, opening))
    }
}

/// The light on a video of a list.
#[derive(Clone, Debug, PartialEq)]
pub struct Lit {
    /// The sheet that holds it. All others sleep.
    pub sheet: usize,
    /// That sheet. All its places, and the numbers of its videos and rows, begin at the sheet and not at the list.
    pub stand: Stand,
}

/// A list in one window: where everything waits. What the light needs is worked out when it comes, and kept here.
#[derive(Clone, Debug)]
pub struct Shelf {
    pub scale: Scale,
    rule: Rule,
    care: Care,
    shown: usize,
    sheets: Vec<Sheet>,
}

impl Shelf {
    /// How many videos are shown. The others wait for the next load.
    #[must_use]
    pub const fn shown(&self) -> usize {
        self.shown
    }

    /// Every lit picture opens above its row.
    #[must_use]
    pub const fn is_tall(&self) -> bool {
        self.rule.tall
    }

    #[must_use]
    pub fn sheets(&self) -> &[Sheet] {
        &self.sheets
    }

    /// Where each sheet begins, from the top of the list.
    #[must_use]
    pub fn tops(&self, lit: Option<&Lit>) -> Vec<f64> {
        let mut y = 0.0;
        let top = |(n, sheet): (usize, &Sheet)| {
            let top = y + if n > 0 { APART } else { 0.0 };
            y = top + Self::length_of(sheet, n, lit);
            top
        };
        self.sheets.iter().enumerate().map(top).collect()
    }

    #[must_use]
    pub fn length(&self, lit: Option<&Lit>) -> f64 {
        let last = self.sheets.len().saturating_sub(1);
        let end = |top: &f64| top + Self::length_of(&self.sheets[last], last, lit);
        self.tops(lit).last().map_or(0.0, end)
    }

    fn length_of(sheet: &Sheet, n: usize, lit: Option<&Lit>) -> f64 {
        let lit = lit.filter(|lit| lit.sheet == n);
        lit.map_or(sheet.asleep.length, |lit| lit.stand.length)
    }

    /// Where the picture `at` of a sheet and its row are while the light is on `lit`.
    fn waits(&self, lit: &Lit, sheet: usize, at: usize) -> Waits {
        let top = self.tops(Some(lit))[sheet];
        let asleep = &self.sheets[sheet].asleep;
        let (panels, rows) = if lit.sheet == sheet {
            (&lit.stand.panels, &lit.stand.rows)
        } else {
            (&asleep.panels, &asleep.rows)
        };
        Waits {
            picture: top + panels[at].y,
            row: top + rows[panels[at].row],
        }
    }
}

struct Waits {
    picture: f64,
    row: f64,
}

/// One sheet of a list, with a cut of its own.
#[derive(Clone, Debug)]
pub struct Sheet {
    from: usize,
    numbers: Vec<u64>,
    goes_on: bool,
    asleep: Asleep,
    found: Work,
}

/// What was found out about a sheet.
#[derive(Clone, Debug)]
enum Work {
    Tall(Found),
    Wide(Course),
}

impl Sheet {
    /// The videos that it holds, by their numbers in the list.
    #[must_use]
    pub fn videos(&self) -> std::ops::Range<usize> {
        self.from..self.from + self.numbers.len()
    }

    /// The sheet while the light is on another one.
    #[must_use]
    pub const fn asleep(&self) -> &Asleep {
        &self.asleep
    }

    fn of(
        scale: &Scale,
        rule: &Rule,
        videos: &[(u64, Known)],
        (from, numbers): (usize, Vec<u64>),
        care: Care,
    ) -> Self {
        let videos: Vec<Video> = videos
            .iter()
            .map(|video| Video::of(&video.1, scale))
            .collect();
        let draft = rule.draft(scale, &videos, from == 0, care);
        let (asleep, found) = if rule.tall {
            let tall = Tall::of(draft);
            (tall.waiting().asleep(), Work::Tall(tall.found))
        } else {
            let (lights, course) = Lights::on_course(draft);
            (lights.waiting().asleep(), Work::Wide(course))
        };
        Self {
            from,
            goes_on: rule.goes_on(numbers.len()),
            numbers,
            asleep,
            found,
        }
    }

    fn light(
        &mut self,
        scale: &Scale,
        rule: &Rule,
        videos: &[(u64, Known)],
        video: usize,
        side: Side,
        care: Care,
    ) -> Stand {
        let i = video - self.from;
        let videos: Vec<Video> = videos
            .iter()
            .map(|video| Video::of(&video.1, scale))
            .collect();
        let draft = rule.draft(scale, &videos, self.from == 0, care);
        match &mut self.found {
            Work::Tall(found) => Tall::back_on(draft, found).stand(i),
            Work::Wide(course) => {
                let mut lights = Lights::back_on(draft, course);
                let stand = lights.light(course, i, side);
                course.keep(&lights);
                stand
            }
        }
    }
}

/// How a window divides a list.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Rule {
    tall: bool,
    /// How many pictures stand in a row, and how many of them left of the cut.
    across: usize,
    left: usize,
    /// How many rows a full sheet has.
    deep: usize,
    /// The height of a waiting picture.
    height: f64,
    /// Room for the quiet line under the titles.
    under: f64,
    /// More videos can be loaded.
    more: bool,
}

impl Rule {
    pub fn of(scale: &Scale, more: bool) -> Self {
        let each = (225.0 + 95.0 * scale.step) * scale.large.min(1.35);
        let tall = Form::of(scale).alone;
        // A tall window has height to spare, so its pictures can be larger.
        let widest = if tall { 3 } else { 2 * MOST_WALLS };
        let across = ((scale.width / each + 0.5) as usize).clamp(2, widest);
        let height = scale.width / across as f64 / FLAT;
        let under = (scale.title.lead + 2.0 + 0.5).floor();
        let row = height + slot(scale.title, 2).all + under;
        let crossed = ((CROSS * scale.width / SLOPE / row) as usize).clamp(2, MOST_ROWS);
        let most = if tall {
            MOST_ROWS
        } else {
            (LOAD / across).max(1)
        };
        Self {
            tall,
            across,
            left: across / 2,
            deep: crossed.min(most),
            height,
            under,
            more,
        }
    }

    /// How many videos a full sheet holds.
    pub const fn sheet(&self) -> usize {
        self.deep * self.across
    }

    /// Whether more rows will follow in a sheet with so many videos.
    fn goes_on(&self, videos: usize) -> bool {
        self.more && videos.div_ceil(self.across) < self.deep
    }

    fn row(&self, r: usize, videos: usize) -> Row {
        let from = r * self.across;
        let n = self.across.min(videos - from);
        // A picture that is alone in its row stands right of the cut, unless each side has only one.
        let k = if n == 1 && self.left > 1 {
            0
        } else {
            self.left.min(n)
        };
        Row { from, n, k }
    }

    /// Rows of the same height, parted by one cut. A last row that is not full keeps its pictures at their size and leaves the
    /// rest dark.
    pub fn draft<'a>(
        &self,
        scale: &'a Scale,
        videos: &'a [Video<'a>],
        first: bool,
        care: Care,
    ) -> Draft<'a> {
        let count = videos.len().div_ceil(self.across);
        let full = if self.more {
            self.deep.max(count)
        } else {
            count
        };
        let row = self.height + slot(scale.title, 2).all + self.under;
        let cut = scale.width * self.left as f64 / self.across as f64;
        let mut walls = [[0.0; MOST_WALLS]; 2];
        let right = self.across - self.left;
        for (side, from, to, count) in [(0, 0.0, cut, self.left), (1, cut, scale.width, right)] {
            for j in 1..count {
                walls[side][j - 1] = from + (to - from) * j as f64 / count as f64;
            }
        }
        Draft {
            scale,
            videos,
            rows: (0..count).map(|r| self.row(r, videos.len())).collect(),
            window: scale.height,
            alone: false,
            long: true,
            lines: Lines {
                cut,
                heights: [self.height; MOST_ROWS],
                walls: [walls; MOST_ROWS],
            },
            mid: full as f64 * row / 2.0,
            caps: [2; MOST_ROWS],
            two: [false; MOST_ROWS],
            // On a wide window it is worked out, and begins with this.
            extra: if self.tall { 0.0 } else { 150.0 },
            first: None,
            first_words: 0.0,
            want: [0.0; crate::video::MOST],
            title_room: Vec::new(),
            total: 0.0,
            care,
            tall: self.tall,
            sheet: Some(Extra {
                full: (self.left, right),
                under: self.under,
                goes_on: self.goes_on(videos.len()),
                first,
            }),
        }
    }
}
