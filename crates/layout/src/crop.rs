//! Crops in px: what it costs to show a picture in a panel of any shape, the crop of one real panel, and the law of the light.

use std::{cell::RefCell, sync::LazyLock};

use crate::{
    look::{Area, Look},
    scale::{CUT, SLOPE},
    search::{
        Around, Best, Grid, Near, Panel, Place, RING_POINTS, STILL, Scratch, Shift, Start, price,
        ring, search,
    },
};

/// How many px words keep from any edge (D67).
const NEED: f64 = 10.5;

/// Which sides of a panel lean with the cut.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Leans {
    pub left: bool,
    pub right: bool,
}

impl Leans {
    pub(crate) const NONE: Self = Self {
        left: false,
        right: false,
    };

    fn key(self) -> usize {
        usize::from(self.left) + 2 * usize::from(self.right)
    }

    pub(crate) fn count(self) -> f64 {
        f64::from(u8::from(self.left) + u8::from(self.right))
    }

    fn panel<'a>(self, aspect: f64, shifts: &'a [Shift]) -> Panel<'a> {
        Panel {
            aspect,
            cut_left: self.left,
            cut_right: self.right,
            margin: price::MARGIN,
            dearer: 1.0,
            near: None,
            cover: None,
            shifts,
            strict: false,
        }
    }
}

// ---- once for each picture: what it costs to show it in a panel of any shape

const SHAPES: usize = 36;
const FIRST_SHAPE: f64 = 0.78;
const NEXT_SHAPE: f64 = 1.062;
/// Heights of panels in px. Words need more of a low one.
const HEIGHTS: [f64; 12] = [
    60.0, 70.0, 82.0, 96.0, 112.0, 132.0, 156.0, 186.0, 226.0, 290.0, 400.0, 600.0,
];

/// How many heights below the one that is asked for are worked out with it.
const LOWER: usize = 2;

/// What the shapes cost, worked out when somebody asks. A page asks for a third of them.
#[derive(Clone, Debug, Default)]
pub(crate) struct Prices(RefCell<[Option<Box<Table>>; 3]>);

/// For each shape, at each height.
type Table = [[Option<Price>; HEIGHTS.len()]; SHAPES];

#[derive(Clone, Copy, Debug)]
struct Price {
    cost: f32,
    /// The place on the grid that costs it.
    number: u32,
}

/// The logarithm of the step from one shape to the next.
static STEP: LazyLock<f64> = LazyLock::new(|| NEXT_SHAPE.ln());

thread_local! {
    static SCRATCH: RefCell<Scratch> = RefCell::default();
}

fn find(look: &Look, panel: &Panel, needs: &[f64], grid: Grid, start: Start, best: &mut [Best]) {
    SCRATCH.with_borrow_mut(|scratch| search(look, panel, needs, grid, start, scratch, best));
}

impl Prices {
    /// What this shape costs at this height.
    fn of(&self, look: &Look, sides: Leans, height: usize, shape: usize) -> f64 {
        let mut tables = self.0.borrow_mut();
        let table =
            tables[sides.key()].get_or_insert_with(|| Box::new([[None; HEIGHTS.len()]; SHAPES]));
        if let Some(price) = table[shape][height] {
            return f64::from(price.cost);
        }
        let aspect = FIRST_SHAPE * NEXT_SHAPE.powi(i32::try_from(shape).unwrap_or(0));
        let grid = Grid::Steps {
            zooms: 16,
            across: 18,
            down: 10,
        };
        // The best place for the next height is a good one for this height too, and so are those of the next shapes. And who
        // looks for this height finds the best places for all greater ones on the way, because words need less of those.
        let near = |prices: &[Option<Price>; HEIGHTS.len()]| prices[height];
        let starts: Vec<u32> = [
            table[shape][height..].iter().find_map(|price| *price),
            table[..shape].iter().rev().take(3).find_map(near),
            table[shape + 1..].iter().take(3).find_map(near),
        ]
        .iter()
        .flatten()
        .map(|price| price.number)
        .collect();
        let needs = HEIGHTS.map(|height| NEED / height);
        let panel = sides.panel(aspect, &STILL);
        let mut found = [Best::NONE; HEIGHTS.len()];
        // A page that asks for one height mostly asks for a lower one too.
        let low = height.saturating_sub(LOWER);
        let (needs, best) = (&needs[low..], &mut found[low..]);
        find(look, &panel, needs, grid, Start::At(&starts), best);
        if look.words.is_empty() {
            // Without words the height does not matter.
            found = [found[height]; HEIGHTS.len()];
        }
        for (price, best) in table[shape].iter_mut().zip(found) {
            if best.cost.is_finite() {
                *price = Some(Price {
                    cost: best.cost as f32,
                    number: best.number,
                });
            }
        }
        f64::from(found[height].cost as f32)
    }

