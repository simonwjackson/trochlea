//! One pipeline of GStreamer: a line for the picture and a line for the sound.
//!
//! ```text
//! picture  Source ! parsebin ! queue ! av1parse ! v4l2av1dec ! queue ! appsink
//! sound    Source ! parsebin ! opusdec ! audioconvert ! scaletempo ! ... ! volume ! queue ! pulsesink
//! ```
//!
//! Both are in one pipeline, so they have one clock, and that is the sound's. `docs/player.md` says why each setting is
//! as it is.

use std::{
    fmt,
    ops::Deref,
    sync::{Arc, Mutex, PoisonError},
    time::Duration,
};

use gst::prelude::*;
use trochlea_core::Trouble;
use trochlea_frame::{Frame, Frames};

use crate::{
    decoder::{Decoder, Way},
    messages::Speed,
    picture::frame,
    reader::{Reader, Source},
};

/// The frame on the screen and the two before it stay with the painter, and one waits. The decoder needs so many
/// buffers more, or it runs out.
const HELD_BY_THE_SCREEN: u32 = 4;

const PICTURE: &str = "picture";
const DECODER: &str = "decoder";
const SOUND_OUT: &str = "sound-out";

/// Makes the last element of the sound.
pub type MakeSink = Arc<dyn Fn() -> gst::Element + Send + Sync>;

/// Where the sound goes.
#[derive(Clone, Default)]
pub enum SoundTo {
    /// To the speaker of this computer, or nowhere when it has none.
    #[default]
    Speaker,
    /// Nowhere, at the right speed.
    Nowhere,
    /// Into an element of somebody else, for tests that listen.
    Into(MakeSink),
}

impl fmt::Debug for SoundTo {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Speaker => "Speaker",
            Self::Nowhere => "Nowhere",
            Self::Into(_) => "Into(..)",
        })
    }
}

/// An open reader. Its threads end when this goes.
#[derive(Debug)]
pub(crate) struct Held(Arc<Reader>);

impl Held {
    pub const fn new(reader: Arc<Reader>) -> Self {
        Self(reader)
    }
}

impl Deref for Held {
    type Target = Arc<Reader>;
    fn deref(&self) -> &Arc<Reader> {
        &self.0
    }
}

impl Drop for Held {
    fn drop(&mut self) {
        self.0.close();
    }
}

/// Which part of a pipeline does not work.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Broken {
    Decoder,
    SoundOut,
    Something,
}

/// What a pipeline says by itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Word {
    /// Ready after a start or a jump: the frame of the new place is there.
    Settled,
    /// Both streams are at their end.
    Over,
    Broken(Broken),
}

/// Which frames the screen may see now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Wanted {
    /// The video is on its way to another place. A pipeline gets ready at the start of the video, also when it has to
    /// begin somewhere else, and nobody wants to see the start flash by.
    Nothing,
    /// The video begins at its start.
    FromTheStart,
    /// Only those that came after this jump.
    After(gst::Seqnum),
}

/// Lets frames through to the screen, but none of a place that he has left.
///
/// Every jump has a number. GStreamer writes it on everything that follows the jump, so a frame that was on its way when
/// he jumped still has the old one. The last wish and the frame that waits for the screen change together, under one
/// lock: otherwise an old frame could slip in between.
#[derive(Clone)]
struct Gate {
    frames: Frames,
    wanted: Arc<Mutex<Wanted>>,
}

impl Gate {
    fn new(frames: &Frames, wanted: Wanted) -> Self {
        Self {
            frames: frames.clone(),
            wanted: Arc::new(Mutex::new(wanted)),
        }
    }

    fn want(&self, new: Wanted) {
        let mut wanted = self.wanted.lock().unwrap_or_else(PoisonError::into_inner);
        // A pipeline that nobody wants anything of has no frame that waits. The one there is belongs to the next.
        if *wanted != Wanted::Nothing {
            self.frames.take_back();
        }
        *wanted = new;
    }

