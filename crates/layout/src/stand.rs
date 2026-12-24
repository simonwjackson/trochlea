//! One state of a page: the light is on one video, and everything has its place in px.

use serde::Serialize;

use crate::{
    draft::{Half, Panel},
    light::{Aim, Lights, Side, Slot},
    search::Place,
    titles::{Title, set},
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
    /// Where the pictures beside the lit one begin.
    pub waits: f64,
    pub length: f64,
    /// In the order of the videos.
    pub panels: Vec<Shown>,
    pub words: Focus,
    /// The dark that holds the words, from its top to its end.
    pub zone: (f64, f64),
    pub cut: Cut,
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
    /// All of it is in sight, with dark beside it.
    pub inside: bool,
}

/// A title under a picture. `y` is the lower edge of the picture.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Caption {
    pub x: f64,
    pub y: f64,
    #[serde(flatten)]
    pub title: Title,
}

/// The one line that parts the page.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Cut {
    pub top: f64,
    pub end: f64,
    pub x_top: f64,
    pub x_end: f64,
    /// From where to where it is the edge of the lit picture.
    pub light: Option<(f64, f64)>,
}

impl Lights<'_> {
    pub fn stand(&self, i: usize, side: Side) -> Stand {
        let draft = &self.draft;
        let (scale, r, half) = (draft.scale, draft.row_of(i), draft.half_of(i));
        let alone = half == Half::Alone;
        let side = if alone { Side::Below } else { side };
        let (open, give) = (self.open[i], self.give[i].on(side));
        let (tops, slot) = (
            draft.tops(r, open),
            &self.slots[i][usize::from(side == Side::Above)],
        );
        let waits = if side == Side::Above {
            tops[r] + open
        } else {
            tops[r]
        };
        let mut panels = Vec::with_capacity(draft.videos.len());
        for (q, top) in tops.iter().enumerate().take(draft.rows.len()) {
            let y = if q == r { waits } else { *top };
            draft.row_panels(q, y, draft.lines.heights[q], give, |panel| {
                if q != r || draft.half_of(panel.video) != half {
                    panels.push(self.shown(&panel, (i, slot), give));
                }
            });
        }
        let aim = Aim {
            video: i,
            y: slot.panel.y,
            width: slot.panel.width,
            height: slot.panel.height,
        };
        for panel in draft.beside(aim, give, waits).iter() {
            let panel = if panel.video == i { &slot.panel } else { panel };
            panels.push(self.shown(panel, (i, slot), give));
        }
        panels.sort_by_key(|(video, _)| *video);
        let (top, bottom) = (slot.panel.y, slot.panel.y + slot.panel.height);
        let length = draft.length(open);
        let start = if draft.alone { tops[1] } else { 0.0 };
        Stand {
            lit: i,
            side,
            half,
            row: r,
            waits,
            length,
            panels: panels.into_iter().map(|(_, shown)| shown).collect(),
            words: draft.videos[i]
                .said
                .place(&slot.block, scale, slot.x, slot.y, slot.end),
            zone: if side == Side::Above {
                (tops[r], top)
            } else {
                (
                    bottom,
                    tops[r] + draft.lines.heights[r] + draft.captions()[r] + open,
                )
            },
            cut: Cut {
                top: start,
                end: length,
                x_top: draft.cut_at(start, give),
                x_end: draft.cut_at(length, give),
                light: slot.panel.is_cut().then_some((top, bottom)),
            },
        }
    }

    fn shown(&self, panel: &Panel, (lit, slot): (usize, &Slot), give: f64) -> (usize, Shown) {
        let (draft, i) = (&self.draft, panel.video);
        let (place, inside) = if i == lit {
            (slot.place, slot.inside)
        } else {
            let held = &self.held[i];
            let left = held.x - panel.x;
            (Place { left, ..held.place }, false)
        };
        let (start, end) = draft.caption(panel, give);
        let wide = end - start;
        let title = if wide >= draft.title_room[i] - 1.0 {
            self.titles[i].clone()
        } else {
            set(
                &draft.videos[i].short,
                draft.scale.title.size,
                wide.max(20.0),
                draft.caps[panel.row],
            )
        };
        let shown = Shown {
            row: panel.row,
            x: panel.x,
            y: panel.y,
            width: panel.width,
            height: panel.height,
            cut_left: panel.sides.left,
            cut_right: panel.sides.right,
            lit: i == lit,
            picture: Pictured {
                width: place.width,
                left: place.left,
                top: place.top,
                inside,
            },
            title: Caption {
                x: start,
                y: panel.y + panel.height,
                title,
            },
        };
        (i, shown)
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

/// Which side a row opens to. The tapped picture must stay under the finger, and as much as possible of it and its words in
/// sight. `next` is the page with the light on the tapped video, with its words below and above. `scroll` and `window` say
/// what is in sight now.
pub(crate) fn opens(before: &Stand, next: [&Stand; 2], scroll: f64, window: f64) -> Opening {
    let [below, above] = next;
    let (from, same) = (&before.panels[below.lit], below.row == before.row);
    let first = if same {
        before.side == Side::Below
    } else {
        below.row < before.row
    };
    let order = if first {
        [below, above]
    } else {
        [above, below]
    };
    let [one, other] = order.map(|stand| {
        let panel = &stand.panels[stand.lit];
        let to = (scroll + stand.waits - from.y).max(0.0);
        let (top, low) = (
            panel.y.min(stand.zone.0),
            (panel.y + panel.height).max(stand.zone.1 - 14.0),
        );
        // A row that moves on the page also moves along the cut.
        let along = if same {
            0.0
        } else {
            (stand.waits - from.y).abs() * 0.14
        };
        let slip = (from.y - scroll - stand.waits).max(0.0) + along;
        let beyond = (to + window - window.max(stand.length)).max(0.0);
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
