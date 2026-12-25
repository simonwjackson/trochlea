//! Soft light through the open cut of the first start.
//!
//! It is painted small and shown large, because it has no edges. A little noise keeps it from falling into steps.

use slint::{Rgba8Pixel, SharedPixelBuffer};

use crate::pieces::{Line, Rect};

/// One pixel for so many px.
const FINE: f64 = 3.0;
/// The light of the app itself.
const WARM: [f64; 3] = [244.0, 226.0, 196.0];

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
fn paint(
    rect: Rect,
    mut light: impl FnMut(f64, f64) -> ([f64; 3], f64),
) -> SharedPixelBuffer<Rgba8Pixel> {
    let (width, height) = ((rect.width / FINE).ceil(), (rect.height / FINE).ceil());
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
            let place = |i: usize| (i as f64 + 0.5) * FINE;
            let (colour, strength) = light(rect.x + place(column), rect.y + place(row));
            let chance = if strength > 0.0 { noise.next() } else { 0.0 };
            let [r, g, b] = colour.map(|part| byte(part.mul_add(strength, chance)));
            // No colour may be stronger than what covers the ground.
            let a = byte(255.0 * strength).max(r).max(g).max(b);
            *pixel = Rgba8Pixel { r, g, b, a };
        }
    }
    pixels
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

/// The pixels of the whole page, from its top left corner.
pub(crate) fn door(door: Door) -> SharedPixelBuffer<Rgba8Pixel> {
    let height = door.cut.end;
    let rect = Rect {
        x: 0.0,
        y: 0.0,
        width: door.width,
        height,
    };
    paint(rect, |x, y| {
        let near = (1.0 - (x - door.cut.at(y)).abs() / door.reach).max(0.0);
        let level = (1.0 - (y - door.middle).abs() / (0.42 * height)).max(0.0);
        (WARM, 0.24 * near.powi(3) * level * level)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn light_falls_through_the_cut_and_no_colour_exceeds_its_cover() {
        let painted = door(Door {
            cut: Line {
                x: 200.0,
                y: 0.0,
                top: 0.0,
                end: 300.0,
                light: None,
            },
            width: 400.0,
            reach: 120.0,
            middle: 150.0,
        });
        let at = |x: f64, y: f64| {
            let place = |v: f64| (v / FINE) as usize;
            painted.as_slice()[place(y) * painted.width() as usize + place(x)]
        };
        assert!(at(221.0, 150.0).a > 40, "{:?}", at(221.0, 150.0));
        assert!(at(20.0, 150.0).a < 2 && at(221.0, 2.0).a < 2);
        let pixels = painted.as_slice();
        assert!(
            pixels
                .iter()
                .all(|p| p.r <= p.a && p.g <= p.a && p.b <= p.a)
        );
    }
}