    /// What a panel costs.
    pub fn price(&self, look: &Look, width: f64, height: f64, sides: Leans) -> f64 {
        between(width, height, |level, shape| {
            Some(self.of(look, sides, level, shape))
        })
        .unwrap_or(0.0)
    }

    /// The same when it can be said at once.
    pub fn known(&self, width: f64, height: f64, sides: Leans) -> Option<f64> {
        let tables = self.0.borrow();
        let table = tables[sides.key()].as_ref()?;
        between(width, height, |level, shape| {
            Some(f64::from(table[shape][level]?.cost))
        })
    }
}

/// Reads between two shapes. Where the price jumps, the worse one counts.
fn between(width: f64, height: f64, price: impl Fn(usize, usize) -> Option<f64>) -> Option<f64> {
    let level = HEIGHTS
        .iter()
        .skip(1)
        .take_while(|high| **high <= height)
        .count();
    let at = (width / height / FIRST_SHAPE).ln() / *STEP;
    let last = (SHAPES - 1) as f64;
    if at <= 0.0 {
        return Some(price(level, 0)? + 9.0 * -at);
    }
    if at >= last {
        return Some(price(level, SHAPES - 1)? + 9.0 * (at - last));
    }
    let (shape, part) = (at as usize, at.fract());
    let (low, high) = (price(level, shape)?, price(level, shape + 1)?);
    Some(if (low - high).abs() < 3.0 {
        low + (high - low) * part
    } else if part < 0.2 {
        low
    } else if part > 0.8 {
        high
    } else {
        low.max(high)
    })
}

// ---- the crop of one real panel, in px

/// Where the picture lies in a panel, and what is wrong with that.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Crop {
    pub place: Place,
    pub faults: Faults,
    /// The whole picture, smaller than its panel, with black around it.
    pub small: bool,
}

/// An independent look at a finished panel: what is cut, and what stands too near an edge.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Faults {
    pub faces: u32,
    pub words: u32,
    /// Whether words nearly touch an edge, and by how much.
    pub close: bool,
    pub least: f64,
    /// Who is in the picture, and how much of its words.
    pub people: u32,
    pub told: f64,
}

/// How finely to look.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Care {
    /// As the design guide does.
    Full,
    /// A few hundred places instead of ten thousand, for a page that is replaced soon.
    Quick,
}

/// What a crop is for.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Wish<'a> {
    pub near: Option<Near>,
    /// The panel is lit, and a margin would show. The light never shows less of a picture than the dark did.
    pub light: bool,
    pub reach: Option<(f64, f64)>,
    pub moves: Option<&'a [Shift]>,
}

pub(crate) fn crop(
    look: &Look,
    (width, height): (f64, f64),
    sides: Leans,
    wish: Wish,
    care: Care,
) -> Crop {
    let small = |place: Place| Place {
        width: place.width / height,
        left: place.left / height,
        top: place.top / height,
    };
    let shifts: Vec<Shift> = wish.moves.map_or(STILL.to_vec(), |moves| {
        let small = |shift: &Shift| Shift {
            left: shift.left / height,
            right: shift.right / height,
            weight: shift.weight,
        };
        moves.iter().map(small).collect()
    });
    let panel = Panel {
        margin: if wish.light { 9.0 } else { 1.0 } * price::MARGIN,
        dearer: if wish.light { 2.0 } else { 1.0 },
        near: wish.near.map(|near| Near {
            place: small(near.place),
            hold: near.hold,
        }),
        cover: wish.reach.map(|(from, to)| (from / height, to / height)),
        ..sides.panel(width / height, &shifts)
    };
    let best = find_crop(look, &panel, height, care);
    let in_px = |best: Best| {
        let place = Place {
            width: best.place.width * height,
            left: best.place.left * height,
            top: best.place.top * height,
        };
        Crop {
            place,
            faults: faults(look, width, height, sides, place),
            small: false,
        }
    };
    if wish.light || !cuts_a_word(look, &panel, height, best.place) {
        return in_px(best);
    }
    // A word in a waiting picture is whole or gone.
    let strict = Panel {
        strict: true,
        ..panel
    };
    let best = find_crop(look, &strict, height, care);
    if best.cost < price::NO_PERSON {
        return in_px(best);
    }
    let still = [Shift {
        left: 0.0,
        right: 0.0,
        weight: 1.0,
    }];
    let moves = wish.moves.unwrap_or(&still);
    let filled = |place: &Place| place.width * place.width / look.ratio / (width * height);
    // Clear of the cut in every light, or if that is too small, where it waits first.
    let clear = whole_in(look, (width, height), sides, moves);
    let place = if filled(&clear) > 1.0 - SPARE {
        clear
    } else {
        whole_in(look, (width, height), sides, &moves[..1])
    };
    if best.cost < price::HALF_WORD && 1.0 - filled(&place) > SPARE {
        return in_px(best);
    }
    Crop {
        place,
        faults: faults(look, width, height, sides, place),
        small: true,
    }
}

