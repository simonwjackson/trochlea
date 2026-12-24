//! A picture in memory, from a file and back.

use std::{fs, io::Cursor, path::Path};

use image::{ExtendedColorType, ImageFormat, ImageReader, codecs::jpeg::JpegEncoder};
use trochlea_core::Trouble;

const QUALITY: u8 = 90;
/// A picture of YouTube has 1280 x 720. A file that says it has more than this is broken or bad.
const LARGEST: u32 = 8192;

/// Red, green and blue for each pixel, line by line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Photo {
    pub width: usize,
    pub height: usize,
    pub pixels: Vec<[u8; 3]>,
}

/// One number for each pixel.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Plane {
    pub width: usize,
    pub height: usize,
    pub values: Vec<f32>,
}

impl Plane {
    pub fn like(&self, values: Vec<f32>) -> Self {
        debug_assert_eq!(values.len(), self.values.len());
        Self {
            width: self.width,
            height: self.height,
            values,
        }
    }

    pub fn map(&self, change: impl Fn(f32) -> f32) -> Self {
        self.like(self.values.iter().map(|value| change(*value)).collect())
    }

    /// Changes every value, with the value of another plane at the same place.
    pub fn with(&self, other: &Self, join: impl Fn(f32, f32) -> f32) -> Self {
        self.like(
            self.values
                .iter()
                .zip(&other.values)
                .map(|(a, b)| join(*a, *b))
                .collect(),
        )
    }
}

/// Rounds down, as a cast in numpy does, and stays between 0 and 255.
pub(crate) const fn byte(value: f32) -> u8 {
    value as u8
}

impl Photo {
    pub fn read(file: &Path) -> Result<Self, Trouble> {
        let bytes = fs::read(file).map_err(|error| Trouble::Disk {
            why: error.to_string(),
        })?;
        let bad = |_| Trouble::Changed {
            what: "picture: not a JPEG".to_owned(),
        };
        let mut reader = ImageReader::with_format(Cursor::new(bytes), ImageFormat::Jpeg);
        let mut limits = image::Limits::default();
        limits.max_image_width = Some(LARGEST);
        limits.max_image_height = Some(LARGEST);
        reader.limits(limits);
        let picture = reader.decode().map_err(bad)?.into_rgb8();
        let (width, height) = (picture.width() as usize, picture.height() as usize);
        let (pixels, _) = picture.as_raw().as_chunks::<3>();
        Ok(Self {
            width,
            height,
            pixels: pixels.to_vec(),
        })
    }

    pub fn write(&self, file: &Path) -> Result<(), Trouble> {
        let disk = |why: String| Trouble::Disk { why };
        let mut bytes = Vec::new();
        let size = |length: usize| u32::try_from(length).map_err(|error| disk(error.to_string()));
        JpegEncoder::new_with_quality(&mut bytes, QUALITY)
            .encode(
                self.pixels.as_flattened(),
                size(self.width)?,
                size(self.height)?,
                ExtendedColorType::Rgb8,
            )
            .map_err(|error| disk(error.to_string()))?;
        fs::write(file, bytes).map_err(|error| disk(error.to_string()))
    }

    /// One colour as numbers from 0 to 255: 0 is red, 1 green, 2 blue.
    pub fn channel(&self, n: usize) -> Plane {
        let values = self
            .pixels
            .iter()
            .map(|pixel| f32::from(pixel[n]))
            .collect();
        Plane {
            width: self.width,
            height: self.height,
            values,
        }
    }

    pub fn from_channels(channels: &[Plane; 3], to_byte: impl Fn(f32) -> u8) -> Self {
        let [red, green, blue] = channels;
        let pixels = red
            .values
            .iter()
            .zip(&green.values)
            .zip(&blue.values)
            .map(|((r, g), b)| [to_byte(*r), to_byte(*g), to_byte(*b)])
            .collect();
        Self {
            width: red.width,
            height: red.height,
            pixels,
        }
    }

    /// Lightness as OpenCV counts it, in whole numbers.
    pub fn grey(&self) -> Plane {
        let grey = |[r, g, b]: &[u8; 3]| {
            (f32::from(*r) * 0.299 + f32::from(*g) * 0.587 + f32::from(*b) * 0.114).round()
        };
        Plane {
            width: self.width,
            height: self.height,
            values: self.pixels.iter().map(grey).collect(),
        }
    }
}
