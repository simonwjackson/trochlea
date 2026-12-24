//! Room: black bars go, and words that stand too near the edge of their picture get space around them.

use crate::{
    area::Area,
    filter::{mean, soft},
    photo::{Photo, Plane, byte},
};

/// Words stand this far inside, from the sides and from above and below.
const ASIDE: f64 = 0.11;
const ABOVE: f64 = 0.10;
/// A picture is continued by at most this much on a side.
const MOST: f64 = 0.11;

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
    let strip = |part: f64, length: f64| ((part * length) as isize - 8).max(2).unsigned_abs();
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
