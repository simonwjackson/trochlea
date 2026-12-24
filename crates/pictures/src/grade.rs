//! The look of a picture: at night, under the light, watched, and what light it throws on what is around it.
//!
//! All numbers of the look stand here, and nowhere else. The design guide owns them.

use crate::{
    area::Area,
    filter::{mean, percentile, photo_by_area, soft},
    photo::{Photo, Plane, byte},
};

/// How much of the light that the eye sees comes from red, green and blue.
const LUMA: [f32; 3] = [0.2126, 0.7152, 0.0722];
const GAMMA: f32 = 2.2;

// ---- the night copy
/// How much light is left.
const EXPOSURE: f32 = 0.47;
/// The linear light of a face at night.
const FACE: f32 = 0.160;
const CONTRAST: f32 = 1.12;
/// An area brighter than this is burned down.
const CALM: f32 = 0.10;
const BURN: f32 = 0.74;
/// The brush for that, as a part of the height.
const BRUSH: f32 = 0.11;
/// The most a lamp may change a face, in natural log.
const LAMP: f32 = 0.8;
/// How much darker a bright wall is in the far corner.
const FALL: f32 = 0.62;
const COLOUR: f32 = 0.74;
/// The colour of the grey that is mixed in: red, green, blue.
const MOON: [f32; 3] = [0.74, 1.0, 1.42];
/// The mean lightness (L*, 0 to 100) of every waiting picture lies between these two.
const FLOOR: f32 = 15.0;
const ROOF: f32 = 21.0;
/// How much of its light a large white area loses on top of that.
const WHITE: f32 = 0.68;
/// Raising a dark picture never makes its brightest parts lighter than this.
const BRIGHT: f32 = 78.0;

// ---- a watched picture
/// Its mean lightness is never above this ...
const GONE: f32 = 5.5;
/// ... and its brightest parts come up to this, so that it is still recognised.
const SEEN: f32 = 36.0;

// ---- the light
/// A picture that is mostly white must not outshine Play, the brightest thing on the page. From this mean light on its white
/// goes down, and at the second one it is ...
const MOSTLY_WHITE: (f32, f32) = (0.35, 0.60);
/// ... so much lower. 92 % still reads as white on black; less than that turns grey.
const LESS_WHITE: f32 = 0.08;
/// How strongly the page lays the glow on, and the most linear light that it may have there. Quiet words stand on it, and
/// keep 4.5 to 1.
const GLOWS: f32 = 0.46;
const WALL: f32 = 0.030;

/// How light a linear light looks, from 0 to 100.
fn lightness(light: f32) -> f32 {
    if light > 0.008_856 {
        116.0 * light.max(0.0).cbrt() - 16.0
    } else {
        903.3 * light
    }
}

fn light_of(lightness: f32) -> f32 {
    if lightness > 8.0 {
        ((lightness + 16.0) / 116.0).powi(3)
    } else {
        lightness / 903.3
    }
}

fn mean_lightness(light: &Plane) -> f32 {
    mean(&light.map(lightness).values)
}

fn linear(photo: &Photo) -> [Plane; 3] {
    let table: Vec<f32> = (0..=255u8)
        .map(|byte| (f32::from(byte) / 255.0).powf(GAMMA))
        .collect();
    [0, 1, 2].map(|n| Plane {
        width: photo.width,
        height: photo.height,
        values: photo
            .pixels
            .iter()
            .map(|pixel| table[usize::from(pixel[n])])
            .collect(),
    })
}

fn luma([red, green, blue]: &[Plane; 3]) -> Plane {
    red.with(green, |r, g| r * LUMA[0] + g * LUMA[1])
        .with(blue, |rg, b| rg + b * LUMA[2])
}

fn to_byte(light: f32) -> u8 {
    byte(light.clamp(0.0, 1.0).powf(1.0 / GAMMA) * 255.0)
}

/// Where each pixel is, from 0 to 1.
fn places(plane: &Plane) -> impl Iterator<Item = (f32, f32)> + use<> {
    let (width, height) = (plane.width, plane.height);
    (0..height).flat_map(move |y| {
        (0..width).map(move |x| (x as f32 / width as f32, y as f32 / height as f32))
    })
}