/// Where a small picture would leave more of its panel empty than this, a crop without the main person is better.
const SPARE: f64 = 0.45;

/// The best place in a panel, in panel heights: first on a grid, and then with three closer looks around the best one.
fn find_crop(look: &Look, panel: &Panel, height: f64, care: Care) -> Best {
    let needs = [NEED / height];
    let mut best = [Best::NONE];
    let fines: &[f64] = match care {
        Care::Full => {
            let steps = Grid::Steps {
                zooms: 24,
                across: 24,
                down: 14,
            };
            let start = [look.last.get()];
            find(look, panel, &needs, steps, Start::At(&start), &mut best);
            look.last.set(best[0].number);
            &[1.0, 0.3, 0.09]
        }
        Care::Quick => {
            let steps = Grid::Steps {
                zooms: 8,
                across: 8,
                down: 4,
            };
            find(look, panel, &needs, steps, Start::At(&[]), &mut best);
            &[1.0]
        }
    };
    for fine in fines {
        let around = Grid::Around(Around {
            place: best[0].place,
            zoom: 0.05 * fine,
            across: 0.08 * fine,
            down: 0.08 * fine,
        });
        let start = Start::From(best[0]);
        find(look, panel, &needs, around, start, &mut best);
    }
    let [best] = best;
    best
}

/// Whether a word that can be read is cut in the middle, where the panel waits first. In panel heights.
fn cuts_a_word(look: &Look, panel: &Panel, height: f64, place: Place) -> bool {
    let Some(shift) = panel.shifts.first() else {
        return false;
    };
    let lean = |leans: bool, y: f64| if leans { CUT * (y - 0.5) } else { 0.0 };
    let left = |y: f64| lean(panel.cut_left, y) + shift.left;
    let right = |y: f64| panel.aspect + lean(panel.cut_right, y) + shift.right;
    let high = place.width / look.ratio;
    look.words.iter().any(|word| {
        let (start, end) = (
            place.left + word.left * place.width,
            place.left + word.right * place.width,
        );
        let (top, bottom) = (place.top + word.top * high, place.top + word.bottom * high);
        let (from, to) = (top.max(0.0), bottom.min(1.0));
        let (lefts, rights) = ((left(from), left(to)), (right(from), right(to)));
        let in_sight = bottom > 0.0
            && top < 1.0
            && end > lefts.0.min(lefts.1)
            && start < rights.0.max(rights.1);
        let inside = top
            .min(1.0 - bottom)
            .min(start - lefts.0.max(lefts.1))
            .min(rights.0.min(rights.1) - end);
        (bottom - top) * height >= 6.0 && in_sight && inside < -0.004
    })
}

/// The whole picture, as large as it can be without coming under a side in any of these places. It stands on its title, away
/// from the cut.
fn whole_in(look: &Look, (width, height): (f64, f64), sides: Leans, moves: &[Shift]) -> Place {
    let lean = |leans: bool| if leans { SLOPE * height / 2.0 } else { 0.0 };
    let from = moves.iter().map(|by| by.left).fold(0.0, f64::max) + lean(sides.left);
    let to = width + moves.iter().map(|by| by.right).fold(0.0, f64::min) - lean(sides.right);
    let whole = (to - from).min(height * look.ratio);
    Place {
        width: whole,
        left: if sides.left { to - whole } else { from },
        top: height - whole / look.ratio,
    }
}

