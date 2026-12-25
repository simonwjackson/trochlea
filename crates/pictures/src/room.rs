//! Room: black bars go, and words that stand too near the edge of their picture get space around them.

use crate::{
    area::Area,
    filter::{mean, soft, soft_to_the_end},
    photo::{Photo, Plane, byte},
};

/// Words stand this far inside, from the sides and from above and below.
const ASIDE: f64 = 0.11;
const ABOVE: f64 = 0.10;
/// A picture is continued by at most this much on a side.
const MOST: f64 = 0.11;
/// And only past an edge that is calm: no place in it is further than this from a soft gradient, in levels of 255 ...
const STEADY: f32 = 10.0;
/// ... and it has no frame: a line beside the edge, a step of so many levels along so much of its length.
const LINE: f32 = 16.0;
const FRAME: f64 = 0.75;

/// Four numbers for the four sides.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Sides {
    pub left: f64,
    pub top: f64,
    pub right: f64,
    pub bottom: f64,
}

/// Black bars are no part of a picture: pure black, the same on both sides, with a sharp edge.
pub(crate) fn without_bars(photo: Photo) -> Photo {
    let grey = photo.grey();
    let (width, height) = (photo.width, photo.height);
    let line = |y: usize| grey.values[y * width..(y + 1) * width].to_vec();
    let column = |x: usize| {
        (0..height)
            .map(|y| grey.values[y * width + x])
            .collect::<Vec<_>>()
    };
    let mut top = bar(line, height);
    let mut bottom = bar(|y| line(height - 1 - y), height);
    let mut left = bar(column, width);
    let mut right = bar(|x| column(width - 1 - x), width);
    if top.abs_diff(bottom) as f64 > height as f64 * 0.015 {
        (top, bottom) = (0, 0);
    }
    if left.abs_diff(right) as f64 > width as f64 * 0.015 {
        (left, right) = (0, 0);
    }
    if top + bottom + left + right == 0 {
        return photo;
    }
    let lines = photo
        .pixels
        .chunks_exact(width)
        .skip(top)
        .take(height - top - bottom);
    let pixels = lines
        .flat_map(|line| line[left..width - right].iter().copied())
        .collect();
    Photo {
        width: width - left - right,
        height: height - top - bottom,
        pixels,
    }
}

/// How many lines from the edge are black, when a picture begins sharply after them.
fn bar(line: impl Fn(usize) -> Vec<f32>, length: usize) -> usize {
    let black = (0..length / 3)
        .take_while(|n| line(*n).iter().all(|value| *value < 30.0))
        .count();
    let behind = line((black + 3).min(length - 1));
    let bright = behind.iter().filter(|value| **value > 24.0).count() as f64 / behind.len() as f64;
    if black as f64 >= length as f64 * 0.03 && bright > 0.6 {
        black
    } else {
        0
    }
}

/// How far the words stay away from each side. 1 when there are none.
fn free(words: &[Area]) -> Sides {
    let least = |of: fn(&Area) -> f64| words.iter().map(of).fold(1.0, f64::min);
    Sides {
        left: least(|word| word.left),
        top: least(|word| word.top),
        right: least(|word| 1.0 - word.right),
        bottom: least(|word| 1.0 - word.bottom),
    }
}

/// How much room each side needs, as a part of the picture. Never beside a face that touches the edge: a mirror would
/// give it a second half.
pub(crate) fn wanted(words: &[Area], faces: &[Area]) -> Sides {
    let tallest = faces.iter().map(Area::height).fold(0.0, f64::max);
    let near = free(words);
    let side = |near: f64, want: f64, held: fn(&Area) -> bool| {
        let held = faces
            .iter()
            .filter(|face| face.height() >= 0.6 * tallest)
            .any(held);
        if held {
            0.0
        } else {
            (want - near).clamp(0.0, MOST)
        }
    };
    Sides {
        left: side(near.left, ASIDE, |face| face.left < 0.02),
        top: side(near.top, ABOVE, |face| face.top < 0.02),
        right: side(near.right, ASIDE, |face| face.right > 0.98),
        bottom: side(near.bottom, ABOVE, |face| face.bottom > 0.98),
    }
}

/// The side of a picture that an edge is on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Edge {
    Left,
    Top,
    Right,
    Bottom,
}

/// One colour of the first `count` lines beside an edge. The edge itself is the first line.
fn beside(photo: &Photo, edge: Edge, count: usize, colour: usize) -> Plane {
    let (width, height) = (photo.width, photo.height);
    let along = match edge {
        Edge::Left | Edge::Right => height,
        Edge::Top | Edge::Bottom => width,
    };
    let value = |line: usize, at: usize| {
        let (x, y) = match edge {
            Edge::Left => (line, at),
            Edge::Top => (at, line),
            Edge::Right => (width - 1 - line, at),
            Edge::Bottom => (at, height - 1 - line),
        };
        f32::from(photo.pixels[y * width + x][colour])
    };
    let values = (0..count).flat_map(|line| (0..along).map(move |at| (line, at)));
    Plane {
        width: along,
        height: count,
        values: values.map(|(line, at)| value(line, at)).collect(),
    }
}

