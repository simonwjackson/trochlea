//! Reads the pictures and makes them as small as the page needs them, apart from the window's thread.

use image::{RgbImage, imageops::FilterType};

use super::File;
use crate::apart::Apart;

/// A picture that some page needs, and how many pixels wide at most.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Want {
    pub file: File,
    pub width: u32,
}

/// What came of it.
#[derive(Debug)]
pub(crate) struct Got {
    pub want: Want,
    /// Nothing when there is no such file, or no picture in it: then the page goes on without.
    pub picture: Option<RgbImage>,
}

#[derive(Debug)]
pub(crate) struct Album {
    apart: Apart<Want, Got>,
    /// What was asked for and is not there yet. The same again is no new question.
    asked: Vec<Want>,
}

fn read(want: Want) -> Got {
    let picture = match image::open(want.file.as_path()) {
        Ok(picture) => Some(smaller(picture.into_rgb8(), want.width)),
        Err(error) => {
            tracing::warn!(%error, "a picture cannot be read");
            None
        }
    };
    Got { want, picture }
}

/// A file that is only a little larger than needed stays as it is: the chip does the rest.
fn smaller(picture: RgbImage, width: u32) -> RgbImage {
    let (whole, height) = picture.dimensions();
    if whole <= width + width / 4 {
        return picture;
    }
    #[allow(clippy::cast_possible_truncation)] // It gets smaller.
    let height = (u64::from(height) * u64::from(width)).div_ceil(u64::from(whole)) as u32;
    image::imageops::resize(&picture, width, height.max(1), FilterType::Triangle)
}

impl Album {
    /// `wake` is called on another thread, when a picture is there.
    pub fn new(wake: impl Fn() + Send + 'static) -> Self {
        Self {
            apart: Apart::new("pictures", read, wake),
            asked: Vec::new(),
        }
    }

    /// Everything that is missing now, what he looks at first. What nobody needs any more is not read.
    pub fn ask(&mut self, wants: Vec<Want>) {
        if wants.iter().all(|want| self.asked.contains(want)) {
            return;
        }
        self.apart.ask(wants.clone());
        self.asked = wants;
    }

    pub fn take(&mut self) -> Vec<Got> {
        let got = self.apart.take();
        self.asked
            .retain(|want| got.iter().all(|got| got.want != *want));
        got
    }

    /// Waits until every picture is there. False when there was nothing to wait for. For tests: the window never waits.
    pub fn rest(&self) -> bool {
        self.apart.rest();
        !self.asked.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgb;
    use std::sync::Arc;

    #[test]
    fn a_picture_gets_as_small_as_it_is_shown_and_never_larger() {
        let picture = RgbImage::from_pixel(1280, 720, Rgb([10, 20, 30]));
        assert_eq!(smaller(picture.clone(), 540).dimensions(), (540, 304));
        assert_eq!(smaller(picture.clone(), 1100).dimensions(), (1280, 720));
        assert_eq!(smaller(picture, 3000).dimensions(), (1280, 720));
    }

    #[test]
    fn a_file_that_is_not_there_is_an_answer_too() {
        let mut album = Album::new(|| {});
        let want = Want {
            file: Arc::new("/nowhere/night.jpg".into()),
            width: 100,
        };
        album.ask(vec![want.clone()]);
        album.rest();
        let got = album.take();
        assert!(got.len() == 1 && got[0].want == want && got[0].picture.is_none());
        assert!(!album.rest(), "nothing is on its way any more");
    }
}
