//! Which decoder takes a picture. An element of GStreamer exists only when the chip has the format, so asking for it is
//! the test.

use std::{
    collections::BTreeSet,
    sync::{Mutex, PoisonError},
};

use trochlea_stream::Codec;

/// Who does the work.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) enum Way {
    /// The video chip of an ARM computer, through the kernel.
    V4l2,
    /// The video chip of a desktop, through VA-API.
    Va,
    Processor,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Decoder {
    pub element: &'static str,
    pub parser: &'static str,
    pub way: Way,
}

const fn parser(codec: Codec) -> &'static str {
    match codec {
        Codec::Av1 => "av1parse",
        Codec::Vp9 => "vp9parse",
        Codec::H264 => "h264parse",
    }
}

/// The best first.
const fn elements(codec: Codec) -> [(&'static str, Way); 4] {
    use Way::{Processor, V4l2, Va};
    match codec {
        Codec::Av1 => [
            ("v4l2av1dec", V4l2),
            ("vaav1dec", Va),
            ("dav1ddec", Processor),
            ("av1dec", Processor),
        ],
        Codec::Vp9 => [
            ("v4l2vp9dec", V4l2),
            ("vavp9dec", Va),
            ("avdec_vp9", Processor),
            ("vp9dec", Processor),
        ],
        Codec::H264 => [
            ("v4l2h264dec", V4l2),
            ("vah264dec", Va),
            ("avdec_h264", Processor),
            ("openh264dec", Processor),
        ],
    }
}

/// Which decoders may be used.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Decode {
    #[default]
    Best,
    /// For a screen that cannot take frames from the chip, and for tests.
    OnlyProcessor,
}

/// The decoders of this computer, without those that failed since the app started.
#[derive(Debug)]
pub(crate) struct Decoders {
    failed: Mutex<BTreeSet<&'static str>>,
    exists: fn(&str) -> bool,
}

impl Decoders {
    pub fn of_this_computer(decode: Decode) -> Self {
        let decoders = Self::with(|name| gst::ElementFactory::find(name).is_some());
        if decode == Decode::OnlyProcessor {
            decoders.leave_the_chip();
        }
        decoders
    }

    pub fn with(exists: fn(&str) -> bool) -> Self {
        Self {
            failed: Mutex::default(),
            exists,
        }
    }

    pub fn pick(&self, codec: Codec) -> Option<Decoder> {
        let failed = self.failed.lock().unwrap_or_else(PoisonError::into_inner);
        elements(codec)
            .into_iter()
            .find(|(element, _)| !failed.contains(element) && (self.exists)(element))
            .map(|(element, way)| Decoder {
                element,
                parser: parser(codec),
                way,
            })
    }

    /// This one hangs or breaks off. Another one takes its place, for this run of the app.
    pub fn give_up(&self, decoder: Decoder) {
        tracing::warn!(element = decoder.element, "a decoder does not work here");
        self.failed
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(decoder.element);
    }

    /// The screen cannot draw what the chip decodes.
    pub fn leave_the_chip(&self) {
        let mut failed = self.failed.lock().unwrap_or_else(PoisonError::into_inner);
        for codec in [Codec::Av1, Codec::Vp9, Codec::H264] {
            let chip = elements(codec).into_iter();
            failed.extend(
                chip.filter(|(_, way)| *way != Way::Processor)
                    .map(|(element, _)| element),
            );
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn picked(decoders: &Decoders, codec: Codec) -> Option<&'static str> {
        decoders.pick(codec).map(|decoder| decoder.element)
    }

    #[test]
    fn the_chip_goes_first_and_a_broken_decoder_is_left_out() {
        let phone = Decoders::with(|name| name.starts_with("v4l2") || name == "dav1ddec");
        let first = phone.pick(Codec::Av1).unwrap();
        assert_eq!((first.element, first.way), ("v4l2av1dec", Way::V4l2));
        phone.give_up(first);
        assert_eq!(picked(&phone, Codec::Av1), Some("dav1ddec"));
        assert_eq!(
            picked(&phone, Codec::Vp9),
            Some("v4l2vp9dec"),
            "the others stay"
        );
        phone.leave_the_chip();
        assert_eq!(picked(&phone, Codec::Vp9), None);
    }

    #[test]
    fn a_desktop_without_av1_on_its_chip_decodes_it_with_the_processor() {
        let desktop = Decoders::with(|name| {
            matches!(name, "vah264dec" | "vavp9dec" | "dav1ddec" | "avdec_h264")
        });
        assert_eq!(picked(&desktop, Codec::Av1), Some("dav1ddec"));
        assert_eq!(picked(&desktop, Codec::H264), Some("vah264dec"));
    }
}
