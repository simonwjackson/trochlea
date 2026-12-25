//! Up to twelve videos and a window give one page. Pure: the same input always gives the same page.
//!
//! Where a window is narrow, the first video stands alone: full width, and whole. The one cut begins under it. Elsewhere the
//! first video shares its row, and the cut begins at the top. The cut parts every row below its beginning and runs on
//! through the titles. Every row waits at its own height.
//!
//! The light has two forms. On a wide window the lit picture grows in its row, and its words stand under or over it. On a
//! narrow one it opens above its row, over the full width or most of it, and its words stand where it waited. In both the row in the
//! light gets some extra height, and rows only move up and down.
//!
//! A list, such as New or Search, uses the same light on rows of equal pictures: `List` and `Shelf`.
//!
//! This is a port of `docs/design/layout` from the design guide, and gives the same pages.

mod arrange;
mod course;
mod crop;
mod draft;
mod hold;
mod in_place;
mod letters;
mod light;
mod look;
mod rest;
mod rows;
mod scale;
mod search;
mod shelf;
mod slide;
mod stand;
mod tall;
mod titles;
mod under;
mod video;
mod words;

use serde::Serialize;

use crate::{
    crop::Care,
    light::Lights,
    rest::Plan,
    stand::Seen,
    tall::Tall,
    video::{Known, Video},
};
pub use crate::{
    crop::Leans,
    draft::Half,
    hold::crop_of as crop,
    letters::{Font, PAGE, PAGE_STRONG, PAGE_TIGHT, measure},
    light::Side,
    look::{Area, Face, Picture},
    scale::{CAP, CUT, DOWN, SLOPE, Scale, Text, Window, room},
    shelf::{List, Lit, Sheet, Shelf},
    stand::{Asleep, Caption, Cut, Opening, Pictured, Shown, Stand},
    titles::{Lines, Title, lines, shorten},
    under::{Says, Under},
    video::{Listed, Shape, State},
    words::{Focus, Plate, Quiet},
};

/// The videos of a day. What does not depend on the window is worked out once and kept, so the next window is faster.
#[derive(Clone, Debug)]
pub struct Day(Vec<Known>);

impl Day {
    /// The best video first. Only the first twelve are taken (D11).
    #[must_use]
    pub fn new(videos: Vec<Shape>) -> Self {
        Self(
            videos
                .into_iter()
                .take(video::MOST)
                .map(Known::of)
                .collect(),
        )
    }

    /// The best page for a window. Nothing when there are no videos, or the window is too small for any page.
    ///
    /// The first one takes up to a tenth of a second, so it is no work for the thread of the screen.
    #[must_use]
    pub fn page(&self, window: &Window) -> Option<Page> {
        self.lay_out(window, None, Care::Full)
    }

    /// Nearly the best page, in a few milliseconds: for a window that changes its size, until `page` is there. `last` is the
    /// page that he sees now. The rows stay as they are there when the new window allows that.
    #[must_use]
    pub fn quick(&self, window: &Window, last: Option<&Page>) -> Option<Page> {
        self.lay_out(window, last, Care::Quick)
    }

    fn lay_out(&self, window: &Window, last: Option<&Page>, care: Care) -> Option<Page> {
        if self.0.is_empty() {
            return None;
        }
        let scale = Scale::of(window);
        let videos: Vec<Video> = self
            .0
            .iter()
            .map(|known| Video::of(known, &scale))
            .collect();
        let same = last.and_then(|page| rest::like(&videos, &scale, &page.plan));
        let draft = same.or_else(|| rest::at_rest(&videos, &scale, care))?;
        if draft.alone {
            let tall = Tall::of(draft);
            let lights = Form::Tall((0..videos.len()).map(|i| tall.stand(i)).collect());
            let (plan, asleep) = (Plan::of(&tall.draft), tall.waiting().asleep());
            return Some(Page {
                scale,
                lights,
                asleep,
                plan,
            });
        }
        let mut wide = Lights::of(draft);
        loop {
            let stands: Vec<[Stand; 2]> = (0..videos.len()).map(|i| wide.both(i)).collect();
            if !wide.gives_lines(&stands) {
                let lights = Form::Wide(stands);
                let (plan, asleep) = (Plan::of(&wide.draft), wide.waiting().asleep());
                return Some(Page {
                    scale,
                    lights,
                    asleep,
                    plan,
                });
            }
        }
    }
}

