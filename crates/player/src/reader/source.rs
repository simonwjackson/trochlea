//! The reader as a source of GStreamer. A demuxer pulls from it wherever it likes, and a jump interrupts a pull that
//! waits for the network.

use std::sync::Arc;

use gst::glib;
use gst_app::gst_base::{self, prelude::BaseSrcExt};

use super::Reader;

mod inner {
    use std::sync::{Arc, OnceLock};

    use gst::glib;
    use gst_app::gst_base::{self, prelude::BaseSrcExt, subclass::prelude::*};

    use super::super::{Got, Reader};

    /// More than this at once is not asked for, so that a jump never waits for a large copy.
    pub(super) const AT_ONCE: u32 = 1 << 20;

    #[derive(Debug, Default)]
    pub struct Source {
        pub(super) reader: OnceLock<Arc<Reader>>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for Source {
        const NAME: &'static str = "TrochleaSource";
        type Type = super::Source;
        type ParentType = gst_base::BaseSrc;
    }

    impl ObjectImpl for Source {
        fn constructed(&self) {
            self.parent_constructed();
            self.obj().set_format(gst::Format::Bytes);
        }
    }

    impl GstObjectImpl for Source {}

    impl ElementImpl for Source {
        fn metadata() -> Option<&'static gst::subclass::ElementMetadata> {
            static ABOUT: OnceLock<gst::subclass::ElementMetadata> = OnceLock::new();
            Some(ABOUT.get_or_init(|| {
                gst::subclass::ElementMetadata::new(
                    "Pieces of a stream",
                    "Source/Network",
                    "Reads a stream in pieces",
                    "Trochlea",
                )
            }))
        }

        fn pad_templates() -> &'static [gst::PadTemplate] {
            static PADS: OnceLock<Vec<gst::PadTemplate>> = OnceLock::new();
            PADS.get_or_init(|| {
                gst::PadTemplate::new(
                    "src",
                    gst::PadDirection::Src,
                    gst::PadPresence::Always,
                    &gst::Caps::new_any(),
                )
                .into_iter()
                .collect()
            })
        }
    }

    impl BaseSrcImpl for Source {
        fn start(&self) -> Result<(), gst::ErrorMessage> {
            Ok(())
        }

        fn stop(&self) -> Result<(), gst::ErrorMessage> {
            Ok(())
        }

        fn is_seekable(&self) -> bool {
            true
        }

        fn size(&self) -> Option<u64> {
            self.reader.get().map(|reader| reader.length())
        }

        fn create(
            &self,
            offset: u64,
            _: Option<&mut gst::BufferRef>,
            length: u32,
        ) -> Result<gst_base::subclass::base_src::CreateSuccess, gst::FlowError> {
            let reader = self.reader.get().ok_or(gst::FlowError::NotNegotiated)?;
            // A demuxer that pulls wants exactly what it asked for, or less only at the end.
            match reader.read(offset, usize::try_from(length).unwrap_or(usize::MAX)) {
                Got::Interrupted => Err(gst::FlowError::Flushing),
                Got::Bytes(bytes) if bytes.is_empty() => Err(gst::FlowError::Eos),
                Got::Bytes(bytes) => {
                    let end = offset + bytes.len() as u64;
                    let mut buffer = gst::Buffer::from_mut_slice(bytes);
                    if let Some(buffer) = buffer.get_mut() {
                        buffer.set_offset(offset);
                        buffer.set_offset_end(end);
                    }
                    Ok(gst_base::subclass::base_src::CreateSuccess::NewBuffer(
                        buffer,
                    ))
                }
            }
        }

        fn unlock(&self) -> Result<(), gst::ErrorMessage> {
            if let Some(reader) = self.reader.get() {
                reader.interrupt();
            }
            Ok(())
        }

        fn unlock_stop(&self) -> Result<(), gst::ErrorMessage> {
            if let Some(reader) = self.reader.get() {
                reader.go_on();
            }
            Ok(())
        }
    }
}

glib::wrapper! {
    pub struct Source(ObjectSubclass<inner::Source>) @extends gst_base::BaseSrc, gst::Element, gst::Object;
}

impl Source {
    pub(crate) fn new(reader: Arc<Reader>) -> Self {
        use gst::subclass::prelude::ObjectSubclassIsExt;
        let source: Self = glib::Object::new();
        source.set_blocksize(inner::AT_ONCE);
        // A new one has none yet.
        let _ = source.imp().reader.set(reader);
        source
    }
}
