//! The light of a wide sheet of a list, with as little work as possible.
//!
//! A sheet holds twenty videos, and only one is in the light. But all waiting pictures reach as far as the cut ever goes, and
//! that follows from the row that needs the most extra height. To look at every video for this takes long, and it is not
//! needed: how much a row needs at most can be said without a look at its pictures. So only the rows are looked at that may
//! need the most, and later the row that gets the light.
//!
//! The rows know each other only through the extra height. So a row that is looked at later goes through the same turns with
//! the same extra heights, and finds what it would have found at once.

use crate::{
    crop::Care,
    draft::Draft,
    light::{Lights, Side, TURNS, Work},
    rows::MOST_ROWS,
    stand::Stand,
    titles::WHOLE,
};

/// For sums that round.
const HAIR: f64 = 1e-6;

/// What the draft was like when a turn began.
#[derive(Clone, Copy, Debug)]
struct Turn {
    extra: f64,
    caps: [u8; MOST_ROWS],
    /// The first one after a row got a second line for its titles.
    fresh: bool,
}

/// What is known of the light of a sheet. It outlives the draft that it was found for.
#[derive(Clone, Debug)]
pub(crate) struct Course {
    turns: Vec<Turn>,
    /// The rows that were looked at.
    known: [bool; MOST_ROWS],
    extra: f64,
    caps: [u8; MOST_ROWS],
    title_room: Vec<f64>,
    work: Work,
}

impl<'a> Lights<'a> {
    /// The waiting sheet: its extra height, its titles, and every crop.
    pub fn on_course(draft: Draft<'a>) -> (Self, Course) {
        let first = Self::follow(draft.clone(), false);
        // The cut gives way only where a side is narrower than Play. Then every row counts for every crop.
        if first.0.gives_way(&first.1) {
            Self::follow(draft, true)
        } else {
            first
        }
    }

    /// The same sheet again, from a draft that is as new.
    pub fn back_on(mut draft: Draft<'a>, course: &Course) -> Self {
        (draft.extra, draft.caps) = (course.extra, course.caps);
        draft.title_room.clone_from(&course.title_room);
        Self {
            draft,
            work: course.work.clone(),
            slots: Vec::new(),
        }
    }

    fn follow(draft: Draft<'a>, all: bool) -> (Self, Course) {
        let rows = draft.rows.len();
        let mut course = Course {
            turns: Vec::new(),
            known: [all; MOST_ROWS],
            extra: draft.extra,
            caps: draft.caps,
            title_room: Vec::new(),
            work: Work::default(),
        };
        let mut lights = Self {
            work: Work::of(draft.videos.len()),
            draft,
            slots: Vec::new(),
        };
        loop {
            lights.one_round(&mut course);
            let Some(poor) = lights.poor_row(&mut course) else {
                break;
            };
            lights.draft.two[poor] = true;
            lights.draft.caps[poor] = 2;
        }
        // The other rows only wait. Their crops belong to the extra height that the last turn began with.
        let extra = lights.draft.extra;
        if let Some(turn) = course.turns.last() {
            lights.draft.extra = turn.extra;
            for r in (0..rows).filter(|r| !course.known[*r]) {
                lights.hold_row(r);
            }
        }
        lights.draft.extra = extra;
        course.keep(&lights);
        (lights, course)
    }

    /// Turns until the extra height holds.
    fn one_round(&mut self, course: &mut Course) {
        let rows = self.draft.rows.len();
        for n in 0..TURNS {
            self.work.titles = self.draft.set_titles();
            let turn = Turn {
                extra: self.draft.extra,
                caps: self.draft.caps,
                fresh: n == 0,
            };
            course.turns.push(turn);
            let known = (0..rows).filter(|r| course.known[*r]);
            self.take(turn, known.clone());
            // Which row may need more than those that are known?
            let mut others: Vec<(f64, usize)> = (0..rows)
                .filter(|r| !course.known[*r])
                .map(|r| (self.row_at_most(r), r))
                .collect();
            others.sort_by(|a, b| b.0.total_cmp(&a.0));
            if self.draft.care == Care::Quick {
                // Nearly always the most that a row can need is what it needs.
                self.draft.extra = others.first().map_or(self.draft.extra, |other| other.0);
                break;
            }
            for (at_most, r) in others {
                if at_most <= self.most_open() + HAIR {
                    break;
                }
                self.catch_up(r, course);
            }
            let most = self.most_open();
            let more = self.draft.extra - most;
            self.draft.extra = most;
            if more.abs() < 0.5 {
                break;
            }
        }
    }

