//! The two small models: `YuNet` finds faces, `PP-OCRv3` finds words.
//!
//! Both are part of the program and run in it, through `rten`, which is written in Rust and has fast code for ARM and
//! x86-64. The input and the reading of the answers follow `OpenCV`, which the design guide used.

use rten::{Model, NodeId};
use rten_tensor::{NdTensor, Tensor, prelude::*};
use trochlea_core::Trouble;

use crate::photo::Photo;

static FACES: &[u8] = include_bytes!("../models/faces.onnx");
static WORDS: &[u8] = include_bytes!("../models/words.onnx");

/// Finds faces and words. Loading takes a moment, so one is enough for all pictures of a night.
pub struct Finder {
    pub(crate) faces: Loaded,
    pub(crate) words: Loaded,
}

impl std::fmt::Debug for Finder {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Finder").finish_non_exhaustive()
    }
}

impl Finder {
    /// # Errors
    /// Never with the models of this program. They are read once more by its tests.
    pub fn new() -> Result<Self, Trouble> {
        Ok(Self {
            faces: Loaded::new(FACES)?,
            words: Loaded::new(WORDS)?,
        })
    }
}

pub(crate) struct Loaded {
    model: Model,
    input: NodeId,
}

/// The program itself is broken. There is nothing to wait for and nothing to ask.
fn broken(error: &impl std::fmt::Display) -> Trouble {
    Trouble::Changed {
        what: format!("picture model: {error}"),
    }
}

impl Loaded {
    fn new(bytes: &'static [u8]) -> Result<Self, Trouble> {
        let model = Model::load_static_slice(bytes).map_err(|error| broken(&error))?;
        let input = *model
            .input_ids()
            .first()
            .ok_or_else(|| broken(&"no input"))?;
        Ok(Self { model, input })
    }

    /// Runs the model on a picture, each colour made smaller and moved as it was trained: blue, green, red.
    pub fn run<const N: usize>(
        &self,
        photo: &Photo,
        less: [f32; 3],
        scale: f32,
        outputs: [&str; N],
    ) -> Result<[Vec<f32>; N], Trouble> {
        let mut values = Vec::with_capacity(3 * photo.pixels.len());
        for (channel, less) in [2, 1, 0].into_iter().zip(less) {
            values.extend(
                photo
                    .pixels
                    .iter()
                    .map(|pixel| (f32::from(pixel[channel]) - less) * scale),
            );
        }
        let input = NdTensor::from_data([1, 3, photo.height, photo.width], values);
        let mut ids = Vec::with_capacity(N);
        for name in outputs {
            ids.push(self.model.node_id(name).map_err(|error| broken(&error))?);
        }
        let answers = self
            .model
            .run(vec![(self.input, input.view().into())], &ids, None)
            .map_err(|error| broken(&error))?;
        let mut read = Vec::with_capacity(N);
        for answer in answers {
            let answer: Tensor<f32> = answer.try_into().map_err(|error| broken(&error))?;
            read.push(answer.to_vec());
        }
        read.try_into()
            .map_err(|_| broken(&"another number of answers"))
    }
}
