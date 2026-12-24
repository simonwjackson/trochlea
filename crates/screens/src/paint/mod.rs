//! Pictures that the toolkit cannot draw by itself: one that is cut by a leaning line, and the soft light around it.
//!
//! Slint has no clip that leans, so a picture is cut before it is shown, in the pixels of the screen. All places come in
//! px of the page, and every result says where it belongs.

mod light;
mod resample;
mod shelf;

use image::RgbImage;
use slint::{Rgba8Pixel, SharedPixelBuffer};

pub(crate) use light::{Door, Glow, door, glow};
pub(crate) use shelf::Shelf;

use crate::{
    layout::{CUT, Pictured},
    pieces::Rect,
};
use resample::resample;

const BONE: [f32; 3] = [244.0, 240.0, 231.0];
/// The line where the light ends in a half-watched picture.
const NOW: f64 = 3.0;

/// Pixels, and where they belong.
#[derive(Clone, Debug)]
pub(crate) struct Painted {
    pub pixels: SharedPixelBuffer<Rgba8Pixel>,
    pub rect: Rect,
}

/// A picture in a panel whose sides may lean.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Panel {
    /// `x` and `width` at half its height.
    pub rect: Rect,
    pub cut_left: bool,
    pub cut_right: bool,
    pub crop: Pictured,
    /// The light reaches only so far, from 0 to 1.
    pub part: Option<f64>,
    /// How much of the picture is there.
    pub strength: f32,
}

/// The files that a panel shows.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Copies<'a> {
    pub night: &'a RgbImage,
    /// Missing when no light falls on it.
    pub lit: Option<&'a RgbImage>,
}

/// Whole pixels around a place on the page.
#[derive(Clone, Copy, Debug)]
struct Pixels {
    left: i32,
    top: i32,
    width: u32,
    height: u32,
    scale: f64,
}

impl Pixels {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // Windows are smaller than two billion pixels.
    fn around(rect: Rect, scale: f64) -> Self {
        let (left, top) = ((rect.x * scale).floor(), (rect.y * scale).floor());
        let right = ((rect.x + rect.width) * scale).ceil();
        let bottom = ((rect.y + rect.height) * scale).ceil();
        Self {
            left: left as i32,
            top: top as i32,
            width: (right - left).max(1.0) as u32,
            height: (bottom - top).max(1.0) as u32,
            scale,
        }
    }

    fn rect(&self) -> Rect {
        Rect {
            x: f64::from(self.left) / self.scale,
            y: f64::from(self.top) / self.scale,
            width: f64::from(self.width) / self.scale,
            height: f64::from(self.height) / self.scale,
        }
    }
}

/// How much of a pixel lies between two edges. All in pixels.
fn between(from: f64, to: f64, pixel: f64) -> f32 {
    ((to.min(pixel + 1.0) - from.max(pixel)).clamp(0.0, 1.0)) as f32
}

