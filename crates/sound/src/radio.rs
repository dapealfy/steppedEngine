//! The radio of whatever he drives. A song is far too long to be kept in memory as samples, so it is unpacked
//! while it plays, a little ahead of what one hears.

use std::path::Path;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::time::Duration;

use kira::Frame;
use kira::info::Info;
use kira::sound::Sound;
use rtrb::{Consumer, Producer, RingBuffer};
use studio_assets::Pack;
use studio_assets::radio::{RadioIndex, Song};
use studio_assets::reel::Reel;

use crate::ears::{Ears, Placing, Wishes};
use crate::voices::{Between, Played};

/// Seconds that are unpacked ahead, and how many of those there have to be before it begins, or goes on after
/// the disk was late.
const AHEAD: f32 = 1.2;
const ENOUGH: f32 = 0.15;
/// How often somebody looks whether there is more to unpack.
const LOOKS: Duration = Duration::from_millis(80);

/// A song that the radio plays now.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Aired {
    /// The same for as long as it is the same song on the same station.
    pub key: u64,
    /// The number of the song in the library.
    pub song: usize,
    /// So many seconds after its beginning it is once one hears it for the first time.
    pub since: f32,
    pub placing: Placing,
}

/// The song that is heard, and how the loudspeakers know about it.
struct Playing {
    key: u64,
    wishes: Arc<Wishes<5>>,
    played: Arc<Played>,
    /// Where it began, and how many frames are a second.
    since: f32,
    rate: f32,
}

/// What the game knows of the radio.
pub struct Radio {
    songs: Vec<Song>,
    orders: Sender<Order>,
    now: Option<Playing>,
}

impl Radio {
    /// With somebody who unpacks what it plays.
    pub fn open(library: &Path) -> Result<(Self, Unpacker), String> {
        let pack = Pack::<RadioIndex>::open(library)?;
        let (orders, ordered) = channel();
        let radio = Self { songs: pack.about.songs.clone(), orders, now: None };
        Ok((radio, Unpacker { pack, ordered, tapes: Vec::new() }))
    }

    /// Plays that from now on. If it is something else than before, it returns a voice for that, and what was
    /// heard before ends.
    pub fn air(&mut self, aired: Option<Aired>) -> Option<Air> {
        if let Some(now) = self.now.take_if(|now| aired.is_none_or(|it| it.key != now.key)) {
            now.wishes.set(Placing::SILENT.numbers());
        }
        let aired = aired?;
        if let Some(now) = &self.now {
            now.wishes.set(aired.placing.numbers());
            return None;
        }
        let wishes = Arc::new(Wishes::new(aired.placing.numbers()));
        let (played, song) = (Arc::<Played>::default(), self.songs.get(aired.song));
        let (rate, gain) = song.map_or((1.0, 0.0), |it| (it.rate.max(1) as f32, it.gain));
        // Even if something is wrong with it, it is not tried again.
        self.now = Some(Playing { key: aired.key, wishes: wishes.clone(), played: played.clone(), since: aired.since, rate });
        let (to, samples) = RingBuffer::new((AHEAD * rate) as usize);
        self.orders.send(Order { song: aired.song, second: song?.from + aired.since, to }).ok()?;
        Some(Air { samples, at: 0, waits: true, played, rate, gain, between: Between::default(), ears: Ears::default(), wishes })
    }

    /// How many seconds after its beginning the song is that one hears, with its key.
    pub fn heard(&self) -> Option<(u64, f32)> {
        let now = self.now.as_ref()?;
        now.played.frames().map(|it| (now.key, now.since + it as f32 / now.rate))
    }
}

/// Somebody wants to hear a song from some second of its recording on.
struct Order {
    song: usize,
    second: f32,
    to: Producer<[f32; 2]>,
}

/// A song on its way to the loudspeakers.
struct Tape {
    reel: Reel,
    to: Producer<[f32; 2]>,
    /// What was unpacked, but has not found room yet.
    left: Vec<[f32; 2]>,
}

