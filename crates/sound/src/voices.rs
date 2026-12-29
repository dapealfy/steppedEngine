//! Sounds from the library: those that go on and are read from the disk little
//! by little, and short ones that are kept in memory.

use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};

use kira::Frame;
use kira::info::Info;
use kira::sound::{Sound, SoundData};
use rtrb::{Consumer, Producer, RingBuffer};
use studio_assets::Pack;
use studio_assets::sounds::SoundIndex;

use crate::ears::{Ears, Placing, Wishes};

/// Seconds that are read ahead.
const AHEAD: f32 = 1.2;

/// A smooth curve through four samples, from the second to the third.
pub fn curve([a, b, c, d]: [f32; 4], t: f32) -> f32 {
    let square = a - 2.5 * b + 2.0 * c - 0.5 * d;
    let cube = 0.5 * (d - a) + 1.5 * (b - c);
    ((cube * t + square) * t + 0.5 * (c - a)) * t + b
}

/// Reads a sound between its samples.
#[derive(Default)]
pub struct Between {
    last: [[f32; 2]; 4],
    share: f32,
}

impl Between {
    pub fn next(&mut self, step: f32, mut more: impl FnMut() -> [f32; 2]) -> Frame {
        self.share += step;
        while self.share >= 1.0 {
            self.share -= 1.0;
            self.last.rotate_left(1);
            self.last[3] = more();
        }
        let [left, right] = [0, 1].map(|side| curve(self.last.map(|it| it[side]), self.share));
        Frame::new(left, right)
    }
}

/// How the numbers of a recording become samples.
#[derive(Clone, Copy, Debug)]
pub struct Format {
    pub rate: f32,
    pub stereo: bool,
    pub gain: f32,
}

impl Format {
    pub fn new(rate: u32, channels: u32, gain: f32) -> Self {
        Self { rate: rate as f32, stereo: channels > 1, gain: gain / 32_768.0 }
    }

    /// The next frame out of single numbers. What is missing is silence.
    fn frame(self, mut next: impl FnMut() -> Option<i16>) -> [f32; 2] {
        let mut sample = || f32::from(next().unwrap_or(0)) * self.gain;
        let left = sample();
        [left, if self.stereo { sample() } else { left }]
    }
}

/// How far an endless sound has got, in frames, for whoever moves to it.
#[derive(Debug)]
pub struct Played(AtomicU32);

/// Nobody has heard anything of it yet.
impl Default for Played {
    fn default() -> Self {
        Self(AtomicU32::new(Self::SILENT))
    }
}

impl Played {
    const SILENT: u32 = u32::MAX;

    /// In frames, while anybody hears it.
    pub fn frames(&self) -> Option<u32> {
        Some(self.0.load(Relaxed)).filter(|&it| it != Self::SILENT)
    }

    pub fn tell(&self, frames: u32) {
        self.0.store(frames, Relaxed);
    }
}

/// A sound that goes on for as long as somebody holds its placing.
pub struct Endless {
    samples: Consumer<i16>,
    /// The next frame, and how many there are.
    at: u32,
    count: u32,
    played: Arc<Played>,
    format: Format,
    between: Between,
    ears: Ears,
    placing: Arc<Wishes<5>>,
}

impl Sound for Endless {
    fn process(&mut self, out: &mut [Frame], dt: f64, _: &Info) {
        let wanted = Placing::from_numbers(self.placing.get());
        if !self.ears.hear(&wanted) {
            self.played.tell(Played::SILENT);
            return;
        }
        let dt = dt as f32;
        let step = self.format.rate * wanted.pitch.clamp(0.2, 4.0) * dt;
        let needed = (out.len() as f32 * step) as usize + 2;
        if self.samples.slots() < needed * if self.format.stereo { 2 } else { 1 } {
            // The disk is late. It begins anew once there is enough again.
            self.ears = Ears::default();
            return;
        }
        for frame in &mut *out {
            *frame = self.between.next(step, || {
                self.at += 1;
                self.format.frame(|| self.samples.pop().ok())
            });
        }
        self.at %= self.count;
        self.played.tell(self.at);
        self.ears.place(out, &wanted, dt, true);
    }

    fn finished(&self) -> bool {
        Arc::strong_count(&self.placing) == 1
    }
}

/// A short sound, from its beginning to its end.
pub struct Once {
    samples: Arc<[i16]>,
    at: usize,
    format: Format,
    between: Between,
    ears: Ears,
    placing: Arc<Wishes<5>>,
}

impl Once {
    pub fn new(samples: Arc<[i16]>, format: Format, placing: Arc<Wishes<5>>) -> Self {
        Self { samples, at: 0, format, between: Between::default(), ears: Ears::default(), placing }
    }
}

impl Sound for Once {
    fn process(&mut self, out: &mut [Frame], dt: f64, _: &Info) {
        let wanted = Placing::from_numbers(self.placing.get());
        let dt = dt as f32;
        let step = self.format.rate * wanted.pitch.clamp(0.2, 4.0) * dt;
        for frame in &mut *out {
            *frame = self.between.next(step, || {
                self.format.frame(|| {
                    self.at += 1;
                    self.samples.get(self.at - 1).copied()
                })
            });
        }
        // It goes on in silence too, or it would come late.
        if self.ears.hear(&wanted) {
            self.ears.place(out, &wanted, dt, false);
        } else {
            out.fill(Frame::ZERO);
        }
    }

    fn finished(&self) -> bool {
        // A few more for what the curve and the far ear have yet to say.
        self.at > self.samples.len() + 64
    }
}