/// Whether the picture may be continued past an edge. Only where nobody can see it: the part that the mirror repeats, `deep`
/// px and at least 2 % of the height, is one colour or a soft gradient along the whole edge, and no frame runs beside it.
/// Letters, a logo or a thing in that part make it not calm. Then the picture stays as its maker made it, also when its words
/// touch its edge.
fn is_calm(photo: &Photo, edge: Edge, deep: usize) -> bool {
    let part = |of: f64, length: usize| (of * length as f64).round_ties_even() as usize;
    let length = match edge {
        Edge::Left | Edge::Right => photo.width,
        Edge::Top | Edge::Bottom => photo.height,
    };
    let still = |plane: &Plane, much: f32| soft_to_the_end(plane, much * photo.height as f32);
    let colours = |count: usize| {
        let count = count.min(length);
        [0, 1, 2].map(|colour| still(&beside(photo, edge, count, colour), 0.002))
    };
    let steady = colours(deep.max(part(0.02, photo.height)))
        .iter()
        .all(|strip| {
            let away = strip.with(&still(strip, 0.08), |value, soft| (value - soft).abs());
            away.values.iter().all(|away| *away < STEADY)
        });
    if !steady {
        return false;
    }
    let near = colours(part(0.14, length));
    let step = part(0.008, photo.height).max(2);
    let along = near[0].width;
    // How much of its length each line differs from the one a step farther in, in any colour.
    (0..near[0].height.saturating_sub(step)).all(|line| {
        let is_step = |at: &usize| {
            let (here, there) = (line * along + at, (line + step) * along + at);
            near.iter()
                .any(|colour| (colour.values[there] - colour.values[here]).abs() > LINE)
        };
        ((0..along).filter(is_step).count() as f64) < FRAME * along as f64
    })
}

/// The room that the words want, where the edge allows it.
pub(crate) fn allowed(photo: &Photo, room: Sides, words: &[Area]) -> Sides {
    let free = free(words);
    let side = |edge: Edge, room: f64, free: f64, length: usize| {
        let px = |part: f64| part * length as f64;
        let deep = (px(room).round_ties_even() as usize).min(strip(free, px(1.0)));
        if room > 0.0 && is_calm(photo, edge, deep) {
            room
        } else {
            0.0
        }
    };
    Sides {
        left: side(Edge::Left, room.left, free.left, photo.width),
        top: side(Edge::Top, room.top, free.top, photo.height),
        right: side(Edge::Right, room.right, free.right, photo.width),
        bottom: side(Edge::Bottom, room.bottom, free.bottom, photo.height),
    }
}

/// How many px beside an edge hold no letter.
fn strip(free: f64, length: f64) -> usize {
    ((free * length) as isize - 8).max(2).unsigned_abs()
}

/// For each place of the longer line, where it comes from: a mirror of the strip that holds no letter, back and forth.
fn sources(
    before: usize,
    length: usize,
    after: usize,
    free_before: usize,
    free_after: usize,
) -> Vec<usize> {
    let inside = |step: usize, strip: usize| {
        let at = step % (2 * strip);
        if at < strip { at } else { 2 * strip - 1 - at }
    };
    let last = length - 1;
    (1..=before)
        .rev()
        .map(|step| inside(step, free_before).min(last))
        .chain(0..length)
        .chain((1..=after).map(|step| last - inside(step, free_after).min(last)))
        .collect()
}

/// The picture goes on past its edge as a mirror, and only a little softer the farther out. A strip that is drawn out,
/// or blurred at once, shows as a band as soon as light falls on it.
pub(crate) fn continued(photo: Photo, room: Sides, words: &[Area]) -> Photo {
    let (width, height) = (photo.width as f64, photo.height as f64);
    let steps = |part: f64, length: f64| (part * length).round_ties_even() as usize;
    let (left, top) = (steps(room.left, width), steps(room.top, height));
    let (right, bottom) = (steps(room.right, width), steps(room.bottom, height));
    if left + top + right + bottom == 0 {
        return photo;
    }
    let free = free(words);
    let across = sources(
        left,
        photo.width,
        right,
        strip(free.left, width),
        strip(free.right, width),
    );
    let down = sources(
        top,
        photo.height,
        bottom,
        strip(free.top, height),
        strip(free.bottom, height),
    );
    let (from, wide) = (&photo.pixels, photo.width);
    let pixels: Vec<[u8; 3]> = down
        .iter()
        .flat_map(|y| across.iter().map(move |x| from[y * wide + x]))
        .collect();
    let longer = Photo {
        width: across.len(),
        height: down.len(),
        pixels,
    };

    let far = |at: usize, before: usize, length: usize| {
        before
            .saturating_sub(at)
            .max((at + 1).saturating_sub(before + length))
    };
    let far: Vec<f32> = (0..longer.height)
        .flat_map(|y| (0..longer.width).map(move |x| (x, y)))
        .map(|(x, y)| far(x, left, photo.width).max(far(y, top, photo.height)) as f32)
        .collect();
    let far = Plane {
        width: longer.width,
        height: longer.height,
        values: far,
    };
    let outside = far.map(|far| f32::from(far > 0.0));
    let mut channels = [0, 1, 2].map(|n| longer.channel(n));
    for (blur, start) in [(3.0, 6.0), (9.0, 34.0)] {
        // The margin is softened with itself, so that no letter leaks out.
        let share = soft(&outside, blur).map(|share| share.max(1e-3));
        let much = far.map(|far| ((far - start) / 40.0).clamp(0.0, 1.0));
        channels = channels.map(|channel| {
            let softer = soft(
                &channel.with(&outside, |value, outside| value * outside),
                blur,
            )
            .with(&share, |sum, share| sum / share);
            let part = softer.with(&much, |value, much| value * much);
            channel
                .with(&much, |value, much| value * (1.0 - much))
                .with(&part, |value, part| value + part)
        });
    }
    Photo::from_channels(&channels, byte)
}

