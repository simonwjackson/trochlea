//! One state of a page: the light is on one video, and everything has its place in px.

use std::cmp::Ordering;

use serde::Serialize;

use crate::{
    draft::Half,
    hold::Waiting,
    light::{Aim, Lights, Side, Slot},
    search::Place,
    titles::Title,
    under::Under,
    words::Focus,
};

/// The page with the light on one of its videos. All places are px from the top left corner of the page.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Stand {
    pub lit: usize,
    /// Where the words of the lit video stand.
    pub side: Side,
    pub half: Half,
    pub row: usize,
    /// Where the waiting pictures of each row begin.
    pub rows: Vec<f64>,
    pub length: f64,
    /// In the order of the videos.
    pub panels: Vec<Shown>,
    /// In the tall form, where the lit picture waited. Its words stand there now.
    pub place: Option<Shown>,
    pub words: Focus,
    /// The dark that holds the words, from its top to its end.
    pub zone: (f64, f64),
    /// The one line that parts the page. In the tall form every row has its own piece of it, and it pauses where the lit
    /// picture lies. A page with one video in the tall form has none.
    pub cut: Vec<Cut>,
    /// From where to where the cut is the edge of the lit picture.
    pub light: Option<(f64, f64)>,
}

/// A picture and its title.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Shown {
    pub row: usize,
    /// From `x` to `x + width` at half its height.
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    /// Which of its sides leans with the cut.
    pub cut_left: bool,
    pub cut_right: bool,
    pub lit: bool,
    pub picture: Pictured,
    pub title: Caption,
}

/// Where the whole picture lies, from the corner of its panel. The panel shows a part of it.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Pictured {
    pub width: f64,
    pub left: f64,
    pub top: f64,
    /// The whole picture is in sight and smaller than its panel. What it does not fill is black.
    pub inside: bool,
}

impl Pictured {
    pub(crate) const fn of(place: Place, inside: bool) -> Self {
        let Place { width, left, top } = place;
        Self {
            width,
            left,
            top,
            inside,
        }
    }
}

/// A title under a picture. `y` is the lower edge of the waiting picture.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Caption {
    pub x: f64,
    pub y: f64,
    #[serde(flatten)]
    pub title: Title,
    /// Only in a list.
    pub under: Option<Under>,
}

/// A piece of the line that parts the page.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Cut {
    pub top: f64,
    pub end: f64,
    pub x_top: f64,
    pub x_end: f64,
}

/// A page without light. In endless mode the next twelve follow under the first ones, as a page of their own. Only one video in
/// all of them is in the light, so the other pages sleep: every row at its waiting height. All places start at the top of
/// that page.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Asleep {
    pub length: f64,
    /// Where the pictures of each row begin.
    pub rows: Vec<f64>,
    pub panels: Vec<Shown>,
    pub cut: Vec<Cut>,
}

impl Waiting<'_> {
    pub fn asleep(&self) -> Asleep {
        let draft = self.draft;
        let first = usize::from(draft.alone);
        let (tops, rest) = (draft.tops(0, 0.0), draft.tops(0, draft.extra_of(0)));
        // Where the first video stands alone, every row keeps the piece of the cut that it has when he comes to the page.
        let moved = |q: usize| if draft.alone { rest[q] - tops[q] } else { 0.0 };
        let mut panels = Vec::with_capacity(draft.videos.len());
        for (q, top) in tops.iter().enumerate().take(draft.rows.len()) {
            let height = draft.lines.heights[q];
            draft.row_panels(q, top + moved(q), height, 0.0, |panel| {
                let mut shown = self.shown(&panel, 0.0, false);
                shown.y = *top;
                shown.title.y = top + height;
                shown.title.title = self.titles[panel.video].clone();
                panels.push(shown);
            });
        }
        let length = draft.length(0.0);
        let piece = || Cut {
            top: tops[first],
            end: length,
            x_top: draft.cut_at(tops[first] + moved(first), 0.0),
            x_end: draft.cut_at(length + moved(first), 0.0),
        };
        Asleep {
            length,
            rows: tops[..draft.rows.len()].to_vec(),
            panels,
            cut: (draft.rows.len() > first).then(piece).into_iter().collect(),
        }
    }
}