/// A recording of the story: once, or round and round, for as long as somebody holds its
/// wishes. Those are its placing, and how many seconds after its beginning it should be.
pub struct Tale {
    samples: Arc<[i16]>,
    /// The next frame.
    at: usize,
    format: Format,
    circle: bool,
    between: Between,
    ears: Ears,
    wishes: Arc<Wishes<6>>,
    silent: bool,
}

/// So many seconds a recording may be ahead of the picture or behind it.
const APART: f32 = 0.22;

impl Tale {
    pub fn new(samples: Arc<[i16]>, format: Format, circle: bool, wishes: Arc<Wishes<6>>) -> Self {
        Self { samples, at: 0, format, circle, between: Between::default(), ears: Ears::default(), wishes, silent: false }
    }

    fn frames(&self) -> usize {
        self.samples.len() / if self.format.stereo { 2 } else { 1 }
    }
}

impl Sound for Tale {
    fn process(&mut self, out: &mut [Frame], dt: f64, _: &Info) {
        let [level, side, width, clear, pitch, since] = self.wishes.get();
        let wanted = Placing::from_numbers([level, side, width, clear, pitch]);
        let (dt, frames) = (dt as f32, self.frames().max(1));
        let step = self.format.rate * pitch.clamp(0.02, 4.0) * dt;
        let mut goal = (since.max(0.0) * self.format.rate) as usize;
        if self.circle {
            goal %= frames;
        }
        // The short way round, where it begins again.
        let apart = goal.abs_diff(self.at);
        let apart = if self.circle { apart.min(frames - apart.min(frames)) } else { apart };
        if apart as f32 > APART * self.format.rate {
            self.at = goal;
        }
        let (samples, format, circle) = (&self.samples, self.format, self.circle);
        let at = &mut self.at;
        for frame in &mut *out {
            *frame = self.between.next(step, || {
                let first = *at * if format.stereo { 2 } else { 1 };
                let mut index = first;
                *at += 1;
                if circle && *at >= frames {
                    *at = 0;
                }
                format.frame(|| {
                    index += 1;
                    samples.get(index - 1).copied()
                })
            });
        }
        if self.ears.hear(&wanted) {
            self.ears.place(out, &wanted, dt, false);
            self.silent = false;
        } else {
            out.fill(Frame::ZERO);
            self.silent = true;
        }
    }

    fn finished(&self) -> bool {
        let over = !self.circle && self.at > self.frames() + 64;
        Arc::strong_count(&self.wishes) == 1 && (over || self.silent)
    }
}

/// Hands a finished sound to kira.
pub struct Ready(pub Box<dyn Sound>);

impl SoundData for Ready {
    type Error = std::convert::Infallible;
    type Handle = ();

    fn into_sound(self) -> Result<(Box<dyn Sound>, ()), Self::Error> {
        Ok((self.0, ()))
    }
}

/// Where the rest of an endless sound comes from.
struct Track {
    block: usize,
    /// In bytes: how long it is, and how far it has been read.
    length: u64,
    at: u64,
    to: Producer<i16>,
}

/// Keeps every endless sound a little ahead of what is played.
pub struct Reader {
    pack: Pack<SoundIndex>,
    tracks: Vec<Track>,
    bytes: Vec<u8>,
}

impl Reader {
    pub fn new(pack: Pack<SoundIndex>) -> Self {
        Self { pack, tracks: Vec::new(), bytes: Vec::new() }
    }

    /// An endless sound from the pack, which begins at a share of its length.
    pub fn track(&mut self, block: usize, frames: usize, format: Format, begin: f32, placing: Arc<Wishes<5>>) -> (Endless, Arc<Played>) {
        let channels = if format.stereo { 2 } else { 1 };
        let (to, samples) = RingBuffer::new((AHEAD * format.rate) as usize * channels);
        let frame = 2 * channels as u64;
        let at = (begin.clamp(0.0, 0.999) * frames as f32) as u64;
        self.tracks.push(Track { block, length: frames as u64 * frame, at: at * frame, to });
        let played = Arc::<Played>::default();
        let endless = Endless {
            samples,
            at: at as u32,
            count: frames.max(1) as u32,
            played: played.clone(),
            format,
            between: Between::default(),
            ears: Ears::default(),
            placing,
        };
        (endless, played)
    }

    /// Reads on wherever a good part of the store has been played.
    pub fn fill(&mut self) -> Result<(), String> {
        for track in &mut self.tracks {
            while track.to.slots() * 4 > track.to.buffer().capacity() {
                // Whole frames, up to the end of the sound, where it starts over.
                let wanted = ((2 * track.to.slots() as u64) & !3).min(track.length - track.at);
                self.bytes.resize(wanted as usize, 0);
                self.pack.read_part(track.block, track.at, &mut self.bytes)?;
                track.at = (track.at + wanted) % track.length;
                let numbers = self.bytes.chunks_exact(2).map(|it| i16::from_le_bytes([it[0], it[1]]));
                if let Ok(room) = track.to.write_chunk_uninit(self.bytes.len() / 2) {
                    room.fill_from_iter(numbers);
                }
            }
        }
        Ok(())
    }
}

/// The samples of a short sound, as it was read from a pack.
pub fn load(bytes: Result<Vec<u8>, String>) -> Result<Arc<[i16]>, String> {
    Ok(bytes?.chunks_exact(2).map(|it| i16::from_le_bytes([it[0], it[1]])).collect())
}
