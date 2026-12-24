//! The work that waits for the network. Each job has a thread of its own and sends its result as an order.

use std::{
    sync::{Arc, Mutex, PoisonError, mpsc::Sender},
    thread,
};

use trochlea_core::{Trouble, Video, VideoId};
use trochlea_stream::{Address, Picture, Stream};
use trochlea_youtube::{CaptionLine, CaptionTrack, Part};

use crate::{
    choice::choose,
    decoder::{Decoder, Decoders, Way},
    messages::{Open, Quality},
    outside::Sources,
    pipeline::Held,
    reader::{Reader, Reading, Renew},
};

/// A picture that is ready to be decoded.
#[derive(Debug)]
pub(crate) struct PictureLine {
    pub picture: Picture,
    pub decoder: Decoder,
    pub reader: Held,
}

impl PictureLine {
    pub fn by_chip(&self) -> bool {
        self.decoder.way != Way::Processor
    }
}

/// Everything that a pipeline needs.
#[derive(Debug)]
pub(crate) struct Found {
    pub stream: Stream,
    /// Missing when nobody looks.
    pub picture: Option<PictureLine>,
    /// Missing for a silent video.
    pub sound: Option<Held>,
}

/// What came back from a thread.
#[derive(Debug)]
pub(crate) enum Answer {
    Found(Result<Found, Trouble>),
    Picture(Result<PictureLine, Trouble>),
    Parts(Result<Vec<Part>, Trouble>),
    Captions(Result<Vec<CaptionLine>, Trouble>),
}

/// The jobs. A clone is the same.
#[derive(Clone)]
pub(crate) struct Finder {
    pub sources: Arc<dyn Sources>,
    pub decoders: Arc<Decoders>,
    pub reading: Reading,
}

fn nothing_decodes() -> Trouble {
    Trouble::DoesNotPlay {
        why: "nothing here decodes it".to_owned(),
    }
}

impl Finder {
    /// Runs a job on a thread of its own. When nobody waits for the result any more, it is dropped, and that closes
    /// its readers.
    fn start<T: Send + 'static>(
        &self,
        tell: Sender<T>,
        job: impl FnOnce(&Self) -> T + Send + 'static,
    ) {
        let finder = self.clone();
        thread::spawn(move || {
            let _ = tell.send(job(&finder));
        });
    }

    pub fn find<T: Send + 'static>(
        &self,
        open: Open,
        wish: Quality,
        with_picture: bool,
        tell: Sender<T>,
        pack: impl FnOnce(Answer) -> T + Send + 'static,
    ) {
        self.start(tell, move |finder| {
            pack(Answer::Found(finder.found(&open, wish, with_picture)))
        });
    }

    /// Another picture of the same video, without another lookup.
    pub fn picture<T: Send + 'static>(
        &self,
        video: Video,
        stream: Stream,
        wish: Quality,
        tell: Sender<T>,
        pack: impl FnOnce(Answer) -> T + Send + 'static,
    ) {
        self.start(tell, move |finder| {
            pack(Answer::Picture(finder.line(&video, &stream, wish)))
        });
    }

    pub fn parts<T: Send + 'static>(
        &self,
        video: VideoId,
        tell: Sender<T>,
        pack: impl FnOnce(Answer) -> T + Send + 'static,
    ) {
        self.start(tell, move |finder| {
            pack(Answer::Parts(finder.sources.parts(&video)))
        });
    }

    pub fn captions<T: Send + 'static>(
        &self,
        track: CaptionTrack,
        tell: Sender<T>,
        pack: impl FnOnce(Answer) -> T + Send + 'static,
    ) {
        self.start(tell, move |finder| {
            pack(Answer::Captions(finder.sources.captions(&track)))
        });
    }

    fn found(&self, open: &Open, wish: Quality, with_picture: bool) -> Result<Found, Trouble> {
        let stream = self.sources.stream(&open.video.id, open.once_more)?;
        let sound = || {
            let sound = stream.sound.as_ref()?;
            Some(self.reader(&open.video, &stream, &sound.address, sound.id.clone()))
        };
        // Beside each other, because both ask a server that is far away.
        let (picture, sound) = thread::scope(|scope| {
            let sound = scope.spawn(sound);
            let picture = with_picture.then(|| self.line(&open.video, &stream, wish));
            (
                picture,
                sound.join().unwrap_or(Some(Err(Trouble::NotAnswering))),
            )
        });
        Ok(Found {
            picture: picture.transpose()?,
            sound: sound.transpose()?,
            stream,
        })
    }

    fn line(&self, video: &Video, stream: &Stream, wish: Quality) -> Result<PictureLine, Trouble> {
        let (picture, decoder) =
            choose(&stream.pictures, wish, &self.decoders).ok_or_else(nothing_decodes)?;
        tracing::info!(id = %picture.id, lines = picture.lines(), decoder = decoder.element, "the picture");
        Ok(PictureLine {
            reader: self.reader(video, stream, &picture.address, picture.id.clone())?,
            picture: picture.clone(),
            decoder,
        })
    }

    fn reader(
        &self,
        video: &Video,
        stream: &Stream,
        address: &Address,
        format: String,
    ) -> Result<Held, Trouble> {
        let renew = self.renew(video.id.clone(), stream.clone(), format);
        Reader::open(address, video.seconds, self.reading, renew).map(Held::new)
    }

    /// How a reader gets a fresh address of its own format. It remembers which stream its last one came from: when the
    /// other reader has asked since then, there is a newer one already, and that costs no lookup.
    fn renew(&self, video: VideoId, stream: Stream, format: String) -> Renew {
        let (sources, last) = (self.sources.clone(), Mutex::new(stream));
        Arc::new(move || {
            let mut last = last.lock().unwrap_or_else(PoisonError::into_inner);
            let fresh = sources.stream_again(&video, &last)?;
            let address = address_of(&fresh, &format).ok_or_else(|| Trouble::Changed {
                what: "streams: a format is gone".to_owned(),
            })?;
            *last = fresh;
            Ok(address)
        })
    }
}

fn address_of(stream: &Stream, format: &str) -> Option<Address> {
    let picture = stream.pictures.iter().find(|picture| picture.id == format);
    let sound = stream.sound.iter().find(|sound| sound.id == format);
    picture
        .map(|picture| picture.address.clone())
        .or_else(|| sound.map(|sound| sound.address.clone()))
}
