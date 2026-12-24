//! Where a picture says something, for the layout.

use crate::{
    area::Area,
    filter::{lab, percentile, photo_between, photo_by_area, plane_by_area, slopes, soft},
    photo::{Photo, Plane},
};

/// The small picture that is looked at.
const WIDTH: usize = 320;
const HEIGHT: usize = 180;
/// The grid of the answer.
pub(crate) const GRID: (usize, usize) = (32, 18);

/// How much each part of a grid of 32 x 18 matters, from 0 to 99: what stands out from the whole picture in colour or
/// lightness, faces, and words. A crop is judged by how much of this it keeps, and by what its edges cut through.
pub(crate) fn matters(photo: &Photo, faces: &[Area], words: &[Area]) -> Vec<u8> {
    let lab = lab(&photo_by_area(photo, WIDTH, HEIGHT));
    let mut apart = lab[0].map(|_| 0.0);
    for channel in &lab {
        let usual = percentile(&channel.values, 50.0);
        apart = apart.with(&soft(channel, 2.0), |sum, value| {
            sum + (value - usual).powi(2)
        });
    }
    let apart = share_of_most(&apart.map(f32::sqrt));
    let fine = soft(
        &lab[0].with(&soft(&lab[0], 5.0), |light, around| (light - around).abs()),
        5.0,
    );
    let mut out = apart.with(&share_of_most(&fine), |apart, fine| {
        apart * 0.6 + fine * 0.4
    });
    for face in faces {
        let (top, bottom) = (
            face.top - 0.15 * face.height(),
            face.top + 1.1 * face.height(),
        );
        fill(
            &mut out,
            (face.left, top, face.right, bottom),
            f64::floor,
            1.6,
        );
    }
    for word in words {
        fill(
            &mut out,
            (word.left, word.top, word.right, word.bottom),
            f64::ceil,
            1.2,
        );
    }
    let grid = plane_by_area(&out, GRID.0, GRID.1).map(|value| value.powf(1.6));
    let most = grid.values.iter().copied().fold(1e-3, f32::max);
    grid.values
        .iter()
        .map(|value| (value / most * 99.0).clamp(0.0, 99.0) as u8)
        .collect()
}

fn share_of_most(plane: &Plane) -> Plane {
    let most = percentile(&plane.values, 97.0).max(1e-3);
    plane.map(|value| (value / most).clamp(0.0, 1.0))
}

fn fill(
    plane: &mut Plane,
    (left, top, right, bottom): (f64, f64, f64, f64),
    end: impl Fn(f64) -> f64,
    value: f32,
) {
    let (width, height) = (plane.width, plane.height);
    let across = |at: f64| (at * width as f64).max(0.0);
    let down = |at: f64| (at * height as f64).max(0.0);
    let (from, to) = (
        across(left) as usize,
        (end(across(right)) as usize).min(width),
    );
    for y in down(top) as usize..(end(down(bottom)) as usize).min(height) {
        if from < to {
            plane.values[y * width + from..y * width + to].fill(value);
        }
    }
}

/// The middle of the busiest part.
pub(crate) fn detail(photo: &Photo) -> (f64, f64) {
    let (right, down) = slopes(&soft(&photo_between(photo, WIDTH, HEIGHT).grey(), 1.5));
    let busy = right.with(&down, f32::hypot);
    let (mut all, mut x_sum, mut y_sum) = (0.0, 0.0, 0.0);
    for (at, value) in busy.values.iter().enumerate() {
        let value = f64::from(*value);
        all += value;
        x_sum += value * (at % WIDTH) as f64;
        y_sum += value * (at / WIDTH) as f64;
    }
    // One plain colour has no busy part.
    if all < 1e-6 {
        (0.5, 0.5)
    } else {
        (x_sum / all / WIDTH as f64, y_sum / all / HEIGHT as f64)
    }
}
