//! The few operations of OpenCV and numpy that the pictures need, with the same edges and the same rounding.

use crate::photo::{Photo, Plane, byte};

/// A place outside of a line of this length lands inside, as in a mirror that does not repeat the edge.
fn mirrored(at: isize, length: usize) -> usize {
    if length == 1 {
        return 0;
    }
    let period = 2 * (length.cast_signed() - 1);
    let at = at.rem_euclid(period);
    at.min(period - at).unsigned_abs()
}

/// A place outside of a line of this length lands on its end, so that the line goes on as it ends.
fn nearest(at: isize, length: usize) -> usize {
    at.clamp(0, length.cast_signed() - 1).unsigned_abs()
}

/// A soft brush of this size, four times as wide on each side.
fn brush(sigma: f32) -> Vec<f32> {
    let size = (sigma * 8.0 + 1.0).round_ties_even() as usize | 1;
    let middle = (size / 2) as f64;
    let weight = |n: usize| (-(n as f64 - middle).powi(2) / (2.0 * f64::from(sigma).powi(2))).exp();
    let sum: f64 = (0..size).map(weight).sum();
    (0..size).map(|n| (weight(n) / sum) as f32).collect()
}

fn add(to: &mut [f32], weight: f32, from: &[f32]) {
    for (to, from) in to.iter_mut().zip(from) {
        *to += weight * from;
    }
}

/// `GaussianBlur`.
pub(crate) fn soft(plane: &Plane, sigma: f32) -> Plane {
    blurred(plane, sigma, mirrored)
}

/// The same with `BORDER_REPLICATE`: past its end a line goes on as it ends.
pub(crate) fn soft_to_the_end(plane: &Plane, sigma: f32) -> Plane {
    blurred(plane, sigma, nearest)
}

/// `inside`: where a place outside of a line of some length lands.
fn blurred(plane: &Plane, sigma: f32, inside: fn(isize, usize) -> usize) -> Plane {
    let brush = brush(sigma);
    let (width, height, reach) = (plane.width, plane.height, brush.len() / 2);
    let mut across = vec![0.0; plane.values.len()];
    let mut line = vec![0.0; width + 2 * reach];
    for (from, to) in plane
        .values
        .chunks_exact(width)
        .zip(across.chunks_exact_mut(width))
    {
        for (at, value) in line.iter_mut().enumerate() {
            *value = from[inside(at.cast_signed() - reach.cast_signed(), width)];
        }
        for (n, weight) in brush.iter().enumerate() {
            add(to, *weight, &line[n..n + width]);
        }
    }
    let mut both = vec![0.0; plane.values.len()];
    for (y, to) in both.chunks_exact_mut(width).enumerate() {
        for (n, weight) in brush.iter().enumerate() {
            let from = inside((y + n).cast_signed() - reach.cast_signed(), height) * width;
            add(to, *weight, &across[from..from + width]);
        }
    }
    plane.like(both)
}

/// `Sobel` in both directions: how fast the values change to the right, and downwards.
pub(crate) fn slopes(plane: &Plane) -> (Plane, Plane) {
    let (width, height) = (plane.width, plane.height);
    let at = |x: isize, y: isize| plane.values[mirrored(y, height) * width + mirrored(x, width)];
    let (mut right, mut down) = (
        Vec::with_capacity(plane.values.len()),
        Vec::with_capacity(plane.values.len()),
    );
    for y in 0..height.cast_signed() {
        for x in 0..width.cast_signed() {
            let side = |x: isize| 2.0 * at(x, y) + at(x, y - 1) + at(x, y + 1);
            let line = |y: isize| 2.0 * at(x, y) + at(x - 1, y) + at(x + 1, y);
            right.push(side(x + 1) - side(x - 1));
            down.push(line(y + 1) - line(y - 1));
        }
    }
    (plane.like(right), plane.like(down))
}

/// Which places of a line go into each new place, and how much.
type Shares = Vec<Vec<(usize, f32)>>;

/// `INTER_AREA`: a new pixel is the mean of what it covers.
fn shares_by_area(from: usize, to: usize) -> Shares {
    let scale = from as f64 / to as f64;
    let share = |n: usize| {
        let (start, end) = (n as f64 * scale, ((n + 1) as f64 * scale).min(from as f64));
        let covered = |at: usize| ((at + 1) as f64).min(end) - (at as f64).max(start);
        (start.floor() as usize..(end.ceil() as usize).min(from))
            .map(|at| (at, (covered(at) / (end - start)) as f32))
            .filter(|(_, share)| *share > 1e-6)
            .collect()
    };
    (0..to).map(share).collect()
}

/// `INTER_LINEAR`: a new pixel lies between two old ones.
fn shares_between(from: usize, to: usize) -> Shares {
    let scale = from as f64 / to as f64;
    let share = |n: usize| {
        let at = ((n as f64 + 0.5) * scale - 0.5).clamp(0.0, (from - 1) as f64);
        let (first, part) = (at.floor() as usize, at.fract() as f32);
        vec![(first, 1.0 - part), ((first + 1).min(from - 1), part)]
    };
    (0..to).map(share).collect()
}

fn resized(plane: &Plane, across: &Shares, down: &Shares) -> Plane {
    let mut lines = Vec::with_capacity(across.len() * plane.height);
    for line in plane.values.chunks_exact(plane.width) {
        lines.extend(across.iter().map(|shares| {
            shares
                .iter()
                .map(|(at, share)| line[*at] * share)
                .sum::<f32>()
        }));
    }
    let width = across.len();
    let mut values = vec![0.0; width * down.len()];
    for (shares, to) in down.iter().zip(values.chunks_exact_mut(width)) {
        for (at, share) in shares {
            add(to, *share, &lines[at * width..(at + 1) * width]);
        }
    }
    Plane {
        width,
        height: down.len(),
        values,
    }
}