/// A lit picture in the slot that it takes.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Lit {
    pub width: f64,
    pub height: f64,
    pub crop: Crop,
    /// The whole picture stands inside the slot, with dark beside it.
    pub inside: bool,
}

/// What the waiting picture shows, for the light to move from.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Was {
    pub place: Place,
    pub people: u32,
}

/// A lit picture that would lose somebody, or more than a third of its words, is shown whole and a little smaller, as its
/// maker made it. See `missing`: a third of the words is 8 / 3.
const LOSS: f64 = 2.7;

/// The law of the light: a lit picture cuts no face and none of its own words. `slots` are those that it may take, the best
/// first. The first one that keeps the law and shows everybody and every word is taken; else the one that leaves out the
/// least.
pub(crate) fn lawful(look: &Look, slots: &[(f64, f64)], sides: Leans, was: Was, care: Care) -> Lit {
    let people = u32::try_from(look.faces.len()).unwrap_or(0).max(was.people);
    let missing = |Faults {
                       faces,
                       words,
                       close,
                       least,
                       people: there,
                       told,
                   }: Faults| {
        // Words that nearly touch an edge are as bad as words left out.
        100.0 * f64::from(faces + words)
            + 10.0 * f64::from(people.saturating_sub(there))
            + if look.words.is_empty() {
                0.0
            } else {
                8.0 * (1.0 - told).max(0.0)
            }
            + if close {
                0.9 * (9.5 - least).max(0.0)
            } else {
                0.0
            }
    };
    let wish = Wish {
        near: Some(Near {
            place: was.place,
            hold: 0.12,
        }),
        light: true,
        reach: None,
        moves: None,
    };
    let searched = |size: (f64, f64)| crop(look, size, sides, wish, care);
    let mut best: Option<(Lit, f64)> = None;
    // Takes the crop when it is the best one so far. True when it keeps the law.
    let mut offer = |(width, height): (f64, f64), crop: Crop| {
        let lost = missing(crop.faults);
        if best.is_none_or(|(_, least)| lost < least - 0.5) {
            let lit = Lit {
                width,
                height,
                crop,
                inside: false,
            };
            best = Some((lit, lost));
        }
        lost < 0.5
    };
    let as_large = |(width, height): (f64, f64)| full(look, width, height, sides);
    let kept = match care {
        Care::Full => slots.iter().any(|size| {
            let first = std::iter::once_with(|| searched(*size));
            first.chain(as_large(*size)).any(|crop| offer(*size, crop))
        }),
        // As much of the picture as fits needs no search. So only one is made, and only when none of those keeps the law.
        Care::Quick => {
            slots
                .iter()
                .any(|size| as_large(*size).any(|crop| offer(*size, crop)))
                || offer(slots[0], searched(slots[0]))
        }
    };
    if let (true, Some((lit, _))) = (kept, best) {
        return lit;
    }
    let (width, height) = whole_in_a_slot(look, slots, sides);
    let crop = inside(look, width, height, sides);
    let whole = Lit {
        width,
        height,
        crop,
        inside: true,
    };
    let Some((lit, lost)) = best else {
        return whole;
    };
    let keeps = crop.faults.faces + crop.faults.words == 0 && missing(crop.faults) < lost - 0.5;
    if lost >= LOSS && keeps { whole } else { lit }
}

/// The slot of a lit picture that is shown whole: as wide as the first one, and never higher than the highest.
pub(crate) fn whole_in_a_slot(look: &Look, slots: &[(f64, f64)], sides: Leans) -> (f64, f64) {
    let (width, low) = slots[0];
    let lean = sides.count() * SLOPE * low / 2.0;
    let tallest = slots.iter().map(|slot| slot.1).fold(0.0, f64::max);
    (width, low.max(((width - lean) / look.ratio).min(tallest)))
}

