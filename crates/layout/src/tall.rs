//! The tall form of the light, for windows where the first video stands alone, as on a phone, and for the lists there. Every
//! lit video takes the form of the first one.
//!
//! The picture opens above its row, whole, over the full width or, in a large upright window, over three quarters of it at the
//! edge of its own side of the cut. Its words and Play stand below it, where the picture
//! waited. The row, the other pictures in it and the cut stand still: every row keeps its own piece of the cut, and the pieces
//! make one line. The line pauses where the lit picture lies.
//!
//! Two places of the page are in use here: where a row stands on the page, and where it rests. Its cut runs as it does on the
//! resting page. So everything sideways is worked out at the place of rest, and then moved up or down.

use crate::{
    draft::{Draft, Half, Panel},
    hold::{Held, Waiting, published},
    in_place::{Span, Way},
    light::Side,
    rows::MOST_ROWS,
    scale::{CUT, room},
    search::Place,
    stand::{Cut, Opening, Pictured, Seen, Stand},
    titles::Title,
};

/// Between the lit picture and what stands over it (titles have their own room already), and the row under it.
const ABOVE: f64 = 4.0;
const BELOW: f64 = 20.0;
/// Between the last word and the next row.
const LOW: f64 = 18.0;
/// What each px costs that the page gets longer.
const LONGER: f64 = 0.25;
/// What an empty place costs, for each px that it is higher than the picture that waits beside it.
const HOLE: f64 = 3.0;
/// What each px costs that the cut gives way, and how far it goes in one step.
const GIVES: f64 = 0.9;
const STEP: f64 = 6.0;

/// The words of a video in its own place, and what they need.
#[derive(Clone, Debug)]
struct Wording {
    way: Way,
    x: f64,
    /// How far under the top of the row they begin.
    under: f64,
    height: f64,
    /// How far the cut gives way, to the right.
    give: f64,
    /// What the row gets on top of its own height.
    more: f64,
    cost: f64,
}

/// The lit picture.
#[derive(Clone, Copy, Debug)]
struct Big {
    width: f64,
    height: f64,
    place: Place,
}

/// Where the words may stand in the place of a picture. Beside a leaning cut it is narrower the higher they are.
struct Room<'a> {
    draft: &'a Draft<'a>,
    panel: Panel,
    /// Nothing when the picture is alone on its side.
    beside: bool,
    left: bool,
    give: f64,
    /// The height of the row with its titles.
    row: f64,
}

impl Room<'_> {
    fn cut(&self, y: f64) -> f64 {
        self.draft.cut_at(self.panel.y + y, self.give)
    }

    fn clear(&self) -> f64 {
        clear_of_the_cut(self.draft)
    }

    /// The narrowest part of the place beside words that are so high.
    fn own(&self, height: f64) -> (f64, f64) {
        let (scale, panel) = (self.draft.scale, &self.panel);
        let end = panel.x + panel.width;
        let from = if panel.sides.left {
            self.cut(height) + self.clear()
        } else if panel.x < 1.0 {
            scale.pad
        } else {
            panel.x + scale.pad
        };
        let to = if panel.sides.right {
            self.cut(0.0) - self.clear()
        } else if end > scale.width - 1.0 {
            scale.width - scale.pad
        } else {
            end - scale.right
        };
        (from, to)
    }

    fn whole_side(&self, height: f64) -> (f64, f64) {
        let scale = self.draft.scale;
        if self.left {
            (scale.pad, self.cut(self.row) - self.clear())
        } else {
            (self.cut(height) + self.clear(), scale.width - scale.pad)
        }
    }

    /// All ways to set the words, and where each begins. The width depends on the height and the height on the width: so it
    /// is tried with a guess, and again with what came out.
    fn ways(&self) -> Vec<(Way, f64)> {
        let scale = self.draft.scale;
        let low = self.row - 1.5 * room(scale.title.size) + 14.0;
        let with = |guess: f64| {
            let (x, end) = self.own(guess);
            let span = self.beside.then(|| {
                let (from, to) = self.whole_side(guess);
                Span { from, to, x, low }
            });
            self.draft.videos[self.panel.video]
                .said
                .in_place(scale, end - x, span)
        };
        let mut ways = Vec::new();
        for guess in [110.0, 150.0, 190.0, 230.0, 270.0] {
            for way in with(guess)
                .into_iter()
                .filter(|way| way.height <= guess + 0.5)
            {
                let x = self.own(way.height).0;
                ways.push((way, x));
            }
        }
        if ways.is_empty() {
            let x = self.own(330.0).0;
            ways.extend(with(330.0).into_iter().map(|way| (way, x)));
        }
        ways
    }
}

fn clear_of_the_cut(draft: &Draft) -> f64 {
    room(draft.scale.fact.size) + 2.0 + draft.scale.cut / 2.0
}

/// What is found out about a tall page. It outlives the draft that it was found for.
#[derive(Clone, Debug)]
pub(crate) struct Found {
    titles: Vec<Title>,
    held: Vec<Held>,
    /// For every video but a first one that stands alone.
    words: Vec<Option<Wording>>,
    caps: [u8; MOST_ROWS],
    title_room: Vec<f64>,
}

