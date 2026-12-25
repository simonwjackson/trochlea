//! One picture, from its file to the four copies and what the layout must know.

use std::path::Path;

use serde::{Deserialize, Serialize};
use trochlea_core::Trouble;

use crate::{
    area::{Area, Face},
    filter::photo_by_area,
    finder::Finder,
    grade::{glow, gone, lit, night},
    matters::{detail, matters},
    photo::Photo,
    room::{Sides, allowed, continued, contrast, wanted, without_bars},
};

/// How sure the model must be about a face in a thumbnail, and in a moment, which is small and moves.
const SURE: f32 = 0.7;
const SURE_IN_A_MOMENT: f32 = 0.8;
/// Smaller faces of a moment get no lamp.
const FACE_OF_A_MOMENT: f64 = 0.2;

/// What the layout must know about a picture. All places are parts of `size`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Known {
    /// Width and height of the copies, in pixels.
    pub size: (u32, u32),
    /// The largest first.
    pub faces: Vec<Face>,
    /// From top to bottom.
    pub words: Vec<Area>,
    /// The middle of the busiest part, for a picture without a face.
    pub middle: (f64, f64),
    /// Where the picture itself lies, without the margin that its words got.
    pub own: Area,
    /// How much each part of a grid of 32 x 18 matters, from 0 to 99, line by line.
    pub matters: Vec<u8>,
}

/// What the strip of moments must know about one.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MomentKnown {
    pub face: Option<Area>,
    pub contrast: f32,
    /// The moment as 8 x 5 pixels, to see whether two look the same.
    pub look: Vec<[u8; 3]>,
}

impl Finder {
    /// Reads a thumbnail and writes `night.jpg`, `lit.jpg`, `gone.jpg` and `glow.jpg` into the folder `out`.
    ///
    /// # Errors
    /// [`Trouble::Disk`] when a file cannot be read or written, [`Trouble::Changed`] when it is no JPEG.
    pub fn prepare(&self, picture: &Path, out: &Path) -> Result<Known, Trouble> {
        let photo = without_bars(Photo::read(picture)?);
        let words = self.words(&photo)?;
        let faces = self.faces(&photo, SURE)?;
        let face_areas: Vec<Area> = faces.iter().map(|face| face.area).collect();
        let room = allowed(&photo, wanted(&words, &face_areas), &words);
        let middle = detail(&photo);
        let photo = continued(photo, room, &words);

        // Everything was found in the picture alone. Now it lies in the larger one.
        let known = Known {
            size: (
                u32::try_from(photo.width).unwrap_or(u32::MAX),
                u32::try_from(photo.height).unwrap_or(u32::MAX),
            ),
            faces: faces
                .into_iter()
                .map(|face| Face {
                    area: moved(face.area, room),
                    eyes: down(face.eyes, room),
                })
                .collect(),
            words: words.into_iter().map(|word| moved(word, room)).collect(),
            middle: (across(middle.0, room), down(middle.1, room)),
            own: moved(
                Area {
                    left: 0.0,
                    top: 0.0,
                    right: 1.0,
                    bottom: 1.0,
                },
                room,
            ),
            matters: Vec::new(),
        };
        let face_areas: Vec<Area> = known.faces.iter().map(|face| face.area).collect();
        let (dark, bright) = (night(&photo, &face_areas, known.middle), lit(&photo));
        dark.write(&out.join("night.jpg"))?;
        bright.write(&out.join("lit.jpg"))?;
        gone(&dark).write(&out.join("gone.jpg"))?;
        glow(&bright).write(&out.join("glow.jpg"))?;
        Ok(Known {
            matters: matters(&photo, &face_areas, &known.words),
            ..known
        })
    }

    /// Writes the night copy of a moment.
    ///
    /// # Errors
    /// As for [`Finder::prepare`].
    pub fn prepare_moment(
        &self,
        picture: &Path,
        night_copy: &Path,
    ) -> Result<MomentKnown, Trouble> {
        let photo = Photo::read(picture)?;
        let faces: Vec<Area> = self
            .faces(&photo, SURE_IN_A_MOMENT)?
            .into_iter()
            .map(|face| face.area)
            .collect();
        let large: Vec<Area> = faces
            .iter()
            .filter(|face| face.height() >= FACE_OF_A_MOMENT)
            .copied()
            .collect();
        night(&photo, &large, (0.5, 0.5)).write(night_copy)?;
        Ok(MomentKnown {
            face: faces.first().copied(),
            contrast: contrast(&photo),
            look: photo_by_area(&photo, 8, 5).pixels,
        })
    }
}

fn across(x: f64, room: Sides) -> f64 {
    (x + room.left) / (1.0 + room.left + room.right)
}

fn down(y: f64, room: Sides) -> f64 {
    (y + room.top) / (1.0 + room.top + room.bottom)
}

fn moved(area: Area, room: Sides) -> Area {
    Area {
        left: across(area.left, room),
        top: down(area.top, room),
        right: across(area.right, room),
        bottom: down(area.bottom, room),
    }
}
