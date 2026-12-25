//! The pages of endless mode as one: where everything is with the light on one video, and how far the page rolls when the
//! light moves. Pure.

use std::sync::Arc;

use crate::{
    ground::{Lies, Shape},
    layout::{CAP, CUT, Cut, Page, Scale, Shown, Side, Stand, reach, room},
    pieces::Rect,
    stage::{At, Still},
};

/// Between two pages, so that the cut of one ends clearly before the next one begins.
const APART: f64 = 34.0;
/// Room for the line at the end of the last page.
const OVER: f64 = 74.0;
/// What stays clear between the words in the light and the edge of what he sees.
const CLEAR: f64 = 14.0;

/// All pages with the light on one video.
#[derive(Clone, Debug)]
pub(super) struct Sight {
    pub still: Still,
    pub side: Side,
    /// Which page has the light, which of its videos, and how far it is from the top of the first page.
    pub page: usize,
    pub video: usize,
    pub by: f64,
    /// The titles of all videos, as they stand now.
    pub titles: Vec<Shown>,
    pub length: f64,
    /// The top of the capitals of the line under the last page.
    pub last: f64,
}

/// How he sees the page.
#[derive(Clone, Copy, Debug)]
pub(super) struct Rolled {
    pub by: f64,
    /// The height of what he sees.
    pub height: f64,
}

fn at(shown: &Shown, by: f64) -> At {
    let picture = shown.picture;
    At {
        rect: Rect {
            x: shown.x,
            y: shown.y + by,
            width: shown.width,
            height: shown.height,
        },
        leans: (shown.cut_left, shown.cut_right),
        lies: Lies {
            left: shown.x + picture.left,
            top: shown.y + picture.top + by,
            width: picture.width,
        },
    }
}

fn piece(cut: &Cut, by: f64) -> Shape {
    Shape {
        top: cut.top + by,
        end: cut.end + by,
        left: (cut.x_top, cut.x_end),
        right: (cut.x_top, cut.x_end),
    }
}

/// From the lower edge of a picture to the capitals of its title.
fn above(scale: &Scale) -> f64 {
    let size = scale.title.size;
    // As in `slot` of the layout: tall letters, and a screen that puts them on whole pixels.
    0.085f64.mul_add(size, room(size)) + 0.75
}

/// Which page a video is on, and which of its videos it is.
pub(super) fn place_of(pages: &[Arc<Page>], video: usize) -> (usize, usize) {
    let mut left = video;
    for (i, page) in pages.iter().enumerate() {
        let count = page.rest().panels.len();
        if left < count {
            return (i, left);
        }
        left -= count;
    }
    (0, 0)
}

impl Sight {
    /// `last`: whether a line stands under the last page. Nothing when there is no page.
    pub fn of(pages: &[Arc<Page>], lit: usize, side: Side, last: bool) -> Option<Self> {
        let (lit_page, video) = place_of(pages, lit);
        let scale = pages.first()?.scale;
        let tall = pages[lit_page].is_tall();
        let stand = pages[lit_page].lit(video, side)?;
        let mut still = Still {
            lit,
            tall,
            panels: Vec::new(),
            tops: Vec::new(),
            place: None,
            names: Vec::new(),
            cuts: Vec::new(),
            bead: None,
            reach: reach(&scale),
            shade: 1.0 - 0.11 * scale.step,
        };
        let (mut y, mut by, mut titles) = (0.0, 0.0, Vec::new());
        for (i, page) in pages.iter().enumerate() {
            if i > 0 {
                y += APART;
            }
            let (rows, panels) = if i == lit_page {
                by = y;
                still.place = stand.place.as_ref().map(|place| at(place, y));
                still.bead = stand.light.map(|(from, to)| (from + y, to + y));
                still
                    .cuts
                    .push(stand.cut.iter().map(|cut| piece(cut, y)).collect());
                (&stand.rows, &stand.panels)
            } else {
                let asleep = page.asleep();
                still.cuts.push(asleep_cut(page, y));
                (&asleep.rows, &asleep.panels)
            };
            for shown in panels {
                still.panels.push(at(shown, y));
                still.tops.push(rows[shown.row] + y);
                still
                    .names
                    .push((shown.title.x, shown.title.y + above(&scale) + y));
                titles.push(shown.clone());
            }
            y += if i == lit_page {
                stand.length
            } else {
                page.asleep().length
            };
        }
        Some(Self {
            still,
            side: stand.side,
            page: lit_page,
            video,
            by,
            titles,
            last: y + APART,
            length: y + if last { OVER } else { 0.0 },
        })
    }

