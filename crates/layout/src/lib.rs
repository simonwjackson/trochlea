//! Up to twelve videos and a window give one page. Pure: the same input always gives the same page.
//!
//! Where a window is narrow, the first video stands alone: full width, and whole. The one cut begins under it. Elsewhere the
//! first video shares its row, and the cut begins at the top. The cut parts every row below its beginning and runs on
//! through the titles. Every row waits at its own height. The row in the light gets the same extra height, wherever it is.
//!
//! Nothing in the page moves sideways: the cut stands still, the upright edges between pictures too, and so do the pictures
//! inside their panels. Rows only move up and down, and slide past the cut as they do.
//!
//! This is a port of `docs/design/layout` from the design guide, and gives the same pages.

mod alone;
mod crop;
mod draft;
mod letters;
mod light;
mod look;
mod rest;
mod rows;
mod scale;
mod search;
mod stand;
mod titles;
mod video;
mod words;

use serde::Serialize;

pub use crate::{
    draft::Half,
    letters::{Font, PAGE, PAGE_STRONG, PAGE_TIGHT, measure},
    light::Side,
    look::{Area, Face, Picture},
    scale::{CUT, Scale, Text, Window},
    stand::{Caption, Cut, Opening, Pictured, Shown, Stand},
    titles::Title,
    video::{Shape, State},
    words::{Focus, Plate, Quiet},
};
use crate::{
    light::Lights,
    video::{Known, Video},
};

/// The videos of a day. What does not depend on the window is worked out once and kept, so the next window is faster.
#[derive(Debug)]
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
    #[must_use]
    pub fn page(&self, window: &Window) -> Option<Page> {
        if self.0.is_empty() {
            return None;
        }
        let scale = Scale::of(window);
        let videos: Vec<Video> = self
            .0
            .iter()
            .map(|known| Video::of(known, &scale))
            .collect();
        let mut lights = Lights::of(rest::at_rest(&videos, &scale)?);
        loop {
            let both = |i: usize| Side::BOTH.map(|side| lights.stand(i, side));
            let stands: Vec<[Stand; 2]> = (0..videos.len()).map(both).collect();
            if !lights.gives_lines(&stands) {
                let rest = stands[0][0].clone();
                return Some(Page {
                    scale,
                    lights: if lights.draft.alone {
                        alone::lights()
                    } else {
                        stands
                    },
                    rest,
                });
            }
        }
    }
}

impl Lights<'_> {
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

/// A finished page: plain data, with every state of the light in it.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Page {
    #[serde(skip)]
    pub scale: Scale,
    /// The page as he sees it first: the light is on the best video.
    pub rest: Stand,
    lights: Vec<[Stand; 2]>,
}

impl Page {
    /// The page with the light on a video. Nothing where the first video stands alone: those states are not drawn yet.
    #[must_use]
    pub fn lit(&self, video: usize, side: Side) -> Option<&Stand> {
        let [below, above] = self.lights.get(video)?;
        Some(if side == Side::Below { below } else { above })
    }

    /// Where the light goes when he taps a video, so that its picture stays under the finger. `scroll` is how far the page is
    /// rolled, and `height` how much of it is in sight.
    #[must_use]
    pub fn opens(&self, before: &Stand, video: usize, scroll: f64, height: f64) -> Option<Opening> {
        let [below, above] = self.lights.get(video)?;
        Some(stand::opens(before, [below, above], scroll, height))
    }
}