/// How different the lightness and colours of a picture are among themselves.
pub(crate) fn contrast(photo: &Photo) -> f32 {
    let values: Vec<f32> = photo
        .pixels
        .as_flattened()
        .iter()
        .map(|value| f32::from(*value))
        .collect();
    let middle = mean(&values);
    mean(
        &values
            .iter()
            .map(|value| (value - middle).powi(2))
            .collect::<Vec<_>>(),
    )
    .sqrt()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn photo(width: usize, height: usize, colour: impl Fn(usize, usize) -> u8) -> Photo {
        let pixels = (0..height)
            .flat_map(|y| (0..width).map(move |x| (x, y)))
            .map(|(x, y)| [colour(x, y); 3])
            .collect();
        Photo {
            width,
            height,
            pixels,
        }
    }

    #[test]
    fn black_bars_go_and_a_dark_picture_stays() {
        let bars = photo(
            160,
            120,
            |_, y| if (15..105).contains(&y) { 200 } else { 0 },
        );
        let whole = without_bars(bars);
        assert_eq!((whole.width, whole.height), (160, 90));
        let one_side = photo(160, 120, |_, y| if y > 30 { 200 } else { 0 });
        assert_eq!(without_bars(one_side.clone()), one_side);
        let black = photo(160, 120, |_, _| 3);
        assert_eq!(without_bars(black.clone()), black);
    }

    #[test]
    fn d67_words_near_the_edge_get_room_but_not_beside_a_face() {
        let word = Area {
            left: 0.02,
            top: 0.4,
            right: 0.5,
            bottom: 0.6,
        };
        let room = wanted(&[word], &[]);
        assert!((room.left - 0.09).abs() < 1e-9 && room.top + room.right + room.bottom == 0.0);
        let face = Area {
            left: 0.0,
            top: 0.3,
            right: 0.2,
            bottom: 0.7,
        };
        assert_eq!(wanted(&[word], &[face]), Sides::default());
        assert_eq!(wanted(&[], &[]), Sides::default());
    }

    #[test]
    fn a_picture_goes_on_only_past_a_calm_edge() {
        let word = Area {
            left: 0.02,
            top: 0.4,
            right: 0.5,
            bottom: 0.6,
        };
        let room = wanted(&[word], &[]);
        let left = |colour: &dyn Fn(usize, usize) -> u8| {
            allowed(&photo(640, 360, colour), room, &[word]).left
        };
        let wants = room.left;
        assert_eq!(left(&|_, _| 90), wants, "one colour");
        assert_eq!(
            left(&|x, y| (60 + y / 6 + x / 20) as u8),
            wants,
            "a soft gradient"
        );
        // A thing that touches the edge, and a frame beside it.
        assert_eq!(
            left(&|x, y| if x < 30 && (100..140).contains(&y) {
                200
            } else {
                90
            }),
            0.0
        );
        assert_eq!(
            left(&|x, _| if (24..28).contains(&x) { 240 } else { 90 }),
            0.0
        );
        // What is farther in does not matter, and an edge that wants nothing gets nothing.
        assert_eq!(
            left(&|x, y| if x > 200 && (x / 9 + y / 9) % 2 == 0 {
                240
            } else {
                90
            }),
            wants
        );
        assert_eq!(
            allowed(&photo(640, 360, |_, _| 90), room, &[word]).right,
            0.0
        );
    }

    #[test]
    fn the_margin_is_a_mirror_without_letters() {
        assert_eq!(sources(4, 5, 3, 2, 2), [0, 0, 1, 1, 0, 1, 2, 3, 4, 3, 3, 4]);
        let striped = photo(100, 60, |x, _| if x < 50 { 40 } else { 200 });
        let word = Area {
            left: 0.3,
            top: 0.3,
            right: 0.99,
            bottom: 0.6,
        };
        let longer = continued(striped.clone(), wanted(&[word], &[]), &[word]);
        assert_eq!((longer.width, longer.height), (110, 60));
        assert!((0..60).all(
            |y| longer.pixels[y * 110..y * 110 + 100] == striped.pixels[y * 100..(y + 1) * 100]
        ));
    }
}
