//! What a frame is made of.

use std::{any::Any, fmt, os::fd::RawFd};

/// How the numbers of a picture turn into light. HD video is BT.709, older and smaller video BT.601.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Matrix {
    Bt601,
    Bt709,
    Bt2020,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Colour {
    pub matrix: Matrix,
    /// Black is 0 and not 16. Video from YouTube is not like that.
    pub full_range: bool,
}

/// One plane of a buffer that the decoder shares with the graphics chip.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SharedPlane {
    /// Belongs to the decoder. It is open for as long as the frame lives.
    pub descriptor: RawFd,
    pub offset: u32,
    pub stride: u32,
}

/// One plane in main memory: brightness, or one of the two halves of colour.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Plane {
    pub offset: usize,
    pub stride: usize,
}

/// Where the picture is.
pub enum Pixels {
    /// In a buffer that the chip decoded into. Drawing it copies nothing.
    Shared {
        /// The name of the layout, as the kernel spells it: `NV12`.
        format: u32,
        /// How the chip orders the picture in tiles. Missing when it did not say.
        modifier: Option<u64>,
        planes: Vec<SharedPlane>,
        /// What keeps the buffer from being used again.
        keeps: Box<dyn Any + Send>,
    },
    /// In main memory, because the processor decoded it: Y, U and V, with half the size for U and V (`I420`).
    Memory {
        bytes: Box<dyn AsRef<[u8]> + Send>,
        planes: [Plane; 3],
    },
}

/// One frame. The decoder gets its buffer back when this is dropped.
pub struct Frame {
    pub width: u32,
    pub height: u32,
    pub colour: Colour,
    pub pixels: Pixels,
    /// The place in the video.
    pub at_ms: u64,
}

impl Frame {
    /// The width and height of plane `n` of a frame in main memory.
    #[must_use]
    pub const fn plane_size(&self, n: usize) -> (u32, u32) {
        if n == 0 {
            (self.width, self.height)
        } else {
            (self.width.div_ceil(2), self.height.div_ceil(2))
        }
    }

    /// The rows of plane `n`, when all of them are there.
    #[must_use]
    pub fn plane(&self, n: usize) -> Option<&[u8]> {
        let Pixels::Memory { bytes, planes } = &self.pixels else {
            return None;
        };
        let (width, height) = self.plane_size(n);
        let (width, rows) = (usize::try_from(width).ok()?, usize::try_from(height).ok()?);
        let plane = planes.get(n)?;
        if plane.stride < width || rows == 0 {
            return None;
        }
        // The last row may end with its last pixel.
        let length = plane.stride.checked_mul(rows - 1)?.checked_add(width)?;
        let end = plane.offset.checked_add(length)?;
        (**bytes).as_ref().get(plane.offset..end)
    }
}

impl fmt::Debug for Pixels {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Shared { .. } => "Shared(..)",
            Self::Memory { .. } => "Memory(..)",
        })
    }
}

impl fmt::Debug for Frame {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "Frame({}x{}, {:?}, at {} ms)",
            self.width, self.height, self.pixels, self.at_ms
        )
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn frame(bytes: usize, stride: usize) -> Frame {
        let planes = [(0, stride), (stride * 3, stride), (stride * 5, stride)]
            .map(|(offset, stride)| Plane { offset, stride });
        Frame {
            width: 5,
            height: 3,
            colour: Colour {
                matrix: Matrix::Bt709,
                full_range: false,
            },
            pixels: Pixels::Memory {
                bytes: Box::new(vec![0_u8; bytes]),
                planes,
            },
            at_ms: 0,
        }
    }

    #[test]
    fn an_odd_size_rounds_its_colour_up_and_the_last_row_may_be_short() {
        let frame = frame(8 * 5 + 8 + 3, 8);
        assert_eq!(frame.plane_size(1), (3, 2));
        assert_eq!(frame.plane(0).unwrap().len(), 8 * 2 + 5);
        assert_eq!(frame.plane(2).unwrap().len(), 8 + 3);
    }

    #[test]
    fn a_buffer_that_is_too_small_has_no_plane() {
        assert!(frame(8 * 5 + 8 + 2, 8).plane(2).is_none());
        assert!(frame(1000, 4).plane(0).is_none(), "a row holds its width");
    }
}