    pub fn stand<'a>(&self, pages: &'a [Arc<Page>]) -> Option<&'a Stand> {
        pages.get(self.page)?.lit(self.video, self.side)
    }

    /// Where a finger lands: the picture first, and then the title under it.
    pub fn hit(&self, scale: &Scale, x: f64, y: f64) -> Option<usize> {
        let panels = &self.still.panels;
        let shape = |at: &At| {
            let Rect { y, height, .. } = at.rect;
            Shape::panel(at.rect.x, y, at.rect.width, height, at.leans)
        };
        // The lit picture lies over the others.
        let mut order = std::iter::once(self.still.lit).chain(0..panels.len());
        let picture = order.find(|i| shape(&panels[*i]).holds(x, y));
        picture.or_else(|| {
            let need = room(scale.title.size);
            (0..panels.len()).find(|i| {
                let ((left, top), title) = (self.still.names[*i], &self.titles[*i].title.title);
                let widths = title
                    .lines
                    .iter()
                    .map(|line| crate::layout::measure(line, scale.title.size, title.font));
                let width = widths.fold(0.0, f64::max);
                let more = title.lines.len().saturating_sub(1) as f64;
                let height = CAP.mul_add(scale.title.size, more * scale.title.lead);
                *i != self.still.lit
                    && (left - need..=left + width + need).contains(&x)
                    && (top - need..=top + height + need).contains(&y)
            })
        })
    }

    /// The video over or under the one in the light: the nearest one of the next row.
    pub fn next_row(&self, down: bool) -> Option<usize> {
        let still = &self.still;
        let middle = |i: usize| still.panels[i].rect.x + still.panels[i].rect.width / 2.0;
        let top = still.tops[still.lit];
        let far = |i: usize| (still.tops[i] - top).abs();
        let there = |i: &usize| {
            let away = still.tops[*i] - top;
            if down { away > 0.5 } else { away < -0.5 }
        };
        let near = (0..still.panels.len())
            .filter(there)
            .map(far)
            .fold(f64::INFINITY, f64::min);
        (0..still.panels.len())
            .filter(|i| there(i) && far(*i) < near + 0.5)
            .min_by(|a, b| {
                let away = |i: usize| (middle(i) - middle(still.lit)).abs();
                away(*a).total_cmp(&away(*b))
            })
    }

    /// All that belongs to the light: its picture, its words and Play.
    fn reach(&self, pages: &[Arc<Page>]) -> (f64, f64) {
        let rect = self.still.panels[self.still.lit].rect;
        let (mut top, mut end) = (rect.y, rect.y + rect.height);
        if let Some(stand) = self.stand(pages) {
            let words = &stand.words;
            let refuse = words
                .refuse
                .as_ref()
                .map_or(0.0, |quiet| quiet.middle + 8.0);
            top = top.min(stand.zone.0 + self.by);
            end = end.max(words.plate.y + words.plate.height + self.by);
            end = end.max(refuse + self.by);
        }
        (top, end + CLEAR)
    }
}

/// Where a page without light stands alone, every row has its own piece of the cut once it gets the light. So it is cut into
/// the same pieces here, and each of them can move to its place.
fn asleep_cut(page: &Page, by: f64) -> Vec<Shape> {
    let asleep = page.asleep();
    let whole = asleep.cut.iter();
    if !page.is_tall() {
        return whole.map(|cut| piece(cut, by)).collect();
    }
    let mut pieces = Vec::with_capacity(asleep.rows.len());
    for whole in whole {
        let x = |y: f64| CUT.mul_add(y - whole.top, whole.x_top);
        let tops = asleep.rows.iter().skip(1).copied();
        let ends = asleep.rows.iter().skip(2).copied().chain([asleep.length]);
        for (top, end) in tops.zip(ends) {
            let cut = Cut {
                top,
                end,
                x_top: x(top),
                x_end: x(end),
            };
            pieces.push(piece(&cut, by));
        }
    }
    pieces
}