/// A page or a sheet of a list in the tall form.
#[derive(Debug)]
pub(crate) struct Tall<'a> {
    pub draft: Draft<'a>,
    pub found: Found,
}

impl<'a> Tall<'a> {
    pub fn of(mut draft: Draft<'a>) -> Self {
        let videos = draft.videos;
        if draft.alone {
            draft.first = Some(draft.first_opens());
        }
        let titles = draft.set_titles();
        let words = |i: usize| {
            let parted = draft.half_of(i) != Half::Alone;
            parted.then(|| draft.wording(i)).flatten()
        };
        let words: Vec<Option<Wording>> = (0..videos.len()).map(words).collect();
        let gives = || words.iter().flatten().map(|words| words.give);
        let (low, high) = (gives().fold(0.0, f64::min), gives().fold(0.0, f64::max));
        let more = words
            .iter()
            .flatten()
            .map(|words| words.more)
            .fold(0.0, f64::max);
        let way = (low, high.max(CUT * more));
        let held = (0..draft.rows.len())
            .flat_map(|r| draft.hold_row(r, way))
            .collect();
        Self {
            found: Found {
                titles,
                held,
                words,
                caps: draft.caps,
                title_room: draft.title_room.clone(),
            },
            draft,
        }
    }

    /// The same sheet again, from a draft that is as new.
    pub fn back_on(mut draft: Draft<'a>, found: &Found) -> Self {
        draft.caps = found.caps;
        draft.title_room.clone_from(&found.title_room);
        Self {
            draft,
            found: found.clone(),
        }
    }

    pub fn waiting(&self) -> Waiting<'_> {
        Waiting {
            draft: &self.draft,
            titles: &self.found.titles,
            held: &self.found.held,
        }
    }

    /// The lit picture. A first one that stands alone is as large as it can be while it waits. A refused video has nothing to
    /// open: its row stays shut, and Undo stands in its place.
    fn big(&self, i: usize) -> Option<Big> {
        let (draft, video) = (&self.draft, &self.draft.videos[i]);
        if draft.half_of(i) == Half::Alone || video.said.refused {
            return None;
        }
        let width = draft.lit_width();
        let height = width / video.look.whole.clamp(1.3, 2.1);
        let (place, _) = published(video.look, width, height, draft.care);
        Some(Big {
            width,
            height,
            place,
        })
    }

    pub fn stand(&self, i: usize) -> Stand {
        let draft = &self.draft;
        let (scale, r, count) = (draft.scale, draft.row_of(i), draft.rows.len());
        let (captions, heights) = (draft.captions(), &draft.lines.heights);
        let (words, big) = (self.found.words[i].as_ref(), self.big(i));
        // The first row of a list opens right under the head.
        let above = if r == 0 && draft.sheet.is_some_and(|sheet| sheet.first) {
            0.0
        } else {
            ABOVE
        };
        let open = big.map_or(0.0, |big| above + big.height + BELOW);
        let (more, give) = words.map_or((0.0, 0.0), |words| (words.more, words.give));
        let opens = draft.half_of(i) != Half::Alone;
        let rest = draft.tops(0, draft.extra_of(0));
        let mut tops = rest;
        if opens {
            tops = draft.tops(0, 0.0);
            for (q, top) in tops.iter_mut().enumerate().skip(r) {
                *top += open + if q > r { more } else { 0.0 };
            }
        }
        // From the page to the place of rest.
        let moved = |q: usize| {
            if opens && q >= r {
                rest[r] - tops[r]
            } else {
                rest[q] - tops[q]
            }
        };
        let gives = |q: usize| if opens && q >= r { give } else { 0.0 };
        let waiting = self.waiting();
        let mut panels = Vec::with_capacity(draft.videos.len());
        for q in 0..count {
            draft.row_panels(q, tops[q] + moved(q), heights[q], gives(q), |panel| {
                let mut shown = waiting.shown(&panel, gives(q), opens && q >= r);
                shown.y = tops[q];
                shown.title.y = tops[q] + panel.height;
                shown.lit = panel.video == i;
                panels.push(shown);
            });
        }
        let length = draft.length(if opens {
            open + more
        } else {
            draft.extra_of(0)
        });
        let end = |q: usize| {
            if q + 1 == count {
                length
            } else if big.is_some() && q + 1 == r {
                tops[q] + heights[q] + captions[q] - 1.5 * room(scale.title.size) + 2.0
            } else {
                tops[q + 1]
            }
        };
        let piece = |q: usize| Cut {
            top: tops[q],
            end: end(q),
            x_top: draft.cut_at(tops[q] + moved(q), gives(q)),
            x_end: draft.cut_at(end(q) + moved(q), gives(q)),
        };
        let place = words.map(|_| panels[i].clone());
        let (words, zone) = if let Some(words) = words {
            let at = (words.x, tops[r] + words.under);
            (
                draft.videos[i].said.place_in(&words.way, scale, at),
                (tops[r], tops[r] + words.height),
            )
        } else {
            let (said, low) = (&draft.videos[i].said, heights[0]);
            let block = said.arrange(scale, scale.width - 2.0 * scale.pad, 0.0);
            let focus = said.place(
                &block,
                scale,
                (scale.pad, low + scale.words.top),
                Some(scale.width - scale.pad),
            );
            (focus, (low, low + captions[0] + draft.extra_of(0)))
        };
        if let Some(big) = big {
            let x = if draft.half_of(i) == Half::Left {
                0.0
            } else {
                scale.width - big.width
            };
            let lit = &mut panels[i];
            (lit.x, lit.y) = (x, tops[r] - BELOW - big.height);
            (lit.width, lit.height) = (big.width, big.height);
            (lit.cut_left, lit.cut_right) = (false, false);
            lit.picture = Pictured::of(big.place, false);
        }
        Stand {
            lit: i,
            side: Side::Below,
            half: draft.half_of(i),
            row: r,
            rows: tops[..count].to_vec(),
            length,
            panels,
            place,
            words,
            zone,
            cut: (usize::from(draft.alone)..count).map(piece).collect(),
            light: None,
        }
    }
}

