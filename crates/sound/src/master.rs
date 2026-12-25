//! What happens to everything at the very end: it never gets louder than the
//! loudspeakers can be, it follows the volume, and it falls silent when the game
//! no longer says anything, as when its window is hidden.

use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};

use kira::Frame;
use kira::effect::{Effect, EffectBuilder};
use kira::info::Info;

/// Up to here nothing is changed, and nothing gets over the second.
const KNEE: f32 = 0.5;
const MOST: f32 = 0.96;
/// Peaks are looked for in stretches of so many samples, and so many stretches
/// ahead of what is heard.
const STRETCH: usize = 16;
const AHEAD: usize = 7;
/// Seconds until it is as loud again as before a peak.
const RECOVERS: f32 = 0.3;
/// Seconds without news after which everything fades, and how long that takes.
const PATIENCE: f32 = 0.35;
const FADE: f32 = 0.35;

/// What the game tells it.
#[derive(Debug, Default)]
pub struct Master {
    volume: AtomicU32,
    rain: AtomicU32,
    /// Counts up as long as the game goes on.
    news: AtomicU32,
}

impl Master {
    /// From 0 for silence to 1 for all of it.
    pub fn set_volume(&self, share: f32) {
        self.volume.store(share.clamp(0.0, 1.0).to_bits(), Relaxed);
    }

    pub fn set_rain(&self, rain: f32) {
        self.rain.store(rain.clamp(0.0, 1.0).to_bits(), Relaxed);
    }

    pub fn go_on(&self) {
        self.news.fetch_add(1, Relaxed);
    }
}

/// How loud something of a height may stay: a curve that bends away before the end.
fn tamed(height: f32) -> f32 {
    if height <= KNEE {
        return 1.0;
    }
    let room = MOST - KNEE;
    (KNEE + room * (1.0 - (-(height - KNEE) / room).exp())) / height
}

// Independent stereo patter over a bed of low-pass filtered noise.
#[derive(Default)]
struct Rain {
    seed: u32,
    wash: f32,
    drop: f32,
}

impl Rain {
    fn sample(&mut self, level: f32, dt: f32) -> f32 {
        self.seed = self.seed.wrapping_mul(1664525).wrapping_add(1013904223);
        let n = self.seed as f32 / u32::MAX as f32;
        self.wash += (2.0 * n - 1.0 - self.wash) * (dt * 11000.0).min(1.0);
        self.drop *= 1.0 - (dt * 520.0).min(1.0);
        if n < level * dt * 130.0 {
            self.drop = 0.055;
        }
        level * (0.115 * self.wash + (0.009 + self.drop) * (2.0 * n - 1.0))
    }
}

struct Keeper {
    rain: [Rain; 2],
    master: Arc<Master>,
    late: [Frame; STRETCH * AHEAD],
    at: usize,
    peaks: [f32; AHEAD + 1],
    highest: f32,
    /// How much it holds back, and what it does so with every sample.
    hold: f32,
    step: f32,
    volume: f32,
    open: f32,
    news: u32,
    waiting: f32,
}

impl Effect for Keeper {
    fn process(&mut self, sound: &mut [Frame], dt: f64, _: &Info) {
        let dt = dt as f32;
        let news = self.master.news.load(Relaxed);
        self.waiting = if news == self.news { self.waiting + dt * sound.len() as f32 } else { 0.0 };
        self.news = news;
        let open = news > 0 && self.waiting < PATIENCE;
        // Twice as far on the slider sounds about twice as loud.
        let volume = f32::from_bits(self.master.volume.load(Relaxed)).powi(2);
        let follow = 1.0 - (-dt / 0.03).exp();
        let rain = f32::from_bits(self.master.rain.load(Relaxed));
        for frame in sound {
            if rain > 0.0 {
                frame.left += self.rain[0].sample(rain, dt);
                frame.right += self.rain[1].sample(rain, dt);
            }
            self.highest = self.highest.max(frame.left.abs()).max(frame.right.abs());
            std::mem::swap(&mut self.late[self.at], frame);
            self.at = (self.at + 1) % self.late.len();
            if self.at.is_multiple_of(STRETCH) {
                self.peaks.rotate_left(1);
                self.peaks[AHEAD] = std::mem::take(&mut self.highest);
                let goal = tamed(self.peaks.iter().fold(0.0, |most, it| most.max(*it)));
                let share = if goal < self.hold { 0.5 } else { STRETCH as f32 * dt / RECOVERS };
                self.step = (goal - self.hold) * share.min(1.0) / STRETCH as f32;
            }
            self.hold += self.step;
            self.volume += (volume - self.volume) * follow;
            self.open = (self.open + if open { dt } else { -dt } * FADE.recip()).clamp(0.0, 1.0);
            let all = self.hold * self.volume * self.open * self.open;
            *frame = Frame::new((frame.left * all).clamp(-1.0, 1.0), (frame.right * all).clamp(-1.0, 1.0));
        }
    }
}

/// Puts it at the end of the main track.
pub struct Keep(pub Arc<Master>);

impl EffectBuilder for Keep {
    type Handle = ();

    fn build(self) -> (Box<dyn Effect>, ()) {
        let keeper = Keeper {
            master: self.0,
            rain: [Rain::default(), Rain { seed: 1234567, ..Rain::default() }],
            late: [Frame::ZERO; STRETCH * AHEAD],
            at: 0,
            peaks: [0.0; AHEAD + 1],
            highest: 0.0,
            hold: 1.0,
            step: 0.0,
            volume: 0.0,
            open: 0.0,
            news: 0,
            waiting: 0.0,
        };
        (Box::new(keeper), ())
    }
}