impl Tape {
    /// Unpacks as much as there is room for. Returns whether there is more to come, and anybody who listens.
    fn fill(&mut self) -> bool {
        loop {
            let count = self.left.len().min(self.to.slots());
            if let Ok(room) = self.to.write_chunk_uninit(count) {
                room.fill_from_iter(self.left.drain(..count));
            }
            if self.to.is_abandoned() {
                return false;
            }
            if !self.left.is_empty() {
                return true;
            }
            match self.reel.unpack() {
                Ok(Some((_, frames))) => self.left.extend_from_slice(frames),
                Ok(None) => return false,
                Err(problem) => {
                    eprintln!("a song on the radio ends early: {problem}");
                    return false;
                }
            }
        }
    }
}

/// Unpacks what the radio plays, for as long as there is a radio.
pub struct Unpacker {
    pack: Pack<RadioIndex>,
    ordered: Receiver<Order>,
    tapes: Vec<Tape>,
}

impl Unpacker {
    /// Works until nobody can order anything any more.
    pub fn work(mut self) {
        loop {
            // While nobody listens there is nothing to do.
            let order = if self.tapes.is_empty() { self.ordered.recv().map_err(|_| RecvTimeoutError::Disconnected) } else { self.ordered.recv_timeout(LOOKS) };
            match order {
                Ok(order) => self.begin(order),
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return,
            }
            self.fill();
        }
    }

    /// Does what there is to do right now.
    pub fn fill(&mut self) {
        while let Ok(order) = self.ordered.try_recv() {
            self.begin(order);
        }
        self.tapes.retain_mut(Tape::fill);
    }

    fn begin(&mut self, order: Order) {
        // Whoever looks for a station has left most of them again by now.
        if order.to.is_abandoned() {
            return;
        }
        match self.reel(order.song, order.second) {
            Ok(reel) => self.tapes.push(Tape { reel, to: order.to, left: Vec::new() }),
            Err(problem) => eprintln!("a song on the radio stays silent: {problem}"),
        }
    }

    fn reel(&self, song: usize, second: f32) -> Result<Reel, String> {
        let song = self.pack.about.songs.get(song).ok_or("there is no such song")?;
        let mut reel = Reel::part(self.pack.part(song.block)?, &song.ending)?;
        reel.turn_to(second)?;
        Ok(reel)
    }
}

/// A song as the loudspeakers play it, for as long as somebody holds its placing.
pub struct Air {
    samples: Consumer<[f32; 2]>,
    /// How many frames have been heard, and whether it waits for more of them.
    at: u32,
    waits: bool,
    played: Arc<Played>,
    rate: f32,
    gain: f32,
    between: Between,
    ears: Ears,
    wishes: Arc<Wishes<5>>,
}

impl Sound for Air {
    fn process(&mut self, out: &mut [Frame], dt: f64, _: &Info) {
        let wanted = Placing::from_numbers(self.wishes.get());
        let (dt, there) = (dt as f32, self.samples.slots());
        // All that is left of it at its end is enough.
        let ends = self.samples.is_abandoned();
        if self.waits && (ends || there as f32 >= ENOUGH * self.rate) {
            self.waits = false;
        }
        let step = self.rate * wanted.pitch.clamp(0.2, 4.0) * dt;
        let needed = (out.len() as f32 * step) as usize + 2;
        if !self.waits && !ends && there < needed {
            self.waits = true;
            self.ears = Ears::default();
        }
        if self.waits || !self.ears.hear(&wanted) {
            return;
        }
        let gain = self.gain;
        for frame in &mut *out {
            *frame = self.between.next(step, || {
                let Ok(next) = self.samples.pop() else { return [0.0; 2] };
                self.at += 1;
                next.map(|it| it * gain)
            });
        }
        self.played.tell(self.at);
        self.ears.place(out, &wanted, dt, true);
    }

    fn finished(&self) -> bool {
        // Nobody holds it any more, and it has faded away, or there is nothing left of it.
        let left = Arc::strong_count(&self.wishes) == 1 && (self.waits || self.ears.is_silent());
        left || self.samples.is_abandoned() && self.samples.is_empty()
    }
}
