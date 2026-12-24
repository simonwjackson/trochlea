//! Soft light on bare ground: around the lit picture, and through the open cut of the first start.
//!
//! It is painted small and shown large, because it has no edges. A little noise keeps it from falling into steps.

use image::RgbImage;
use slint::{Rgba8Pixel, SharedPixelBuffer};

use super::Painted;
use crate::pieces::{Line, Rect};

/// One pixel for so many px.
const COARSE: f64 = 6.0;
const FINE: f64 = 3.0;
/// The light of the app itself.
const WARM: [f64; 3] = [244.0, 226.0, 196.0];

/// Light around a box, in the colours of its picture.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Glow {
    pub around: Rect,
    /// How far it falls.
    pub reach: f64,
}

/// Numbers between -0.5 and 0.5 that look like chance, and are the same every time.
struct Noise(u32);

impl Noise {
    fn next(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        f64::from(self.0) / f64::from(u32::MAX) - 0.5
    }
}

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // Clamped to a byte.
fn byte(value: f64) -> u8 {
    (value + 0.5).clamp(0.0, 255.0) as u8
}

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // Sizes of windows.
fn paint(rect: Rect, coarse: f64, mut light: impl FnMut(f64, f64) -> ([f64; 3], f64)) -> Painted {
    let (width, height) = ((rect.width / coarse).ceil(), (rect.height / coarse).ceil());
    let mut pixels =
        SharedPixelBuffer::<Rgba8Pixel>::new(width.max(1.0) as u32, height.max(1.0) as u32);
    let columns = pixels.width() as usize;
    let mut noise = Noise(0x2f6b_71d3);
    for (row, line) in pixels
        .make_mut_slice()
        .chunks_exact_mut(columns)
        .enumerate()
    {
        for (column, pixel) in line.iter_mut().enumerate() {
            let place = |i: usize| (i as f64 + 0.5) * coarse;
            let (colour, strength) = light(rect.x + place(column), rect.y + place(row));
            let chance = if strength > 0.0 { noise.next() } else { 0.0 };
            let [r, g, b] = colour.map(|part| byte(part.mul_add(strength, chance)));
            // No colour may be stronger than what covers the ground.
            let a = byte(255.0 * strength).max(r).max(g).max(b);
            *pixel = Rgba8Pixel { r, g, b, a };
        }
    }
    Painted {
        pixels,
        rect: Rect {
            width: width * coarse,
            height: height * coarse,
            ..rect
        },
    }
}

/// The colours are multiplied with the light already.
pub(crate) fn glow(colours: &RgbImage, glow: Glow) -> Painted {
    let Glow { around, reach } = glow;
    let rect = Rect {
        x: around.x - reach,
        y: around.y - reach,
        width: around.width + 2.0 * reach,
        height: around.height + 2.0 * reach,
    };
    paint(rect, COARSE, |x, y| {
        let beside = (around.x - x).max(x - around.x - around.width).max(0.0);
        let above = (around.y - y).max(y - around.y - around.height).max(0.0);
        let falls = (1.0 - beside.hypot(above) / reach).max(0.0);
        let place = ((x - rect.x) / rect.width, (y - rect.y) / rect.height);
        (sample(colours, place), falls * falls)
    })
}

/// A colour of a very small picture, between its pixels.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // Clamped to the picture.
fn sample(picture: &RgbImage, (x, y): (f64, f64)) -> [f64; 3] {
    let at = |part: f64, size: u32| {
        let place = (part * f64::from(size) - 0.5).clamp(0.0, f64::from(size - 1));
        let first = place.floor();
        (
            first as u32,
            (first as u32 + 1).min(size - 1),
            place - first,
        )
    };
    let (left, right, across) = at(x, picture.width());
    let (top, bottom, down) = at(y, picture.height());
    let mix = |a: f64, b: f64, part: f64| (b - a).mul_add(part, a);
    std::array::from_fn(|c| {
        let of = |x: u32, y: u32| f64::from(picture.get_pixel(x, y)[c]);
        mix(
            mix(of(left, top), of(right, top), across),
            mix(of(left, bottom), of(right, bottom), across),
            down,
        )
    })
}

/// Light through the open cut. It is strongest beside the one thing to do.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Door {
    pub cut: Line,
    pub width: f64,
    pub reach: f64,
    /// The height at which it is strongest.
    pub middle: f64,
}

pub(crate) fn door(door: Door) -> Painted {
    let height = door.cut.end;
    let rect = Rect {
        x: 0.0,
        y: 0.0,
        width: door.width,
        height,
    };
    paint(rect, FINE, |x, y| {
        let near = (1.0 - (x - door.cut.at(y)).abs() / door.reach).max(0.0);
        let level = (1.0 - (y - door.middle).abs() / (0.42 * height)).max(0.0);
        (WARM, 0.24 * near.powi(3) * level * level)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgb;

    #[test]
    fn a_glow_is_strong_at_its_picture_and_nothing_at_its_end() {
        let colours = RgbImage::from_pixel(16, 9, Rgb([200, 100, 50]));
        let around = Rect {
            x: 100.0,
            y: 100.0,
            width: 160.0,
            height: 90.0,
        };
        let painted = glow(
            &colours,
            Glow {
                around,
                reach: 60.0,
            },
        );
        let at = |x: f64, y: f64| {
            let column = ((x - painted.rect.x) / COARSE) as usize;
            let row = ((y - painted.rect.y) / COARSE) as usize;
            painted.pixels.as_slice()[row * painted.pixels.width() as usize + column]
        };
        let middle = at(180.0, 140.0);
        assert!(middle.a == 255 && middle.r.abs_diff(200) < 2 && middle.b.abs_diff(50) < 2);
        assert!(
            (20..90).contains(&at(180.0, 220.0).a),
            "{:?}",
            at(180.0, 220.0)
        );
        assert!(at(42.0, 42.0).a < 2);
    }

    #[test]
    fn colours_never_exceed_their_cover() {
        let colours = RgbImage::from_pixel(4, 4, Rgb([255, 255, 255]));
        let around = Rect {
            x: 0.0,
            y: 0.0,
            width: 30.0,
            height: 30.0,
        };
        let painted = glow(
            &colours,
            Glow {
                around,
                reach: 80.0,
            },
        );
        assert!(
            painted
                .pixels
                .as_slice()
                .iter()
                .all(|p| p.r <= p.a && p.g <= p.a && p.b <= p.a)
        );
    }
}