/// The light goes to another video. On which side its words stand, and how far the page is rolled then.
pub(super) fn opens(
    pages: &[Arc<Page>],
    before: &Sight,
    lit: usize,
    last: bool,
    rolled: Rolled,
) -> Option<(Sight, f64)> {
    let (page, video) = place_of(pages, lit);
    let (tall, stand) = (pages.get(page)?.is_tall(), before.stand(pages)?);
    // The layout knows best, but it only knows pages that stand alone.
    if pages.len() == 1 {
        let opening = pages[0].opens(stand, video, rolled.by, rolled.height)?;
        let sight = Sight::of(pages, lit, opening.side, last)?;
        let to = if tall {
            opening.scroll
        } else {
            into_sight(&sight, pages, opening.scroll, rolled.height)
        };
        return Some((sight, to));
    }
    let away = before.still.tops[lit] - before.still.tops[before.still.lit];
    let side = if away.abs() < 0.5 {
        before.side
    } else if away > 0.0 {
        Side::Below
    } else {
        Side::Above
    };
    let sight = Sight::of(pages, lit, side, last)?;
    // The row that he tapped stays under his finger.
    let stays = rolled.by + sight.still.tops[lit] - before.still.tops[lit];
    let to = into_sight(&sight, pages, stays, rolled.height);
    Some((sight, to))
}