/// Smaller, by the mean of what each new pixel covers.
pub(crate) fn plane_by_area(plane: &Plane, width: usize, height: usize) -> Plane {
    resized(
        plane,
        &shares_by_area(plane.width, width),
        &shares_by_area(plane.height, height),
    )
}

fn photo_resized(photo: &Photo, across: &Shares, down: &Shares) -> Photo {
    let channels = [0, 1, 2].map(|n| resized(&photo.channel(n), across, down));
    Photo::from_channels(&channels, |value| byte(value.round()))
}

pub(crate) fn photo_by_area(photo: &Photo, width: usize, height: usize) -> Photo {
    photo_resized(
        photo,
        &shares_by_area(photo.width, width),
        &shares_by_area(photo.height, height),
    )
}

/// Another size, each new pixel from the four around its place.
pub(crate) fn photo_between(photo: &Photo, width: usize, height: usize) -> Photo {
    photo_resized(
        photo,
        &shares_between(photo.width, width),
        &shares_between(photo.height, height),
    )
}

/// The value below which so many of a hundred lie. Between two values it goes evenly.
pub(crate) fn percentile(values: &[f32], percent: f64) -> f32 {
    if values.is_empty() {
        return 0.0;
    }
    let mut values = values.to_vec();
    let place = percent / 100.0 * (values.len() - 1) as f64;
    let (_, low, above) = values.select_nth_unstable_by(place.floor() as usize, f32::total_cmp);
    let low = *low;
    let next = above.iter().copied().min_by(f32::total_cmp).unwrap_or(low);
    (f64::from(next - low) * place.fract() + f64::from(low)) as f32
}

pub(crate) fn mean(values: &[f32]) -> f32 {
    (values.iter().map(|value| f64::from(*value)).sum::<f64>() / values.len().max(1) as f64) as f32
}

/// `L*a*b*`, in which equal steps look equal.
pub(crate) fn lab(photo: &Photo) -> [Plane; 3] {
    let linear = |byte: u8| {
        let c = f32::from(byte) / 255.0;
        if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    let bend = |t: f32| {
        if t > 0.008_856 {
            t.cbrt()
        } else {
            7.787 * t + 16.0 / 116.0
        }
    };
    let mut lab = [0, 1, 2].map(|_| Vec::with_capacity(photo.pixels.len()));
    for [r, g, b] in &photo.pixels {
        let (r, g, b) = (linear(*r), linear(*g), linear(*b));
        let x = bend((0.412_453 * r + 0.357_580 * g + 0.180_423 * b) / 0.950_456);
        let light = 0.212_671 * r + 0.715_160 * g + 0.072_169 * b;
        let y = bend(light);
        let z = bend((0.019_334 * r + 0.119_193 * g + 0.950_227 * b) / 1.088_754);
        lab[0].push(if light > 0.008_856 {
            116.0 * y - 16.0
        } else {
            903.3 * light
        });
        lab[1].push(500.0 * (x - y));
        lab[2].push(200.0 * (y - z));
    }
    lab.map(|values| Plane {
        width: photo.width,
        height: photo.height,
        values,
    })
}

#[cfg(test)]
#[allow(clippy::float_cmp)]
mod tests {
    use super::*;

    fn plane(width: usize, values: &[f32]) -> Plane {
        Plane {
            width,
            height: values.len() / width,
            values: values.to_vec(),
        }
    }

    #[test]
    fn a_mirror_does_not_repeat_the_edge() {
        let places: Vec<_> = (-5..9).map(|at| mirrored(at, 4)).collect();
        assert_eq!(places, [1, 2, 3, 2, 1, 0, 1, 2, 3, 2, 1, 0, 1, 2]);
    }

    #[test]
    fn a_soft_brush_keeps_the_amount_of_light() {
        let mut values = vec![0.0; 41 * 41];
        values[20 * 41 + 20] = 1.0;
        let soft = soft(&plane(41, &values), 2.0);
        assert!((soft.values.iter().sum::<f32>() - 1.0).abs() < 1e-4);
        // 1 / (2 * pi * 4)
        assert!((soft.values[20 * 41 + 20] - 0.0398).abs() < 1e-3);
        let even = super::soft(&plane(5, &[7.0; 25]), 3.0);
        assert!(even.values.iter().all(|value| (value - 7.0).abs() < 1e-4));
    }

    #[test]
    fn percentiles_lie_between_values_as_in_numpy() {
        assert_eq!(percentile(&[4.0, 1.0, 3.0, 2.0], 50.0), 2.5);
        assert_eq!(percentile(&[1.0, 2.0, 3.0], 100.0), 3.0);
        assert!((percentile(&[0.0, 10.0], 97.0) - 9.7).abs() < 1e-6);
        assert_eq!(percentile(&[], 97.0), 0.0);
    }

    #[test]
    fn sizes_change_by_area_and_between() {
        assert_eq!(
            plane_by_area(&plane(4, &[1.0, 3.0, 5.0, 7.0]), 2, 1).values,
            [2.0, 6.0]
        );
        let third = plane_by_area(&plane(3, &[3.0, 6.0, 9.0]), 2, 1).values;
        assert!((third[0] - 4.0).abs() < 1e-5 && (third[1] - 8.0).abs() < 1e-5);
        let photo = Photo {
            width: 2,
            height: 1,
            pixels: vec![[0, 0, 0], [100, 100, 100]],
        };
        let wide: Vec<_> = photo_between(&photo, 4, 1)
            .pixels
            .iter()
            .map(|pixel| pixel[0])
            .collect();
        assert_eq!(wide, [0, 25, 75, 100]);
    }
}