impl Lights<'_> {
    /// The states of a video, with its words below and above.
    fn both(&self, i: usize) -> [Stand; 2] {
        let [below, above] = &self.slots[i];
        [
            self.stand(i, Side::Below, below),
            self.stand(i, Side::Above, above),
        ]
    }

    /// The finished page looks at itself in every light: a row in which a title loses words on its one line gets a second
    /// line, and the page is worked out again. False when no row needs that.
    fn gives_lines(&mut self, stands: &[[Stand; 2]]) -> bool {
        let draft = &mut self.draft;
        let all = || stands.iter().flatten().flat_map(|stand| &stand.panels);
        let loses = |r: usize| {
            all().any(|panel| panel.row == r && !panel.lit && panel.title.title.step > 1)
        };
        let Some(poor) =
            (0..draft.rows.len()).find(|r| draft.caps[*r] < 2 && !draft.two[*r] && loses(*r))
        else {
            return false;
        };
        draft.two[poor] = true;
        draft.caps[poor] = 2;
        if !draft.long {
            let lead = draft.scale.title.lead;
            self.stretch(-lead);
        }
        self.settle();
        true
    }
}

/// Every state of the light, in the order of the videos.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
enum Form {
    /// The first video stands alone, and the words always stand below.
    Tall(Vec<Stand>),
    /// With the words below and above.
    Wide(Vec<[Stand; 2]>),
}

/// A finished page: plain data, with every state of the light in it.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Page {
    #[serde(skip)]
    pub scale: Scale,
    lights: Form,
    asleep: Asleep,
    #[serde(skip)]
    plan: Plan,
}

impl Page {
    /// The first video stands alone, and every lit picture opens above its row.
    #[must_use]
    pub const fn is_tall(&self) -> bool {
        matches!(self.lights, Form::Tall(_))
    }

    /// The page while the light is on another page above or under it, in endless mode.
    #[must_use]
    pub const fn asleep(&self) -> &Asleep {
        &self.asleep
    }

    /// The page as he sees it first: the light is on the best video.
    #[must_use]
    pub fn rest(&self) -> &Stand {
        match &self.lights {
            Form::Tall(all) => &all[0],
            Form::Wide(all) => &all[0][0],
        }
    }

    /// The page with the light on a video, and its words on this side. In the tall form they always stand below. Nothing
    /// when the page does not have so many videos.
    #[must_use]
    pub fn lit(&self, video: usize, side: Side) -> Option<&Stand> {
        match &self.lights {
            Form::Tall(all) => all.get(video),
            Form::Wide(all) => all
                .get(video)
                .map(|[below, above]| if side == Side::Below { below } else { above }),
        }
    }

    /// Where the light goes when he taps a video, so that its picture or its row stays under the finger. `before` is what
    /// he sees now, `scroll` how far the page is rolled, and `height` how much of it is in sight.
    #[must_use]
    pub fn opens(&self, before: &Stand, video: usize, scroll: f64, height: f64) -> Option<Opening> {
        let alone = |stand: &Stand| Seen {
            by: 0.0,
            length: stand.length,
        };
        match &self.lights {
            Form::Tall(all) => {
                let next = all.get(video)?;
                let was = before.rows[next.row];
                Some(tall::rolls(was, next, alone(next), scroll, height))
            }
            Form::Wide(all) => {
                let [below, above] = all.get(video)?;
                let light = before.row.cmp(&below.row);
                let tapped = (before.panels[video].y, light, before.side);
                let next = [(below, alone(below)), (above, alone(above))];
                Some(stand::opens(tapped, next, scroll, height))
            }
        }
    }
}
