//! Faces, with `YuNet`.

use trochlea_core::Trouble;

use crate::{
    area::{Area, Face},
    finder::Finder,
    photo::Photo,
};

/// The model works on whole blocks of this size.
const BLOCK: usize = 32;
/// It answers for a fine, a coarser and a coarse grid, each with four lists.
const STEPS: [usize; 3] = [8, 16, 32];
const ANSWERS: [&str; 12] = [
    "cls_8", "obj_8", "bbox_8", "kps_8", "cls_16", "obj_16", "bbox_16", "kps_16", "cls_32",
    "obj_32", "bbox_32", "kps_32",
];
/// Two boxes that share more than this are one face.
const SAME: f64 = 0.3;

/// In pixels: left, top, width, height, the height of the eyes, and how sure the model is.
#[derive(Clone, Copy, Debug)]
struct Seen {
    area: [f32; 4],
    eyes: f32,
    sure: f32,
}

impl Finder {
    /// The faces of a picture that the model is this sure about, the largest first.
    pub(crate) fn faces(&self, photo: &Photo, sure: f32) -> Result<Vec<Face>, Trouble> {
        let padded = padded(photo);
        let answers = self.faces.run(&padded, [0.0; 3], 1.0, ANSWERS)?;
        let mut seen = Vec::new();
        for (answers, step) in answers.as_chunks::<4>().0.iter().zip(STEPS) {
            seen.extend(read(answers, step, padded.width / step, sure));
        }
        let (width, height) = (photo.width as f64, photo.height as f64);
        let mut faces: Vec<Face> = one_for_each_face(seen)
            .into_iter()
            .map(
                |Seen {
                     area: [left, top, wide, high],
                     eyes,
                     ..
                 }| Face {
                    area: Area::new(
                        f64::from(left) / width,
                        f64::from(top) / height,
                        f64::from(wide) / width,
                        f64::from(high) / height,
                    ),
                    eyes: f64::from(eyes) / height,
                },
            )
            .collect();
        faces.sort_by(|a, b| {
            (b.area.width() * b.area.height()).total_cmp(&(a.area.width() * a.area.height()))
        });
        Ok(faces)
    }
}

/// Black to the right and below, up to whole blocks.
fn padded(photo: &Photo) -> Photo {
    let (width, height) = (
        photo.width.next_multiple_of(BLOCK),
        photo.height.next_multiple_of(BLOCK),
    );
    let mut pixels = vec![[0; 3]; width * height];
    for (from, to) in photo
        .pixels
        .chunks_exact(photo.width)
        .zip(pixels.chunks_exact_mut(width))
    {
        to[..photo.width].copy_from_slice(from);
    }
    Photo {
        width,
        height,
        pixels,
    }
}

/// Each place of a grid says how sure it is, and where the face lies from there.
fn read(
    [class, object, boxes, points]: &[Vec<f32>; 4],
    step: usize,
    columns: usize,
    sure: f32,
) -> Vec<Seen> {
    let size = step as f32;
    let places = class
        .iter()
        .zip(object)
        .zip(
            boxes
                .as_chunks::<4>()
                .0
                .iter()
                .zip(points.as_chunks::<10>().0),
        )
        .enumerate();
    places
        .filter_map(|(n, ((class, object), (place, points)))| {
            let score = (class.clamp(0.0, 1.0) * object.clamp(0.0, 1.0)).sqrt();
            let (x, y) = ((n % columns) as f32, (n / columns) as f32);
            let (wide, high) = (place[2].exp() * size, place[3].exp() * size);
            (score >= sure).then(|| Seen {
                area: [
                    (x + place[0]) * size - wide / 2.0,
                    (y + place[1]) * size - high / 2.0,
                    wide,
                    high,
                ],
                // The first two points are the eyes.
                eyes: ((points[1] + y) * size + (points[3] + y) * size) / 2.0,
                sure: score,
            })
        })
        .collect()
}

/// The surest box of each face. Whole pixels are compared, as `OpenCV` does.
fn one_for_each_face(mut seen: Vec<Seen>) -> Vec<Seen> {
    seen.sort_by(|a, b| b.sure.total_cmp(&a.sure));
    let mut kept: Vec<Seen> = Vec::new();
    for one in seen {
        if kept
            .iter()
            .all(|other| shared(one.area, other.area) <= SAME)
        {
            kept.push(one);
        }
    }
    kept
}

fn shared(a: [f32; 4], b: [f32; 4]) -> f64 {
    let ([ax, ay, aw, ah], [bx, by, bw, bh]) = (
        a.map(|v| f64::from(v).trunc()),
        b.map(|v| f64::from(v).trunc()),
    );
    let both = ((ax + aw).min(bx + bw) - ax.max(bx)).max(0.0)
        * ((ay + ah).min(by + bh) - ay.max(by)).max(0.0);
    both / (aw * ah + bw * bh - both).max(1e-9)
}
