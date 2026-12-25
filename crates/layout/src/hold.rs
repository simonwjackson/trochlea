//! What a waiting picture keeps while the light goes from video to video: its crop, and how its title breaks.

use crate::{
    crop::{Care, Crop, Leans, Wish, crop},
    draft::{Draft, Panel},
    light::Aim,
    look::{Look, Picture},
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
    /// The whole picture, smaller than its panel, with black around it. It never slides.
    pub small: bool,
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
        small: false,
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
    let crop = crop(look, (width, height), Leans::NONE, wish, care);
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
                    small: false,
                }
            } else {
                self.waits(&panel, way)
            });
        });
        held
    }

    fn waits(&self, panel: &Panel, (low, high): (f64, f64)) -> Held {
        let scale = self.scale;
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
        let look = self.videos[panel.video].look;
        let crop = waiting(look, panel, moves, (low, high), self.tall, self.care);
        Held {
            place: crop.place,
            people: crop.faults.people,
            x: panel.x + crop.place.left,
            small: crop.small,
        }
    }
}

/// The crop of a waiting picture. `moves`: where its sides stand without the cut, and `way`: how far the cut goes left and
/// right. `slides`: at the end it looks for its face.
fn waiting(
    look: &Look,
    panel: &Panel,
    mut moves: Vec<Shift>,
    (low, high): (f64, f64),
    slides: bool,
    care: Care,
) -> Crop {
    let sides = panel.sides;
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
    let crop = crop(look, (panel.width, panel.height), sides, wish, care);
    if !slides || crop.small {
        return crop;
    }
    Crop {
        place: slid(look, panel, crop.place, Some(reach)),
        ..crop
    }
}

const fn still(weight: f64) -> Shift {
    Shift {
        left: 0.0,
        right: 0.0,
        weight,
    }
}

/// The crop of one panel that has nothing around it, such as the picture beside a list of words. `size` is its width at half
/// its height, and its height.
///
/// It is the search of the page. A lit panel over the full width and a waiting one that does not touch the cut get exactly
/// what they would get there. A waiting panel at the cut gets what it would get if the cut never moved: on a page the cut
/// goes over it, and then its picture may lie a little differently.
///
/// It takes about half a millisecond.
#[must_use]
pub fn crop_of(picture: &Picture, size: (f64, f64), leans: Leans, lit: bool) -> Pictured {
    let (look, (width, height)) = (Look::of(picture), size);
    if !lit {
        let panel = Panel {
            width,
            height,
            sides: leans,
            ..Panel::NONE
        };
        let crop = waiting(
            &look,
            &panel,
            vec![still(1.0)],
            (0.0, 0.0),
            true,
            Care::Full,
        );
        return Pictured::of(crop.place, crop.small);
    }
    let place = if leans == Leans::NONE {
        published(&look, width, height, Care::Full).0
    } else {
        let wish = Wish {
            near: None,
            light: true,
            reach: None,
            moves: None,
        };
        crop(&look, size, leans, wish, Care::Full).place
    };
    Pictured::of(place, false)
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
        let place = if slides && !held.small {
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
            picture: Pictured::of(place, held.small),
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