impl Draft<'_> {
    /// The words in the place of a video: every way to set them, with the cut where it is or giving way a little, and the
    /// best of them. An empty place under the titles beside them should not be higher than the picture that waits there.
    fn wording(&self, i: usize) -> Option<Wording> {
        let (scale, r, half) = (self.scale, self.row_of(i), self.half_of(i));
        let (y, height) = (self.tops(0, self.extra_of(0))[r], self.lines.heights[r]);
        let (row, below) = (height + self.captions()[r], 1.5 * room(scale.title.size));
        let left = half == Half::Left;
        let mut best: Option<Wording> = None;
        let mut full = false;
        for step in 0u32.. {
            let give = STEP * f64::from(step);
            if give > 0.4 * scale.width || best.is_some() && give > 0.2 * scale.width {
                break;
            }
            let (mut own, mut side) = (Panel::NONE, 0);
            self.row_panels(r, y, height, half.sign() * give, |panel| {
                side += usize::from(self.half_of(panel.video) == half);
                if panel.video == i {
                    own = panel;
                }
            });
            let room = Room {
                draft: self,
                panel: own,
                beside: side > 1,
                left,
                give: half.sign() * give,
                row,
            };
            for (way, x) in room.ways() {
                let more = (way.height + LOW - row).max(0.0);
                let hole = (more + below - height).max(0.0);
                full |= more + below <= height;
                let cost = way.price + LONGER * more + HOLE * hole + GIVES * give;
                if best.as_ref().is_none_or(|best| cost < best.cost - 0.01) {
                    best = Some(Wording {
                        x,
                        under: 0.0,
                        height: way.height,
                        give: half.sign() * give,
                        more,
                        cost,
                        way,
                    });
                }
            }
            if full && step > 0 || best.is_some() && left && side < 2 {
                break;
            }
        }
        best.or_else(|| self.beneath(i, y, row, left))
    }

    /// No word fits in the place: they stand under the whole side. Right of the cut their height says where they may begin,
    /// because the cut comes nearer the farther down they reach. So it is tried until both agree.
    fn beneath(&self, i: usize, y: f64, row: f64, left: bool) -> Option<Wording> {
        let (scale, clear) = (self.scale, clear_of_the_cut(self));
        let mut found: Option<(f64, Way)> = None;
        let mut tall = 150.0;
        for _ in 0..8 {
            let (x, end) = if left {
                (scale.pad, self.cut_at(y + row, 0.0) - clear)
            } else {
                (
                    self.cut_at(y + row + tall, 0.0) + clear,
                    scale.width - scale.pad,
                )
            };
            let ways = self.videos[i].said.in_place(scale, end - x, None);
            let way = ways.into_iter().next().or(found.map(|found| found.1))?;
            let height = way.height;
            found = Some((x, way));
            if height <= tall + 0.5 {
                break;
            }
            tall = height;
        }
        let (x, way) = found?;
        let under = row - 1.5 * room(scale.title.size) + 14.0;
        let height = under + way.height;
        Some(Wording {
            x,
            under,
            height,
            give: 0.0,
            more: height + LOW - row,
            cost: 0.0,
            way,
        })
    }
}

/// The page rolls so that the row of the tapped picture stays where it is, and only what is above it moves. If the lit
/// picture or its words would not be in sight, clear of the fade at the foot, it rolls as much farther as that needs. `was`:
/// where the row was before.
pub(crate) fn rolls(was: f64, next: &Stand, seen: Seen, scroll: f64, window: f64) -> Opening {
    let want = scroll + seen.by + next.rows[next.row] - was;
    let foot = seen.length.min(seen.by + next.zone.1 + 40.0);
    let to = want
        .max(foot - window)
        .min(seen.by + next.panels[next.lit].y)
        .max(0.0);
    Opening {
        side: Side::Below,
        scroll: to,
        beyond: (to + window - window.max(seen.length)).max(0.0),
    }
}
