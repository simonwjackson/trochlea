//! Makes a part of a picture larger or smaller, for whole pixels at any place between those of the picture.

use image::RgbImage;

/// For one pixel of the result: the first pixel it takes from, and how much of each.
struct Taken {
    first: usize,
    weights: Vec<f32>,
}

/// A triangle as wide as one pixel of the coarser side, so that nothing is left out when a picture gets smaller.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // Sizes of pictures.
fn taken(from: f64, step: f64, count: u32, size: u32) -> Vec<Taken> {
    let reach = step.max(1.0);
    let last = f64::from(size - 1);
    (0..count)
        .map(|i| {
            let middle = (f64::from(i) + 0.5).mul_add(step, from) - 0.5;
            let first = (middle - reach).ceil().clamp(0.0, last);
            let end = (middle + reach).floor().clamp(first, last);
            let mut weights: Vec<f32> = (first as u32..=end as u32)
                .map(|k| (1.0 - (f64::from(k) - middle).abs() / reach).max(0.0) as f32)
                .collect();
            let sum: f32 = weights.iter().sum();
            if sum > 0.0 {
                weights.iter_mut().for_each(|weight| *weight /= sum);
            } else {
                // Beyond the picture its edge goes on.
                weights = vec![1.0];
            }
            Taken {
                first: first as usize,
                weights,
            }
        })
        .collect()
}

/// `from` is the place in the picture where the first pixel begins, and `step` how many pixels of it make one of the result.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // Colours between 0 and 255.
pub(super) fn resample(
    picture: &RgbImage,
    from: (f64, f64),
    step: f64,
    (width, height): (u32, u32),
) -> Vec<[u8; 3]> {
    let across = taken(from.0, step, width, picture.width());
    let down = taken(from.1, step, height, picture.height());
    let source: &[u8] = picture.as_raw();
    let stride = picture.width() as usize * 3;
    let first = down.iter().map(|line| line.first).min().unwrap_or(0);
    let end = down
        .iter()
        .map(|line| line.first + line.weights.len())
        .max()
        .unwrap_or(0);
    // First every line that is needed, then all columns.
    let mut lines = Vec::with_capacity((end - first) * across.len());
    for y in first..end {
        let line = &source[y * stride..(y + 1) * stride];
        lines.extend(across.iter().map(|pixel| {
            let mut sum = [0.0f32; 3];
            let (taken, _) = line[pixel.first * 3..].as_chunks::<3>();
            for (colour, weight) in taken.iter().zip(&pixel.weights) {
                for c in 0..3 {
                    sum[c] = weight.mul_add(f32::from(colour[c]), sum[c]);
                }
            }
            sum
        }));
    }
    let mut out = Vec::with_capacity(across.len() * down.len());
    let mut sums = vec![[0.0f32; 3]; across.len()];
    for line in &down {
        sums.fill([0.5; 3]);
        for (k, weight) in line.weights.iter().enumerate() {
            let y = line.first - first + k;
            let colours = &lines[y * across.len()..(y + 1) * across.len()];
            for (sum, colour) in sums.iter_mut().zip(colours) {
                for c in 0..3 {
                    sum[c] = weight.mul_add(colour[c], sum[c]);
                }
            }
        }
        out.extend(sums.iter().map(|sum| sum.map(|part| part as u8)));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgb;

    #[test]
    fn a_picture_of_the_same_size_stays_as_it_is() {
        let picture = RgbImage::from_fn(9, 7, |x, y| Rgb([x as u8 * 20, y as u8 * 30, 7]));
        let same = resample(&picture, (0.0, 0.0), 1.0, (9, 7));
        let own: Vec<[u8; 3]> = picture.pixels().map(|pixel| pixel.0).collect();
        assert_eq!(same, own);
    }

    #[test]
    fn a_smaller_picture_takes_every_pixel_into_account() {
        // Black and white columns become grey, not one of the two.
        let picture = RgbImage::from_fn(64, 8, |x, _| Rgb([if x % 2 == 0 { 0 } else { 255 }; 3]));
        let half = resample(&picture, (0.0, 0.0), 2.0, (32, 4));
        assert!(
            half[33..63]
                .iter()
                .all(|pixel| (120..136).contains(&pixel[0])),
            "{half:?}"
        );
    }

    #[test]
    fn beyond_the_picture_its_edge_goes_on() {
        let picture = RgbImage::from_pixel(4, 4, Rgb([9; 3]));
        let more = resample(&picture, (-3.0, -3.0), 1.0, (10, 10));
        assert!(more.iter().all(|pixel| *pixel == [9; 3]));
    }
}
