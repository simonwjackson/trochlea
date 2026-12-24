//! Frames that are on their way while he jumps, in the one order that would let an old one through.

use super::*;
use trochlea_frame::{Colour, Matrix, Next, Pixels, Plane};

fn frame(at_ms: u64) -> Frame {
    Frame {
        width: 2,
        height: 2,
        colour: Colour {
            matrix: Matrix::Bt709,
            full_range: false,
        },
        pixels: Pixels::Memory {
            bytes: Box::new([0_u8; 6]),
            planes: [(0, 2), (4, 1), (5, 1)].map(|(offset, stride)| Plane { offset, stride }),
        },
        at_ms,
    }
}

fn waits(frames: &Frames) -> Option<u64> {
    match frames.take() {
        Some(Next::Show(frame)) => Some(frame.at_ms),
        Some(Next::Nothing) | None => None,
    }
}

#[test]
fn a_frame_that_was_on_its_way_when_he_jumped_is_thrown_away() {
    let frames = Frames::new(|| ());
    let (first, second) = (gst::Seqnum::next(), gst::Seqnum::next());
    let gate = Gate::new(&frames, Wanted::FromTheStart);
    assert!(gate.show(frame(0), None));
    gate.want(Wanted::After(first));
    assert_eq!(waits(&frames), None, "it waited for the screen");
    assert!(
        !gate.show(frame(33), None),
        "it was between the decoder and here"
    );
    assert!(gate.show(frame(5000), Some(first)));
    gate.want(Wanted::After(second));
    assert!(!gate.show(frame(5033), Some(first)));
    assert!(gate.show(frame(9000), Some(second)));
    assert_eq!(waits(&frames), Some(9000));
}

#[test]
fn a_pipeline_that_was_replaced_neither_shows_nor_takes_anything() {
    let frames = Frames::new(|| ());
    let jump = gst::Seqnum::next();
    let old = Gate::new(&frames, Wanted::After(jump));
    old.want(Wanted::Nothing);
    let new = Gate::new(&frames, Wanted::FromTheStart);
    assert!(new.show(frame(700), None));
    // The old decoder wakes up at last, and then the old pipeline goes.
    assert!(!old.show(frame(500), Some(jump)));
    old.want(Wanted::Nothing);
    assert_eq!(waits(&frames), Some(700));
}