    /// `after` is the number of the jump that the frame came after.
    fn show(&self, frame: Frame, after: Option<gst::Seqnum>) -> bool {
        let wanted = self.wanted.lock().unwrap_or_else(PoisonError::into_inner);
        let let_through = match *wanted {
            Wanted::Nothing => false,
            Wanted::FromTheStart => true,
            Wanted::After(jump) => after == Some(jump),
        };
        if let_through {
            self.frames.show(frame);
        }
        let_through
    }
}

/// One running pipeline.
pub(crate) struct Show {
    pipeline: gst::Pipeline,
    gate: Gate,
}

impl fmt::Debug for Show {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Show")
    }
}

fn missing(name: &str) -> Trouble {
    tracing::error!(name, "GStreamer lacks an element");
    Trouble::DoesNotPlay {
        why: format!("GStreamer has no {name}"),
    }
}

fn make(name: &str) -> Result<gst::Element, Trouble> {
    gst::ElementFactory::make(name)
        .build()
        .map_err(|_| missing(name))
}

fn queue(buffers: u32, time: Duration) -> Result<gst::Element, Trouble> {
    let queue = make("queue")?;
    queue.set_property("max-size-buffers", buffers);
    queue.set_property("max-size-bytes", 0_u32);
    queue.set_property("max-size-time", u64::try_from(time.as_nanos()).unwrap_or(0));
    Ok(queue)
}

/// Whatever fails here fails because the elements do not fit together.
fn fits<T, E: fmt::Display>(result: Result<T, E>) -> Result<T, Trouble> {
    result.map_err(|why| {
        tracing::error!(%why, "a pipeline does not fit together");
        Trouble::DoesNotPlay {
            why: "GStreamer cannot put this together".to_owned(),
        }
    })
}

/// What a line takes from a file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Half {
    Picture,
    Sound,
}

/// Leads the stream of one half from the parser on, and everything else to nowhere. Old videos have picture and sound in
/// one file, and each line takes its half.
fn lead(bin: &gst::Bin, parse: &gst::Element, half: Half, to: &gst::Element) {
    let (bin, to) = (bin.downgrade(), to.downgrade());
    parse.connect_pad_added(move |_, pad| {
        let (Some(bin), Some(to)) = (bin.upgrade(), to.upgrade()) else {
            return;
        };
        let caps = pad.current_caps().unwrap_or_else(|| pad.query_caps(None));
        let kind = caps.structure(0).map_or("", |caps| caps.name().as_str());
        let free = to.static_pad("sink").filter(|sink| !sink.is_linked());
        let linked = match free {
            Some(sink) if half == Half::Picture && kind.starts_with("video/") => {
                pad.link(&sink).is_ok()
            }
            Some(sink) if half == Half::Sound && kind.starts_with("audio/") => {
                hear(&bin, pad, kind, &sink).is_some()
            }
            _ => nowhere(pad),
        };
        if !linked {
            gst::element_error!(to, gst::CoreError::Negotiation, ("a stream does not fit"));
        }
    });
}

/// Puts the decoder for a kind of sound between the parser and the rest. Sound is so little work that no chip does it.
fn hear(bin: &gst::Bin, pad: &gst::Pad, kind: &str, to: &gst::Pad) -> Option<()> {
    let decoders: &[&str] = match kind {
        "audio/x-opus" => &["opusdec", "avdec_opus"],
        "audio/mpeg" => &["avdec_aac", "fdkaacdec", "faad"],
        "audio/x-vorbis" => &["vorbisdec", "avdec_vorbis"],
        _ => &[],
    };
    let decode = decoders
        .iter()
        .find_map(|name| gst::ElementFactory::make(name).build().ok())?;
    bin.add(&decode).ok()?;
    decode.static_pad("src")?.link(to).ok()?;
    decode.sync_state_with_parent().ok()?;
    pad.link(&decode.static_pad("sink")?).ok()?;
    Some(())
}