impl Lights<'_> {
    pub fn waiting(&self) -> Waiting<'_> {
        Waiting {
            draft: &self.draft,
            titles: &self.work.titles,
            held: &self.work.held,
        }
    }

    pub fn stand(&self, i: usize, side: Side, slot: &Slot) -> Stand {
        let draft = &self.draft;
        let (scale, r, half) = (draft.scale, draft.row_of(i), draft.half_of(i));
        let open = self.work.open[i].unwrap_or(draft.extra);
        let give = self.work.give[i].on(side);
        let tops = draft.tops(r, open);
        let mut rows = tops[..draft.rows.len()].to_vec();
        if side == Side::Above {
            rows[r] += open;
        }
        let mut panels = Vec::with_capacity(draft.videos.len());
        for (q, y) in rows.iter().enumerate() {
            draft.row_panels(q, *y, draft.lines.heights[q], give, |panel| {
                if q != r || draft.half_of(panel.video) != half {
                    panels.push(panel);
                }
            });
        }
        let aim = Aim {
            video: i,
            y: slot.panel.y,
            width: slot.panel.width,
            height: slot.panel.height,
        };
        panels.extend(
            draft
                .beside(aim, give, rows[r])
                .iter()
                .filter(|panel| panel.video != i),
        );
        panels.push(slot.panel);
        panels.sort_by_key(|panel| panel.video);
        let waiting = self.waiting();
        let shown = |panel: &crate::draft::Panel| {
            let lit = panel.video == i;
            let mut shown = waiting.shown(panel, give, !lit);
            if lit {
                shown.lit = true;
                shown.picture = Pictured::of(slot.place, slot.inside);
            }
            shown
        };
        let (top, bottom) = (slot.panel.y, slot.panel.y + slot.panel.height);
        let length = draft.length(open);
        Stand {
            lit: i,
            side,
            half,
            row: r,
            length,
            panels: panels.iter().map(shown).collect(),
            place: None,
            words: draft.videos[i]
                .said
                .place(&slot.block, scale, (slot.x, slot.y), None),
            zone: if side == Side::Above {
                (tops[r], top)
            } else {
                (
                    bottom,
                    tops[r] + draft.lines.heights[r] + draft.captions()[r] + open,
                )
            },
            cut: vec![Cut {
                top: 0.0,
                end: length,
                x_top: draft.cut_at(0.0, give),
                x_end: draft.cut_at(length, give),
            }],
            light: slot.panel.is_cut().then_some((top, bottom)),
            rows,
        }
    }
}

/// How a page goes from one light to the next.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Opening {
    pub side: Side,
    /// How far the page is rolled then.
    pub scroll: f64,
    /// The dark under the end of the page when it gets shorter than where he is. It stays until he rolls the page himself.
    pub beyond: f64,
}

/// Where a state lies in something longer: a sheet in its list. A page is alone.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Seen {
    pub by: f64,
    /// The length of the whole.
    pub length: f64,
}

/// What was tapped: how high its picture was, whether the light was on a row above it, on its own, or below it, and where its
/// words stood.
pub(crate) type Tapped = (f64, Ordering, Side);

/// Which side a row opens to. The tapped picture must stay under the finger, and as much as possible of it and its words in
/// sight. `next` is the page with the light on the tapped video, with its words below and above. `scroll` and `window` say
/// what is in sight now.
pub(crate) fn opens(
    (from, light, side): Tapped,
    next: [(&Stand, Seen); 2],
    scroll: f64,
    window: f64,
) -> Opening {
    let [below, above] = next;
    let same = light == Ordering::Equal;
    let first = if same {
        side == Side::Below
    } else {
        light == Ordering::Greater
    };
    let order = if first {
        [below, above]
    } else {
        [above, below]
    };
    let [one, other] = order.map(|(stand, seen)| {
        let panel = &stand.panels[stand.lit];
        let waits = seen.by + stand.rows[stand.row];
        let to = (scroll + waits - from).max(0.0);
        let (top, low) = (
            seen.by + panel.y.min(stand.zone.0),
            seen.by + (panel.y + panel.height).max(stand.zone.1 - 14.0),
        );
        // A row that moves on the page also moves along the cut.
        let along = if same {
            0.0
        } else {
            (waits - from).abs() * 0.14
        };
        let slip = (from - scroll - waits).max(0.0) + along;
        let beyond = (to + window - window.max(seen.length)).max(0.0);
        let hidden = (to - top).max(0.0) + (low - to - window).max(0.0);
        let opening = Opening {
            side: stand.side,
            scroll: to,
            beyond,
        };
        (opening, slip * 4.0 + hidden + beyond)
    });
    if other.1 < one.1 - 1.0 {
        other.0
    } else {
        one.0
    }
}
