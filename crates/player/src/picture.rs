//! From GStreamer's buffer to our frame, without a copy.

use trochlea_frame::{Colour, Frame, Matrix, Pixels, Plane, SharedPlane};

/// `DRM_FORMAT_MOD_INVALID`: nobody said how the picture is ordered.
const NOT_SAID: u64 = 0x00ff_ffff_ffff_ffff;

fn colour(info: &gst_video::VideoInfo) -> Colour {
    use gst_video::{VideoColorMatrix, VideoColorRange};
    let colours = info.colorimetry();
    let matrix = match colours.matrix() {
        VideoColorMatrix::Bt709 => Matrix::Bt709,
        VideoColorMatrix::Bt601 => Matrix::Bt601,
        VideoColorMatrix::Bt2020 => Matrix::Bt2020,
        // Small video without a word is as television was.
        _ if info.height() < 720 => Matrix::Bt601,
        _ => Matrix::Bt709,
    };
    Colour {
        matrix,
        full_range: colours.range() == VideoColorRange::Range0_255,
    }
}

/// `None` when the buffer is of a kind that nobody asked for.
pub(crate) fn frame(sample: &gst::Sample) -> Option<Frame> {
    let (caps, buffer) = (sample.caps()?, sample.buffer()?);
    let shown_at = sample
        .segment()?
        .downcast_ref::<gst::ClockTime>()?
        .to_stream_time(buffer.pts()?)?;
    let shared = caps
        .features(0)
        .is_some_and(|features| features.contains(gst_allocators::CAPS_FEATURE_MEMORY_DMABUF));
    let (info, pixels) = if shared {
        from_chip(sample, caps, buffer)?
    } else {
        from_memory(sample, caps, buffer)?
    };
    Some(Frame {
        // The size of the picture. The buffer has 1088 rows for 1080.
        width: info.width(),
        height: info.height(),
        colour: colour(&info),
        pixels,
        at_ms: shown_at.mseconds(),
    })
}

fn from_chip(
    sample: &gst::Sample,
    caps: &gst::CapsRef,
    buffer: &gst::BufferRef,
) -> Option<(gst_video::VideoInfo, Pixels)> {
    // Two spellings of the same thing: with the order of the tiles, and without.
    let (info, format, modifier) = match gst_video::VideoInfoDmaDrm::from_caps(caps) {
        Ok(drm) => {
            let modifier = Some(drm.modifier()).filter(|modifier| *modifier != NOT_SAID);
            ((*drm).clone(), drm.fourcc(), modifier)
        }
        Err(_) => {
            let info = gst_video::VideoInfo::from_caps(caps).ok()?;
            let format = gst_video::dma_drm_fourcc_from_format(info.format()).ok()?;
            (info, format, None)
        }
    };
    // Where the planes are says the decoder. They must never be calculated.
    let layout = buffer.meta::<gst_video::VideoMeta>()?;
    let planes: Option<Vec<SharedPlane>> = layout
        .offset()
        .iter()
        .zip(layout.stride())
        .take(usize::try_from(layout.n_planes()).ok()?)
        .map(|(offset, stride)| {
            let (memories, skip) = buffer.find_memory(*offset..*offset + 1)?;
            let memory = buffer.peek_memory(memories.start);
            let shared = memory.downcast_memory_ref::<gst_allocators::DmaBufMemory>()?;
            Some(SharedPlane {
                descriptor: shared.fd(),
                offset: u32::try_from(memory.offset() + skip).ok()?,
                stride: u32::try_from(*stride).ok()?,
            })
        })
        .collect();
    let pixels = Pixels::Shared {
        format,
        modifier,
        planes: planes?,
        keeps: Box::new(sample.clone()),
    };
    Some((info, pixels))
}

fn from_memory(
    sample: &gst::Sample,
    caps: &gst::CapsRef,
    buffer: &gst::BufferRef,
) -> Option<(gst_video::VideoInfo, Pixels)> {
    let info = gst_video::VideoInfo::from_caps(caps).ok()?;
    let plane = |(offset, stride): (&usize, &i32)| {
        Some(Plane {
            offset: *offset,
            stride: usize::try_from(*stride).ok()?,
        })
    };
    let planes: Option<Vec<Plane>> = match buffer.meta::<gst_video::VideoMeta>() {
        Some(layout) => (layout.offset().iter().zip(layout.stride()))
            .map(plane)
            .collect(),
        None => (info.offset().iter().zip(info.stride()))
            .map(plane)
            .collect(),
    };
    let planes: [Plane; 3] = planes?.get(..3)?.try_into().ok()?;
    let bytes = sample.buffer_owned()?.into_mapped_buffer_readable().ok()?;
    let pixels = Pixels::Memory {
        bytes: Box::new(bytes),
        planes,
    };
    Some((info, pixels))
}