/// Drops everything that comes out here. A sink would hold on to its first buffer until the pipeline plays, and one
/// thread reads both halves of a file: the other half would never come, and the pipeline would never play.
fn nowhere(pad: &gst::Pad) -> bool {
    pad.add_probe(gst::PadProbeType::DATA_DOWNSTREAM, |_, _| {
        gst::PadProbeReturn::Drop
    })
    .is_some()
}

/// What the screen can draw: the decoder's own buffer, or three planes in main memory.
fn drawable(way: Way) -> gst::Caps {
    if way == Way::Processor {
        return gst::Caps::builder("video/x-raw")
            .field("format", "I420")
            .build();
    }
    let shared = || gst::CapsFeatures::new([gst_allocators::CAPS_FEATURE_MEMORY_DMABUF.as_str()]);
    let named = |format: &str| {
        gst::Structure::builder("video/x-raw")
            .field("format", format)
            .build()
    };
    gst::Caps::builder_full()
        .structure_with_features(named("DMA_DRM"), shared())
        .structure_with_features(named("NV12"), shared())
        .build()
}

fn screen(decoder: Decoder, gate: &Gate) -> gst_app::AppSink {
    let by_processor = decoder.way == Way::Processor;
    let sink = gst_app::AppSink::builder()
        .caps(&drawable(decoder.way))
        .enable_last_sample(false)
        .max_buffers(1_u32)
        // A processor that is too slow leaves frames out, so that the picture stays with the sound.
        .qos(by_processor)
        .max_lateness(if by_processor { 20_000_000 } else { -1 })
        .build();
    // The first frame after a jump comes twice: at once, also in a pause, and again when the video goes on.
    let first = Arc::new(Mutex::new(None));
    let last = first.clone();
    let (before, after) = (gate.clone(), gate.clone());
    let place = |sample: &gst::Sample| sample.buffer().and_then(|buffer| buffer.pts());
    let held = |place: &Mutex<Option<gst::ClockTime>>, new| {
        std::mem::replace(
            &mut *place.lock().unwrap_or_else(PoisonError::into_inner),
            new,
        )
    };
    sink.set_callbacks(
        gst_app::AppSinkCallbacks::builder()
            .new_preroll(move |sink| {
                let sample = sink.pull_preroll().map_err(|_| gst::FlowError::Flushing)?;
                let shown = show(&before, &sample, sink)?;
                held(&first, place(&sample).filter(|_| shown));
                Ok(gst::FlowSuccess::Ok)
            })
            .new_sample(move |sink| {
                let sample = sink.pull_sample().map_err(|_| gst::FlowError::Flushing)?;
                let shown = held(&last, None);
                if shown.is_none() || shown != place(&sample) {
                    show(&after, &sample, sink)?;
                }
                Ok(gst::FlowSuccess::Ok)
            })
            // The decoder asks how many buffers the screen keeps, and whether it knows where the planes are.
            .propose_allocation(|_, query| {
                query.add_allocation_meta::<gst_video::VideoMeta>(None);
                query.add_allocation_pool(None::<&gst::BufferPool>, 0, HELD_BY_THE_SCREEN, 0);
                true
            })
            .build(),
    );
    sink
}

/// Hands a frame on with the number of its jump. The sink holds the segment that the frame belongs to, because both come
/// one after another on one thread. Says whether the screen may see it.
fn show(
    gate: &Gate,
    sample: &gst::Sample,
    sink: &gst_app::AppSink,
) -> Result<bool, gst::FlowError> {
    let frame = frame(sample).ok_or(gst::FlowError::NotSupported)?;
    let segment = sink
        .static_pad("sink")
        .and_then(|pad| pad.sticky_event::<gst::event::Segment>(0));
    Ok(gate.show(frame, segment.map(|segment| segment.seqnum())))
}

