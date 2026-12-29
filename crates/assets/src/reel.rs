//! Unpacks a recording little by little, from any second of it on: all of it while the library is prepared,
//! and only what one hears next while a song plays.

use std::io::{ErrorKind, Read, Seek};

use symphonia::core::codecs::audio::{AudioDecoder, AudioDecoderOptions};
use symphonia::core::errors::Error;
use symphonia::core::formats::probe::Hint;
use symphonia::core::formats::{FormatOptions, FormatReader, SeekMode, SeekTo, TrackType};
use symphonia::core::io::{MediaSource, MediaSourceStream};
use symphonia::core::meta::MetadataOptions;
use symphonia::core::units::Time;

use crate::pack::Part;

/// How many frames are a second, and some of them, left and right.
pub type Piece<'a> = (u32, &'a [[f32; 2]]);

pub struct Reel {
    format: Box<dyn FormatReader>,
    decoder: Box<dyn AudioDecoder>,
    track: u32,
    /// So many frames are still dropped until it is where it should begin.
    skips: usize,
    /// What has been unpacked last, as it came and as left and right.
    samples: Vec<f32>,
    frames: Vec<[f32; 2]>,
}

/// Whatever can be read from any place on.
struct Source<T> {
    from: T,
    length: Option<u64>,
}

impl<T: Read> Read for Source<T> {
    fn read(&mut self, bytes: &mut [u8]) -> std::io::Result<usize> {
        self.from.read(bytes)
    }
}

impl<T: Seek> Seek for Source<T> {
    fn seek(&mut self, to: std::io::SeekFrom) -> std::io::Result<u64> {
        self.from.seek(to)
    }
}

impl<T: Read + Seek + Send + Sync> MediaSource for Source<T> {
    fn is_seekable(&self) -> bool {
        self.length.is_some()
    }

    fn byte_len(&self) -> Option<u64> {
        self.length
    }
}

impl Reel {
    /// `ending` is how the name of its file ends, which says how it is packed.
    pub fn open(file: std::fs::File, ending: &str) -> Result<Self, String> {
        let length = file.metadata().ok().map(|it| it.len());
        Self::of(Source { from: file, length }, ending)
    }

    /// The same for one that lies in a pack.
    pub fn part(part: Part, ending: &str) -> Result<Self, String> {
        let length = Some(part.length());
        Self::of(Source { from: part, length }, ending)
    }

    fn of(source: impl MediaSource + 'static, ending: &str) -> Result<Self, String> {
        let stream = MediaSourceStream::new(Box::new(source), Default::default());
        let mut hint = Hint::new();
        hint.with_extension(ending);
        let format = symphonia::default::get_probe()
            .probe(&hint, stream, FormatOptions::default(), MetadataOptions::default())
            .map_err(|error| error.to_string())?;
        let track = format.default_track(TrackType::Audio).ok_or("no sound in it")?;
        let known = track.codec_params.as_ref().and_then(|it| it.audio()).ok_or("an unknown kind of sound")?;
        let decoder = symphonia::default::get_codecs()
            .make_audio_decoder(known, &AudioDecoderOptions::default())
            .map_err(|error| error.to_string())?;
        let track = track.id;
        Ok(Self { format, decoder, track, skips: 0, samples: Vec::new(), frames: Vec::new() })
    }

    /// Goes to that second of it.
    pub fn turn_to(&mut self, second: f32) -> Result<(), String> {
        let time = Time::try_from_secs_f64(f64::from(second.max(0.0))).ok_or("there is no such second")?;
        let there = self.format.seek(SeekMode::Accurate, SeekTo::Time { time, track_id: Some(self.track) });
        let there = there.map_err(|error| error.to_string())?;
        self.decoder.reset();
        // It begins a little earlier, so that nothing is missing where one hears it first.
        self.skips = there.required_ts.duration_from(there.actual_ts).map_or(0, |it| it.get() as usize);
        Ok(())
    }

    /// The next piece of it. At its end there is none.
    pub fn unpack(&mut self) -> Result<Option<Piece<'_>>, String> {
        loop {
            let packet = match self.format.next_packet() {
                Ok(Some(packet)) => packet,
                Ok(None) => return Ok(None),
                Err(Error::IoError(error)) if error.kind() == ErrorKind::UnexpectedEof => return Ok(None),
                Err(error) => return Err(error.to_string()),
            };
            if packet.track_id != self.track {
                continue;
            }
            let decoded = match self.decoder.decode(&packet) {
                Ok(decoded) => decoded,
                // A damaged piece in the middle costs a few milliseconds.
                Err(Error::DecodeError(_)) => continue,
                Err(error) => return Err(error.to_string()),
            };
            let (channels, rate) = (decoded.num_planes(), decoded.spec().rate());
            decoded.copy_to_vec_interleaved(&mut self.samples);
            let all = self.samples.chunks_exact(channels.max(1)).map(|it| [it[0], it[usize::from(channels > 1)]]);
            let count = all.len();
            self.frames.clear();
            self.frames.extend(all.skip(self.skips));
            self.skips = self.skips.saturating_sub(count);
            if !self.frames.is_empty() {
                return Ok(Some((rate, &self.frames)));
            }
        }
    }
}