    /// One turn for some rows.
    fn take(&mut self, turn: Turn, rows: impl Iterator<Item = usize> + Clone) {
        for r in rows.clone() {
            if turn.fresh {
                self.begin(r);
            }
        }
        for r in rows.clone() {
            self.hold_row(r);
        }
        for r in rows {
            self.settle_row(r);
        }
    }

    /// Looks at a row for the first time: it goes through all turns so far.
    fn catch_up(&mut self, r: usize, course: &mut Course) {
        if std::mem::replace(&mut course.known[r], true) {
            return;
        }
        let (extra, caps) = (self.draft.extra, self.draft.caps);
        for turn in &course.turns {
            (self.draft.extra, self.draft.caps) = (turn.extra, turn.caps);
            self.take(*turn, std::iter::once(r));
        }
        (self.draft.extra, self.draft.caps) = (extra, caps);
    }

    /// The sheet with the light on a video.
    pub fn light(&mut self, course: &mut Course, i: usize, side: Side) -> Stand {
        self.catch_up(self.draft.row_of(i), course);
        let open = self.work.open[i].unwrap_or(self.draft.extra);
        let slot = self.slot(i, side, open);
        self.stand(i, side, &slot)
    }

    /// The most that a row can need. No picture is looked at.
    fn row_at_most(&self, r: usize) -> f64 {
        let need = |i: usize| {
            let (mut open, mut most) = (self.draft.extra, 0.0f64);
            for _ in 0..TURNS {
                let sides = Side::BOTH.map(|side| self.need_at_most(i, side, open));
                let need = sides[0].max(sides[1]);
                most = most.max(need);
                if (need - open).abs() < 0.3 {
                    break;
                }
                open = need;
            }
            most
        };
        self.draft.rows[r].videos().map(need).fold(0.0, f64::max)
    }

    /// Whether the cut has to give way for any video of the sheet, at any extra height that it had.
    fn gives_way(&self, course: &Course) -> bool {
        let extras = course.turns.iter().map(|turn| turn.extra);
        let most = extras.fold(self.draft.extra, f64::max);
        let gives = |i: usize| {
            Side::BOTH
                .iter()
                .any(|side| self.missing(i, *side, most) != 0.0)
        };
        (0..self.draft.videos.len()).any(gives)
    }

    /// The first row in which a title loses words on its one line in some light. It gets a second line, and everything is
    /// worked out again. Only the light on a neighbour can do that: all others only move a row to where its titles still fit.
    fn poor_row(&mut self, course: &mut Course) -> Option<usize> {
        if self.draft.care == Care::Quick {
            return None;
        }
        for r in 0..self.draft.rows.len() {
            if self.draft.caps[r] > 1 || self.draft.two[r] || !self.may_be_poor(r) {
                continue;
            }
            let videos = self.draft.rows[r].videos();
            let mut lights = videos.flat_map(|i| Side::BOTH.map(|side| (i, side)));
            let loses = lights.any(|(i, side)| {
                let stand = self.light(course, i, side);
                let mut mates = stand
                    .panels
                    .iter()
                    .filter(|panel| panel.row == r && !panel.lit);
                mates.any(|panel| panel.title.title.step > 1)
            });
            if loses {
                return Some(r);
            }
        }
        None
    }

    /// Whether a title of a row would lose words if the light took all the room from it that it may take.
    fn may_be_poor(&self, r: usize) -> bool {
        let draft = &self.draft;
        let mut poor = false;
        let top = draft.tops(0, draft.extra)[r];
        draft.row_panels(r, top, draft.lines.heights[r], 0.0, |panel| {
            let (start, end) = draft.caption(&panel, 0.0);
            let least = end - start - (1.0 - crate::light::KEEPS) * panel.width - 1.0;
            poor |= draft.videos[panel.video].title_price(least, 1) > WHOLE;
        });
        poor
    }
}

impl Course {
    pub fn keep(&mut self, lights: &Lights) {
        (self.extra, self.caps) = (lights.draft.extra, lights.draft.caps);
        self.title_room.clone_from(&lights.draft.title_room);
        self.work = lights.work.clone();
    }
}

#[cfg(test)]
#[path = "course_tests.rs"]
mod tests;