/// Cuts a picture for a screen that shows `scale` pixels for each px.
pub(crate) fn panel(copies: Copies, panel: &Panel, scale: f64) -> Painted {
    let Panel {
        rect,
        cut_left,
        cut_right,
        crop,
        part,
        strength,
    } = *panel;
    let lean = CUT * rect.height / 2.0;
    let outer = Rect {
        x: rect.x - if cut_left { lean } else { 0.0 },
        width: rect.width + if cut_left { lean } else { 0.0 } + if cut_right { lean } else { 0.0 },
        ..rect
    };
    let pixels = Pixels::around(outer, scale);
    let source = |copy: &RgbImage| {
        let step = f64::from(copy.width()) / (crop.width * scale);
        let from = |edge: i32, corner: f64| (f64::from(edge) - corner * scale) * step;
        resample(
            copy,
            (
                from(pixels.left, rect.x + crop.left),
                from(pixels.top, rect.y + crop.top),
            ),
            step,
            (pixels.width, pixels.height),
        )
    };
    let night = (copies.lit.is_none() || part.is_some()).then(|| source(copies.night));
    let lit = copies.lit.map(source);
    let mut out = SharedPixelBuffer::<Rgba8Pixel>::new(pixels.width, pixels.height);
    let width = pixels.width as usize;
    let (top, bottom) = (rect.y * scale, (rect.y + rect.height) * scale);
    for (row, line) in out.make_mut_slice().chunks_exact_mut(width).enumerate() {
        let y = f64::from(pixels.top) + row as f64;
        // The cut at the middle of this line of pixels, from its place at half the height.
        let shift = CUT * (y + 0.5 - f64::midpoint(top, bottom));
        let edge = |x: f64, leans: bool| x * scale + if leans { shift } else { 0.0 };
        let left = edge(rect.x, cut_left);
        let right = edge(rect.x + rect.width, cut_right);
        let ends = part.map(|part| edge(rect.x + part * rect.width, true));
        let half = NOW / 2.0 * scale;
        let whole = between(top, bottom, y) * strength;
        for (column, pixel) in line.iter_mut().enumerate() {
            let x = f64::from(pixels.left) + column as f64;
            let at = row * width + column;
            let light = ends.map_or(1.0, |ends| between(f64::NEG_INFINITY, ends, x));
            let bar = ends.map_or(0.0, |ends| between(ends - half, ends + half, x));
            let colour: [f32; 3] = std::array::from_fn(|c| {
                let dark = night.as_ref().map_or(0.0, |night| f32::from(night[at][c]));
                let shown = lit.as_ref().map_or(dark, |lit| {
                    light.mul_add(f32::from(lit[at][c]) - dark, dark)
                });
                bar.mul_add(BONE[c] - shown, shown)
            });
            let alpha = between(left, right, x) * whole;
            *pixel = pixel_of(colour, alpha);
        }
    }
    Painted {
        pixels: out,
        rect: pixels.rect(),
    }
}

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // Both are between 0 and 255.
fn pixel_of(colour: [f32; 3], alpha: f32) -> Rgba8Pixel {
    let [r, g, b] = colour.map(|part| (part + 0.5) as u8);
    Rgba8Pixel {
        r,
        g,
        b,
        a: alpha.mul_add(255.0, 0.5) as u8,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgb;

    fn plain(value: u8) -> RgbImage {
        RgbImage::from_pixel(160, 90, Rgb([value; 3]))
    }

    fn at(painted: &Painted, scale: f64, x: f64, y: f64) -> Rgba8Pixel {
        let column = ((x - painted.rect.x) * scale) as usize;
        let row = ((y - painted.rect.y) * scale) as usize;
        painted.pixels.as_slice()[row * painted.pixels.width() as usize + column]
    }

    const PANEL: Panel = Panel {
        rect: Rect {
            x: 100.0,
            y: 50.0,
            width: 160.0,
            height: 90.0,
        },
        cut_left: false,
        cut_right: true,
        crop: Pictured {
            width: 170.0,
            left: 0.0,
            top: 0.0,
            inside: false,
        },
        part: None,
        strength: 1.0,
    };

    #[test]
    fn the_right_side_leans_with_the_cut_and_the_left_one_is_upright() {
        let night = plain(20);
        let lit = plain(200);
        let copies = Copies {
            night: &night,
            lit: Some(&lit),
        };
        for scale in [1.0, 2.0, 2.5] {
            let painted = panel(copies, &PANEL, scale);
            assert_eq!(at(&painted, scale, 101.0, 60.0).a, 255);
            // At the top the cut is further left than at the bottom, by its lean.
            let (top, bottom) = (260.0 - CUT * 44.0, 260.0 + CUT * 44.0);
            assert_eq!(at(&painted, scale, top - 1.5, 51.0).a, 255, "{scale}");
            assert_eq!(at(&painted, scale, top + 1.5, 51.0).a, 0, "{scale}");
            assert_eq!(at(&painted, scale, bottom - 1.5, 139.0).a, 255, "{scale}");
            assert_eq!(
                at(&painted, scale, 200.0, 95.0),
                Rgba8Pixel {
                    r: 200,
                    g: 200,
                    b: 200,
                    a: 255
                }
            );
        }
    }

    #[test]
    fn d47_the_light_ends_where_he_stopped() {
        let (night, lit) = (plain(20), plain(200));
        let copies = Copies {
            night: &night,
            lit: Some(&lit),
        };
        let half = Panel {
            part: Some(0.5),
            ..PANEL
        };
        let painted = panel(copies, &half, 2.0);
        // Half the width at half the height: 180. There stands a line of bone.
        assert_eq!(at(&painted, 2.0, 170.0, 95.0).r, 200);
        assert_eq!(at(&painted, 2.0, 180.0, 95.0).r, 244);
        assert_eq!(at(&painted, 2.0, 190.0, 95.0).r, 20);
    }

    #[test]
    fn a_painted_panel_begins_on_a_whole_pixel() {
        let night = plain(20);
        let copies = Copies {
            night: &night,
            lit: None,
        };
        let odd = Panel {
            rect: Rect {
                x: 100.3,
                y: 50.7,
                ..PANEL.rect
            },
            ..PANEL
        };
        let painted = panel(copies, &odd, 2.5);
        let whole = |v: f64| ((v * 2.5) - (v * 2.5).round()).abs() < 1e-9;
        let Rect {
            x,
            y,
            width,
            height,
        } = painted.rect;
        assert!(
            [x, y, width, height].into_iter().all(whole),
            "{:?}",
            painted.rect
        );
        // The first line of pixels is only partly covered.
        assert!(painted.pixels.as_slice()[5].a < 255);
    }
}
