//! What a waiting picture keeps while the light goes from video to video: its crop, and how its title breaks.

use crate::{
    crop::{Care, Sides, Wish, crop},
    draft::{Draft, Panel},
    light::Aim,
    look::Look,
    scale::SLOPE,
    search::{Place, Shift},
    slide::slid,
    stand::{Caption, Pictured, Shown},
    titles::{Title, set},
};

pub(crate) const WIDE: f64 = 16.0 / 9.0;

/// The crop that a waiting picture keeps. `x` is where the picture lies on the page.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Held {
    pub place: Place,
    pub people: u32,
    pub x: f64,
}

impl Held {
    /// Not looked at yet.
    pub const NONE: Self = Self {
        place: Place {
            width: 0.0,
            left: 0.0,
            top: 0.0,
        },
        people: 0,
        x: 0.0,
    };
}

/// A picture exactly as it was published, without the margin that small panels need. A panel of another shape cuts it.
pub(crate) fn published(look: &Look, width: f64, height: f64, care: Care) -> (Place, u32) {
    if (width / height - look.whole).abs() < 0.02 {
        let wide = width / look.own.width();
        let place = Place {
            width: wide,
            left: -look.own.left * wide,
            top: -look.own.top * wide / look.ratio,
        };
        return (place, u32::try_from(look.faces.len()).unwrap_or(0));
    }
    let wish = Wish {
        near: None,
        light: true,
        reach: None,
        moves: None,
    };
    let crop = crop(look, (width, height), Sides::NONE, wish, care);
    (crop.place, crop.faults.people)
}

impl Draft<'_> {
    /// How the title of every video breaks as he sees it first.
    pub fn set_titles(&mut self) -> Vec<Title> {
        if self.long {
            self.caps = self.line_counts(&self.least_room());
        }
        self.title_room = self.room_at_rest();
        let title = |i: usize| {
            let lines = self.caps[self.row_of(i)];
            set(
                &self.videos[i].short,
                self.scale.title.size,
                self.title_room[i],
                lines,
            )
        };
        (0..self.videos.len()).map(title).collect()
    }

    /// The crops of the waiting pictures of a row. The cut will pass over them, so a picture reaches as far as the cut ever
    /// goes, and faces and words stand inside the part that always stays in sight. `way`: how far the cut goes left and right
    /// of where it is when he comes.
    pub fn hold_row(&self, r: usize, way: (f64, f64)) -> Vec<Held> {
        let mut held = Vec::with_capacity(self.rows[r].n);
        let rest = self.tops(0, self.extra_of(0))[r];
        self.row_panels(r, rest, self.lines.heights[r], 0.0, |panel| {
            held.push(if self.alone && r == 0 {
                // The first video that stands alone is whole.
                let look = self.videos[0].look;
                let (place, people) = published(look, panel.width, panel.height, self.care);
                Held {
                    place,
                    people,
                    x: place.left,
                }
            } else {
                self.waits(&panel, way)
            });
        });
        held
    }

    fn waits(&self, panel: &Panel, (low, high): (f64, f64)) -> Held {
        let (scale, sides) = (self.scale, panel.sides);
        let still = |weight: f64| Shift {
            left: 0.0,
            right: 0.0,
            weight,
        };
        let mut moves = Vec::with_capacity(4);
        // Beside the first video of a wide page, which is in the light when he comes.
        let beside_first = !self.tall && panel.row == 0 && panel.video > 0;
        if beside_first && self.half_of(panel.video) == self.half_of(0) {
            let height = panel.height + self.captions()[0] + scale.grow;
            let aim = Aim {
                video: 0,
                y: 0.0,
                width: height * WIDE,
                height,
            };
            let all = self.beside(aim, 0.0, 0.0);
            let near = all
                .iter()
                .find(|near| near.video == panel.video)
                .unwrap_or(panel);
            moves.push(Shift {
                left: near.x - panel.x,
                right: near.x + near.width - panel.x - panel.width,
                weight: 1.0,
            });
            moves.push(still(0.5));
        } else {
            moves.push(still(1.0));
        }
        if panel.is_cut() {
            moves.extend([low, high].map(|by| Shift {
                left: if sides.left { by } else { 0.0 },
                right: if sides.right { by } else { 0.0 },
                weight: 0.3,
            }));
        }
        let lean = SLOPE * panel.height / 2.0;
        // The cut is half its width away from a panel, so the panel's own side moves as far as the cut does.
        let reach = (
            if sides.left { low - lean } else { 0.0 },
            if sides.right {
                panel.width + high + lean
            } else {
                panel.width
            },
        );
        let wish = Wish {
            near: None,
            light: false,
            reach: Some(reach),
            moves: Some(&moves),
        };
        let look = self.videos[panel.video].look;
        let crop = crop(look, (panel.width, panel.height), sides, wish, self.care);
        let place = if self.tall {
            slid(look, panel, crop.place, Some(reach))
        } else {
            crop.place
        };
        Held {
            place,
            people: crop.faults.people,
            x: panel.x + place.left,
        }
    }
}

/// What every state of a page shares.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Waiting<'a> {
    pub draft: &'a Draft<'a>,
    pub titles: &'a [Title],
    pub held: &'a [Held],
}

impl Waiting<'_> {
    /// A picture that is not in the light, and its title. `slides`: the light may have narrowed it, so it looks for its face.
    pub fn shown(&self, panel: &Panel, give: f64, slides: bool) -> Shown {
        let (draft, i) = (self.draft, panel.video);
        let (held, look) = (&self.held[i], draft.videos[i].look);
        let place = Place {
            left: held.x - panel.x,
            ..held.place
        };
        let place = if slides {
            slid(look, panel, place, None)
        } else {
            place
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
        let video = &draft.videos[i];
        Shown {
            row: panel.row,
            x: panel.x,
            y: panel.y,
            width: panel.width,
            height: panel.height,
            cut_left: panel.sides.left,
            cut_right: panel.sides.right,
            lit: false,
            picture: Pictured::of(place, false),
            title: Caption {
                x: start,
                y: panel.y + panel.height,
                title,
                under: video
                    .under
                    .map(|says| says.within(draft.scale.title.size, wide)),
            },
        }
    }
}