/// As much of the picture as the slot can hold: it touches the slot on two sides, and lies in the middle, left or right in it.
fn full(look: &Look, width: f64, height: f64, sides: Leans) -> impl Iterator<Item = Crop> {
    let lean = SLOPE * height / 2.0;
    let start = if sides.left { -lean } else { 0.0 };
    let wide = width + sides.count() * lean;
    let whole = wide.max(height * look.ratio);
    let high = whole / look.ratio;
    [0.5, 0.0, 1.0].into_iter().map(move |part| {
        let place = Place {
            width: whole,
            left: start - (whole - wide) * part,
            top: -(high - height) * part,
        };
        Crop {
            place,
            faults: faults(look, width, height, sides, place),
            small: false,
        }
    })
}

/// The last way: the whole picture, made so small that the leaning side only touches its corner. It starts level with its
/// row. Beside it stands the dark of the cut.
fn inside(look: &Look, width: f64, height: f64, sides: Leans) -> Crop {
    let lean = SLOPE * height / 2.0;
    let whole = (width - sides.count() * lean).min(height * look.ratio);
    let left = match sides {
        Leans {
            left: true,
            right: true,
        } => lean,
        Leans {
            left: true,
            right: false,
        } => lean + (width - lean - whole),
        _ => 0.0,
    };
    let place = Place {
        width: whole,
        left,
        top: 0.0,
    };
    Crop {
        place,
        faults: faults(look, width, height, sides, place),
        small: false,
    }
}

pub(crate) fn faults(look: &Look, width: f64, height: f64, sides: Leans, place: Place) -> Faults {
    let mut faults = word_faults(look, width, height, sides, place);
    let high = place.width / look.ratio;
    let edge = |leans: bool, y: f64| if leans { CUT * (y - height / 2.0) } else { 0.0 };
    let ring = ring();
    for (k, face) in look.faces.iter().enumerate() {
        let outside = |n: &usize| {
            let x = place.left + (face.left + face.width() * ring.x[*n]) * place.width;
            let y = place.top + (face.top + face.height() * ring.y[*n]) * high;
            let (left, right) = (edge(sides.left, y), width + edge(sides.right, y));
            y.min(height - y).min(x - left).min(right - x) < -1.5
        };
        let out = (0..RING_POINTS).filter(outside).count();
        faults.people += u32::from(out < 4);
        faults.faces += u32::from(out > 0 && !(k > 0 && out == RING_POINTS));
    }
    faults
}

/// The same for words alone.
pub(crate) fn word_faults(
    look: &Look,
    width: f64,
    height: f64,
    sides: Leans,
    place: Place,
) -> Faults {
    let high = place.width / look.ratio;
    let left = |y: f64| {
        if sides.left {
            CUT * (y - height / 2.0)
        } else {
            0.0
        }
    };
    let right = |y: f64| {
        width
            + if sides.right {
                CUT * (y - height / 2.0)
            } else {
                0.0
            }
    };
    let at = |area: &Area| Area {
        left: place.left + area.left * place.width,
        top: place.top + area.top * high,
        right: place.left + area.right * place.width,
        bottom: place.top + area.bottom * high,
    };
    // Where the picture itself ends, its words may touch the edge.
    let ends = (
        place.top > -0.5,
        place.top + high < height + 0.5,
        !sides.left && place.left > -0.5,
        !sides.right && place.left + place.width < width + 0.5,
    );
    let mut faults = Faults {
        faces: 0,
        words: 0,
        close: false,
        least: 99.0,
        people: 0,
        told: 0.0,
    };
    for (part, word) in look.words.iter().map(|word| (word, at(word))) {
        if word.height() < 6.0 {
            continue;
        }
        let (from, to) = (word.top.max(0.0), word.bottom.min(height));
        let (lefts, rights) = ((left(from), left(to)), (right(from), right(to)));
        let gone = word.bottom <= 0.5
            || word.top >= height - 0.5
            || word.right <= lefts.0.min(lefts.1) + 0.5
            || word.left >= rights.0.max(rights.1) - 0.5;
        if gone {
            continue;
        }
        let unless = |ends: bool, room: f64| if ends { height } else { room };
        let gap = unless(ends.0, word.top)
            .min(unless(ends.1, height - word.bottom))
            .min(unless(ends.2, word.left - lefts.0.max(lefts.1)))
            .min(unless(ends.3, rights.0.min(rights.1) - word.right));
        if gap >= -1.0 {
            faults.told += part.width() * part.height() / look.mass;
            if gap < 9.5 {
                faults.close = true;
                faults.least = faults.least.min(gap);
            }
        } else {
            faults.words += 1;
        }
    }
    faults
}