fn picture_line(reader: &Arc<Reader>, decoder: Decoder, gate: &Gate) -> Result<gst::Bin, Trouble> {
    let bin = gst::Bin::with_name(PICTURE);
    let source: gst::Element = Source::new(reader.clone()).upcast();
    let (parse, parser) = (make("parsebin")?, make(decoder.parser)?);
    let decode = gst::ElementFactory::make(decoder.element)
        .name(DECODER)
        .build()
        .map_err(|_| missing(decoder.element))?;
    if decoder.way == Way::V4l2 {
        decode.set_property_from_str("capture-io-mode", "dmabuf");
    }
    // Two seconds at 60 frames before the decoder. Behind it only two, because more would hold back its buffers.
    let (before, after) = (queue(120, Duration::ZERO)?, queue(2, Duration::ZERO)?);
    let sink = screen(decoder, gate).upcast();
    let mut line = vec![before.clone(), parser, decode, after];
    if decoder.way == Way::Processor {
        // Does nothing when the decoder gives what the screen can draw.
        line.push(make("videoconvert")?);
    }
    line.push(sink);
    fits(bin.add_many([&source, &parse]))?;
    fits(bin.add_many(&line))?;
    fits(source.link(&parse))?;
    fits(gst::Element::link_many(&line))?;
    lead(&bin, &parse, Half::Picture, &before);
    Ok(bin)
}

/// The speaker, when it answers. A computer without one still shows the picture.
fn sound_out(to: &SoundTo) -> Result<gst::Element, Trouble> {
    if let SoundTo::Into(make) = to {
        return Ok(make());
    }
    let names: &[&str] = match to {
        SoundTo::Speaker => &["pulsesink", "alsasink"],
        SoundTo::Nowhere | SoundTo::Into(_) => &[],
    };
    for name in names {
        let Ok(sink) = gst::ElementFactory::make(name).name(SOUND_OUT).build() else {
            continue;
        };
        if sink.has_property("client-name") {
            sink.set_property("client-name", "Trochlea");
        }
        if sink.set_state(gst::State::Ready).is_ok() {
            return Ok(sink);
        }
        let _ = sink.set_state(gst::State::Null);
        tracing::info!(name, "no sound this way");
    }
    let silent = make("fakesink")?;
    silent.set_property("sync", true);
    Ok(silent)
}

fn sound_line(reader: &Arc<Reader>, volume: f64, to: &SoundTo) -> Result<gst::Bin, Trouble> {
    let bin = gst::Bin::with_name("sound");
    let source: gst::Element = Source::new(reader.clone()).upcast();
    let parse = make("parsebin")?;
    let loudness = make("volume")?;
    // The samples themselves are quieter. Nobody's setting in the system changes.
    loudness.set_property("volume", volume.clamp(0.0, 1.0));
    let line = [
        make("audioconvert")?,
        // Keeps the pitch at every speed.
        make("scaletempo")?,
        make("audioconvert")?,
        make("audioresample")?,
        loudness,
        queue(0, Duration::from_secs(2))?,
        sound_out(to)?,
    ];
    fits(bin.add_many([&source, &parse]))?;
    fits(bin.add_many(&line))?;
    fits(source.link(&parse))?;
    fits(gst::Element::link_many(&line))?;
    lead(&bin, &parse, Half::Sound, &line[0]);
    Ok(bin)
}

/// Whose fault an error is.
fn broken(message: &gst::Message) -> Broken {
    let Some(source) = message.src() else {
        return Broken::Something;
    };
    let mut at = Some(source.clone());
    while let Some(object) = at {
        match object.name().as_str() {
            DECODER => return Broken::Decoder,
            SOUND_OUT => return Broken::SoundOut,
            _ => at = object.parent(),
        }
    }
    Broken::Something
}

fn word(message: &gst::Message) -> Option<Word> {
    use gst::MessageView;
    match message.view() {
        MessageView::AsyncDone(_) => Some(Word::Settled),
        MessageView::Eos(_) => Some(Word::Over),
        MessageView::Error(error) => {
            let broken = broken(message);
            tracing::warn!(?broken, error = %error.error(), debug = ?error.debug(), "GStreamer");
            Some(Word::Broken(broken))
        }
        MessageView::Warning(warning) => {
            tracing::debug!(warning = %warning.error(), "GStreamer");
            None
        }
        _ => None,
    }
}