/// A picture as if it were photographed at night.
///
/// 1 less light and more contrast. 2 bright areas are burned down with a soft brush. 3 a lamp brings faces to one level.
/// 4 a bright wall falls off to the corners. 5 a quarter of the colour goes, and the grey turns a little blue. 6 every
/// picture waits at about the same brightness.
pub(crate) fn night(photo: &Photo, faces: &[Area], middle: (f64, f64)) -> Photo {
    let height = photo.height as f32;
    let colours = linear(photo);
    let light = luma(&colours).map(|light| light.max(1e-5));
    let around = soft(&light, height * BRUSH).map(|light| light.max(1e-4));
    let mut out = light.with(&around, |light, around| {
        light.powf(CONTRAST) * EXPOSURE * (CALM / around).min(1.0).powf(BURN)
    });

    let tallest = faces.iter().map(Area::height).fold(0.0, f64::max);
    let people: Vec<&Area> = faces
        .iter()
        .filter(|face| face.height() >= tallest / 2.0)
        .collect();
    let middle = if people.is_empty() {
        middle
    } else {
        let sum = people
            .iter()
            .map(|face| face.middle())
            .fold((0.0, 0.0), |sum, at| (sum.0 + at.0, sum.1 + at.1));
        (sum.0 / people.len() as f64, sum.1 / people.len() as f64)
    };
    let (middle_x, middle_y) = (
        (0.5 + (middle.0 - 0.5) * 0.7) as f32,
        (0.5 + (middle.1 - 0.5) * 0.7) as f32,
    );
    for ((value, around), (x, y)) in out
        .values
        .iter_mut()
        .zip(&around.values)
        .zip(places(&around))
    {
        let far = ((x - middle_x) / 0.62)
            .hypot((y - middle_y) / 0.72)
            .clamp(0.0, 1.25)
            / 1.25;
        *value *= 1.0 - ((around - CALM) / 0.35).clamp(0.0, 1.0) * FALL * far * far;
    }
    if let Some(lamps) = lamps(&out, &people) {
        out = out.with(&soft(&lamps, height * 0.02), |value, lamp| {
            value * lamp.exp()
        });
    }

    // A white slab, and not a bright face or a sky.
    let pale: Vec<f32> = around
        .values
        .iter()
        .zip(&colours[0].values)
        .zip(colours[1].values.iter().zip(&colours[2].values))
        .map(|((around, r), (g, b))| {
            let colour = r.max(*g).max(*b) - r.min(*g).min(*b);
            ((around - 0.28) / 0.3).clamp(0.0, 1.0) * (1.6 - 4.0 * colour).clamp(0.0, 1.0)
        })
        .collect();
    out = out.with(&soft(&around.like(pale), height * 0.03), |value, pale| {
        value * (1.0 - WHITE * pale)
    });
    for _ in 0..6 {
        let (mean, top) = (
            mean_lightness(&out),
            percentile(&out.values, 98.5).max(1e-3),
        );
        let gain = light_of(mean.clamp(FLOOR, ROOF) + 2.0) / light_of(mean + 2.0);
        // A picture that is black by nature stays black.
        let gain = if gain > 1.0 {
            gain.min((light_of(BRIGHT) / top).max(1.0))
        } else {
            gain
        };
        out = out.map(|value| value * gain);
    }
    let mut n = 0;
    let coloured = colours.map(|colour| {
        let moon = MOON[n] * (1.0 - COLOUR);
        n += 1;
        colour
            .with(&light, |colour, light| colour / light * COLOUR + moon)
            .with(&out, |colour, out| colour * out)
    });
    Photo::from_channels(&coloured, to_byte)
}

/// How much a lamp changes each place, in natural log, so that every face has the same light. Nothing without a face.
fn lamps(light: &Plane, people: &[&Area]) -> Option<Plane> {
    let mut lamps = light.map(|_| 0.0);
    for face in people {
        let (x, y) = face.middle();
        let (x, y, wide, high) = (
            x as f32,
            y as f32,
            face.width() as f32 / 2.0,
            face.height() as f32 / 2.0,
        );
        let far = light.like(
            places(light)
                .map(|(px, py)| ((px - x) / wide).hypot((py - y) / high))
                .collect(),
        );
        let inside: Vec<f32> = far
            .values
            .iter()
            .zip(&light.values)
            .filter(|(far, _)| **far < 0.8)
            .map(|(_, light)| *light)
            .collect();
        if inside.is_empty() {
            continue;
        }
        let gain = (FACE / percentile(&inside, 50.0)).ln().clamp(-LAMP, LAMP);
        // Where two lamps meet, the stronger one counts.
        lamps = lamps.with(&far, |lamp, far| {
            let gain = gain * (-(far / 1.45).powi(3)).exp();
            if gain.abs() > lamp.abs() { gain } else { lamp }
        });
    }
    (!people.is_empty()).then_some(lamps)
}

