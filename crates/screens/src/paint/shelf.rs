//! Pictures that were read already. The light goes back and forth between a few of them.

use std::{path::Path, sync::Arc};

use image::RgbImage;

/// Each picture has about 2.8 MB. A page of twelve needs two for each.
const MOST: usize = 28;

#[derive(Debug, Default)]
pub(crate) struct Shelf(Vec<(std::path::PathBuf, Arc<RgbImage>)>);

impl Shelf {
    /// Reads a picture, or finds it. Nothing when there is no such file, or no picture in it: then the page goes on without.
    pub fn get(&mut self, file: &Path) -> Option<Arc<RgbImage>> {
        if let Some(place) = self.0.iter().position(|(path, _)| path == file) {
            let found = self.0.remove(place);
            let picture = found.1.clone();
            self.0.push(found);
            return Some(picture);
        }
        let picture = match image::open(file) {
            Ok(picture) => Arc::new(picture.into_rgb8()),
            Err(error) => {
                tracing::warn!(%error, "a picture cannot be read");
                return None;
            }
        };
        if self.0.len() >= MOST {
            self.0.remove(0);
        }
        self.0.push((file.to_owned(), picture.clone()));
        Some(picture)
    }
}
