//! Which of the pictures of a video plays. Pure.

use trochlea_stream::Picture;

use crate::{
    decoder::{Decoder, Decoders, Way},
    messages::Quality,
};

/// The sharpest picture within the wish. Of those that are equally sharp, the smallest that the chip decodes: AV1, VP9,
/// H.264. When the chip decodes none of them, the processor takes the smallest.
pub(crate) fn choose<'a>(
    pictures: &'a [Picture],
    wish: Quality,
    decoders: &Decoders,
) -> Option<(&'a Picture, Decoder)> {
    let playable = || {
        pictures
            .iter()
            .filter_map(|picture| Some((picture, decoders.pick(picture.codec)?)))
    };
    let lines = playable()
        .map(|(picture, _)| picture.lines())
        .filter(|lines| *lines <= wish.lines)
        .max()
        // Nothing is that small. Then the smallest there is.
        .or_else(|| playable().map(|(picture, _)| picture.lines()).min())?;
    playable()
        .filter(|(picture, _)| picture.lines() == lines)
        .min_by_key(|(picture, decoder)| {
            let by_processor = decoder.way == Way::Processor;
            (by_processor, picture.codec, u32::MAX - picture.frames)
        })
}

/// Every sharpness that can be chosen, the sharpest first.
pub(crate) fn lines(pictures: &[Picture], decoders: &Decoders) -> Vec<u32> {
    let mut lines: Vec<u32> = pictures
        .iter()
        .filter(|picture| decoders.pick(picture.codec).is_some())
        .map(Picture::lines)
        .collect();
    lines.sort_unstable_by(|a, b| b.cmp(a));
    lines.dedup();
    lines
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
#[path = "choice_tests.rs"]
mod tests;