/// What a pipeline is made of.
pub(crate) struct Lines<'a> {
    pub picture: Option<(&'a Arc<Reader>, Decoder)>,
    pub sound: Option<&'a Arc<Reader>>,
    pub sound_to: &'a SoundTo,
    /// From 0 to 1.
    pub volume: f64,
    pub frames: &'a Frames,
    /// It begins at the start of the video, and not only after a jump.
    pub from_the_start: bool,
}

impl Show {
    /// Puts the lines together. Nothing runs yet. `say` is called from GStreamer's threads.
    pub fn build(
        lines: &Lines<'_>,
        say: impl Fn(Word) + Send + Sync + 'static,
    ) -> Result<Self, Trouble> {
        let pipeline = gst::Pipeline::new();
        // From here on an error drops the pipeline, and it has to be at rest then.
        let wanted = if lines.from_the_start {
            Wanted::FromTheStart
        } else {
            Wanted::Nothing
        };
        let gate = Gate::new(lines.frames, wanted);
        let show = Self { pipeline, gate };
        if let Some((reader, decoder)) = lines.picture {
            fits(
                show.pipeline
                    .add(&picture_line(reader, decoder, &show.gate)?),
            )?;
        }
        if let Some(reader) = lines.sound {
            fits(
                show.pipeline
                    .add(&sound_line(reader, lines.volume, lines.sound_to)?),
            )?;
        }
        if let Some(bus) = show.pipeline.bus() {
            bus.set_sync_handler(move |_, message| {
                if let Some(word) = word(message) {
                    say(word);
                }
                gst::BusSyncReply::Drop
            });
        }
        Ok(show)
    }

    fn state(&self, state: gst::State) {
        // What goes wrong here comes on the bus, with its reason.
        let _ = self.pipeline.set_state(state);
    }

    /// Gets ready, or stands still.
    pub fn pause(&self) {
        self.state(gst::State::Paused);
    }

    pub fn play(&self) {
        self.state(gst::State::Playing);
    }

    /// He has left the place where this is. Until the next jump no frame goes to the screen.
    pub fn go_dark(&self) {
        self.gate.want(Wanted::Nothing);
    }

    /// Both streams land on the same moment, so the jump is always exact. With a jump to the next key frame the picture
    /// would be early, and the sound where it was sent.
    pub fn jump(&self, to_ms: u32, speed: Speed) -> bool {
        let number = gst::Seqnum::next();
        // Before the jump begins, so that nothing of the old place comes after this line.
        self.gate.want(Wanted::After(number));
        let jump = gst::event::Seek::builder(
            speed.rate(),
            gst::SeekFlags::FLUSH | gst::SeekFlags::ACCURATE,
            gst::SeekType::Set,
            gst::ClockTime::from_mseconds(to_ms.into()),
            gst::SeekType::Set,
            gst::ClockTime::NONE,
        )
        .seqnum(number)
        .build();
        self.pipeline.send_event(jump)
    }

    /// `None` in the middle of a jump.
    pub fn place(&self) -> Option<u32> {
        let place = self.pipeline.query_position::<gst::ClockTime>()?;
        u32::try_from(place.mseconds()).ok()
    }

    pub fn length(&self) -> Option<u32> {
        let length = self.pipeline.query_duration::<gst::ClockTime>()?;
        u32::try_from(length.mseconds()).ok().filter(|ms| *ms > 0)
    }

    /// Takes the picture out while the sound goes on without a gap. Nothing decodes then.
    pub fn drop_picture(&self) {
        let Some(picture) = self.pipeline.by_name(PICTURE) else {
            return;
        };
        self.go_dark();
        picture.set_locked_state(true);
        let _ = picture.set_state(gst::State::Null);
        let _ = self.pipeline.remove(&picture);
    }
}

impl Drop for Show {
    fn drop(&mut self) {
        self.go_dark();
        if let Some(bus) = self.pipeline.bus() {
            bus.unset_sync_handler();
        }
        self.state(gst::State::Null);
    }
}

#[cfg(test)]
#[path = "gate_tests.rs"]
mod tests;