/// The page rolls as little as it must until the picture in the light, its words and Play are in sight, and never past its own
/// end. When all of it together is higher than the window, he sees Play and "Not for me", and not the top of the picture.
pub(super) fn into_sight(sight: &Sight, pages: &[Arc<Page>], from: f64, height: f64) -> f64 {
    let (top, end) = sight.reach(pages);
    let end = end.min(sight.length.max(from + height));
    let to = if top < from {
        top
    } else {
        from.max(end - height)
    };
    to.max(0.0)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::layout::{Area, Day, Picture, Shape as Video, State, Window};

    fn video(number: usize) -> Video {
        let titles = [
            "How to Draw a Mountain You've Never Seen",
            "Why Do Medieval Babies Look So Old?",
            "How Pie Town Got Its Name",
            "Not Every Bee Makes Honey",
        ];
        Video {
            title: titles[number % 4].to_owned(),
            who: "Ask the Signpost".to_owned(),
            why: "Because you follow it".to_owned(),
            act: "8:33".to_owned(),
            refuse: Some("Not for me".to_owned()),
            state: State::Plain,
            picture: Picture {
                size: (1280, 720),
                faces: Vec::new(),
                words: Vec::new(),
                middle: (0.5, 0.5),
                own: Area {
                    left: 0.0,
                    top: 0.0,
                    right: 1.0,
                    bottom: 1.0,
                },
                matters: Vec::new(),
            },
        }
    }

    fn pages(window: Window, counts: &[usize]) -> Vec<Arc<Page>> {
        let page = |count: &usize| {
            let day = Day::new((0..*count).map(video).collect());
            Arc::new(day.page(&window).unwrap())
        };
        counts.iter().map(page).collect()
    }

    const PHONE: Window = Window::new(486.0, 1075.0);
    const DESKTOP: Window = Window::new(1280.0, 800.0);

    /// Taps every video of a page, and looks where it is afterwards.
    fn every_light(window: Window, counts: &[usize], check: impl Fn(&Sight, &Sight, Rolled, f64)) {
        let pages = pages(window, counts);
        let height = window.height - 48.0;
        let all: usize = counts.iter().sum();
        let mut before = Sight::of(&pages, 0, Side::Below, true).unwrap();
        let mut by = 0.0;
        for lit in (0..all).chain((0..all).rev().step_by(5)) {
            if lit == before.still.lit {
                continue;
            }
            // He rolls to it before he taps it.
            let rect = before.still.panels[lit].rect;
            by = f64::clamp(by, rect.y + rect.height - height, rect.y).max(0.0);
            let rolled = Rolled { by, height };
            let (sight, to) = opens(&pages, &before, lit, true, rolled).unwrap();
            check(&before, &sight, rolled, to);
            (before, by) = (sight, to);
        }
    }

    #[test]
    fn whatever_he_taps_is_in_sight_afterwards() {
        for (window, counts) in [
            (PHONE, &[12][..]),
            (PHONE, &[12, 12, 5]),
            (DESKTOP, &[12]),
            (DESKTOP, &[12, 12, 5]),
        ] {
            every_light(window, counts, |_, sight, rolled, to| {
                let rect = sight.still.panels[sight.still.lit].rect;
                assert!(
                    rect.y >= to - 0.5 && rect.y + rect.height <= to + rolled.height + 0.5,
                    "{window:?} {counts:?}: {} stands at {rect:?}, seen from {to}",
                    sight.still.lit
                );
            });
        }
    }

    #[test]
    fn the_page_never_rolls_past_its_end_to_show_the_light() {
        // A low window: the last row is near the end, and its words need the clear room above the tools.
        for window in [DESKTOP, Window::new(995.0, 450.0)] {
            every_light(window, &[12], |before, sight, rolled, to| {
                let lit = sight.still.lit;
                // His row may have to stay beyond the end. Nothing else takes the page there.
                let row = rolled.by + sight.still.tops[lit] - before.still.tops[lit];
                let end = (sight.length - rolled.height).max(row).max(0.0);
                assert!(
                    to <= end + 0.5,
                    "{window:?}: light {lit} rolls to {to}, and the end is {end}"
                );
            });
        }
    }

    #[test]
    fn the_pages_of_endless_mode_stand_apart_and_only_one_has_the_light() {
        for window in [PHONE, DESKTOP] {
            let pages = pages(window, &[12, 12]);
            let first = Sight::of(&pages, 3, Side::Below, true).unwrap();
            let second = Sight::of(&pages, 15, Side::Below, true).unwrap();
            assert_eq!((first.page, first.by), (0, 0.0));
            assert_eq!((second.page, second.video), (1, 3));
            let stand = pages[0].lit(3, Side::Below).unwrap();
            // The second page begins 34 px under the first one, wherever the light is.
            assert!((first.still.panels[12].rect.y - stand.length - APART).abs() < 1e-9);
            assert!((second.by - pages[0].asleep().length - APART).abs() < 1e-9);
            // So the pieces of the cut can move from one state to the other.
            let pieces =
                |sight: &Sight| -> Vec<_> { sight.still.cuts.iter().map(Vec::len).collect() };
            assert_eq!(pieces(&first), pieces(&second), "{window:?}");
        }
    }

    #[test]
    fn arrows_go_to_the_nearest_video_of_the_next_row() {
        let pages = pages(DESKTOP, &[12]);
        let mut sight = Sight::of(&pages, 0, Side::Below, false).unwrap();
        let mut rows = vec![sight.still.tops[0]];
        while let Some(next) = sight.next_row(true) {
            sight = Sight::of(&pages, next, Side::Below, false).unwrap();
            rows.push(sight.still.tops[next]);
            assert!(rows.len() <= 12, "it goes round and round");
        }
        assert!(rows.len() > 1 && rows.is_sorted());
        assert!(sight.next_row(false).is_some());
    }

    #[test]
    fn a_finger_finds_a_picture_and_its_title() {
        for window in [PHONE, DESKTOP] {
            let pages = pages(window, &[12]);
            let scale = pages[0].scale;
            let sight = Sight::of(&pages, 0, Side::Below, false).unwrap();
            for i in 0..12 {
                let rect = sight.still.panels[i].rect;
                let middle = (rect.x + rect.width / 2.0, rect.y + rect.height / 2.0);
                assert_eq!(sight.hit(&scale, middle.0, middle.1), Some(i));
                let (x, y) = sight.still.names[i];
                if i > 0 {
                    assert_eq!(sight.hit(&scale, x + 4.0, y + 4.0), Some(i), "{window:?}");
                }
            }
        }
    }
}