/// A watched picture is spent: the night copy without its colour, flat, and at one low level.
pub(crate) fn gone(dark: &Photo) -> Photo {
    let grey = luma(&linear(dark));
    let gain = light_of(SEEN) / percentile(&grey.values, 98.5).max(1e-4);
    let mut grey = grey.map(|value| value * gain);
    for _ in 0..6 {
        let mean = mean_lightness(&grey);
        if mean > GONE {
            let gain = light_of(GONE) / light_of(mean);
            grey = grey.map(|value| value * gain);
        }
    }
    let grey = grey.map(|value| value.min(light_of(SEEN + 4.0)));
    Photo::from_channels(&[grey.clone(), grey.clone(), grey], to_byte)
}

/// What a lit picture throws on the wall beside it: its own colours, spread out and a little stronger.
pub(crate) fn glow(bright: &Photo) -> Photo {
    let small = photo_by_area(bright, 32, 18);
    let small = [0, 1, 2].map(|n| soft(&small.channel(n).map(|value| value / 255.0), 3.2));
    let grey = luma(&small);
    let small = small.map(|colour| {
        colour.with(&grey, |colour, grey| {
            (grey + (colour - grey) * 1.35).clamp(0.0, 1.0)
        })
    });
    let strongest = small[0].with(&small[1], f32::max).with(&small[2], f32::max);
    let gain = 0.86 / percentile(&strongest.values, 90.0).max(0.12);
    let small = small.map(|colour| colour.map(|value| (value * gain).clamp(0.0, 1.0)));
    let light = luma(
        &small
            .each_ref()
            .map(|colour| colour.map(|value| (value * GLOWS).powf(GAMMA))),
    );
    let less = light.map(|light| (WALL / light.max(1e-5)).powf(1.0 / GAMMA).min(1.0));
    let small = small.map(|colour| colour.with(&less, |colour, less| colour * less));
    Photo::from_channels(&small, |value| byte(value * 255.0))
}

/// The picture as it came, with a little more brightness, contrast and colour.
pub(crate) fn lit(photo: &Photo) -> Photo {
    let colours = [0, 1, 2].map(|n| {
        photo.channel(n).map(|value| {
            let a = (value / 255.0 * 1.05).clamp(0.0, 1.0);
            a * 0.72 + a * a * (3.0 - 2.0 * a) * 0.28
        })
    });
    let grey = luma(&colours);
    let colours = colours.map(|colour| {
        colour.with(&grey, |colour, grey| {
            (grey + (colour - grey) * 1.06).clamp(0.0, 1.0)
        })
    });
    let light = luma(
        &colours
            .each_ref()
            .map(|colour| colour.map(|value| value.powf(GAMMA))),
    );
    let (from, to) = MOSTLY_WHITE;
    let white = ((mean(&light.values) - from) / (to - from)).clamp(0.0, 1.0);
    let less = 1.0 - LESS_WHITE * white;
    Photo::from_channels(&colours, |value| byte(value * less * 255.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plain(colour: [u8; 3]) -> Photo {
        Photo {
            width: 64,
            height: 36,
            pixels: vec![colour; 64 * 36],
        }
    }

    #[test]
    fn a_white_picture_never_outshines_play() {
        let white = lit(&plain([255; 3]));
        assert!(
            white
                .pixels
                .iter()
                .all(|pixel| pixel.iter().all(|value| (233..=235).contains(value)))
        );
        // Half as light as that nothing changes: the picture only gets its little more of everything.
        let grey = lit(&plain([128; 3]));
        assert!(grey.pixels[0][0] >= 130);
    }

    #[test]
    fn quiet_words_can_be_read_on_every_glow() {
        for colour in [
            [255, 255, 255],
            [250, 220, 60],
            [40, 90, 240],
            [230, 40, 40],
            [20, 20, 20],
        ] {
            let glow = glow(&lit(&plain(colour)));
            for pixel in &glow.pixels {
                let part = |n: usize| (f32::from(pixel[n]) / 255.0 * GLOWS).powf(GAMMA) * LUMA[n];
                let light = part(0) + part(1) + part(2);
                assert!(light < WALL * 1.03, "{colour:?}: {light}");
            }
        }
    }
}
