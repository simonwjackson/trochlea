//! One frame of a video, and the way it gets on the screen.
//!
//! The player puts frames into [`Frames`]. The screen takes the newest one and draws it with a [`Painter`], under
//! its own items. A frame from the video chip is never copied: the texture is the decoder's own buffer.
//!
//! Neither side needs to know the other. This crate knows no GStreamer and no toolkit.

mod frame;
mod frames;
mod painter;
mod place;

pub use frame::{Colour, Frame, Matrix, Pixels, Plane, SharedPlane};
pub use frames::{Frames, Next};
pub use painter::{Painter, Unpaintable};
pub use place::{Area, Turn};
