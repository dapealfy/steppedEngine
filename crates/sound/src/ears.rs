//! How a sound reaches two ears: how loud it still is, from which side it comes,
//! and what of it the way has swallowed.

use std::f32::consts::{FRAC_PI_4, SQRT_2, TAU};
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};

use kira::Frame;

/// Where a sound is, for whoever hears it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placing {
    /// In decibels above the loudness that the library brings all sounds to.
    pub level: f32,
    /// From -1 for the left to 1 for the right.
    pub side: f32,
    /// How much of its own width it has: 0 for a spot, 1 for what is all around.
    pub width: f32,
    /// What lies above so many hertz is lost on the way.
    pub clear: f32,
    /// How much faster than it was recorded, which makes it higher as well.
    pub pitch: f32,
}

impl Placing {
    pub const SILENT: Self = Self { level: -120.0, side: 0.0, width: 1.0, clear: 20_000.0, pitch: 1.0 };

    pub fn numbers(self) -> [f32; 5] {
        [self.level, self.side, self.width, self.clear, self.pitch]
    }

    pub fn from_numbers([level, side, width, clear, pitch]: [f32; 5]) -> Self {
        Self { level, side, width, clear, pitch }
    }
}

/// Numbers that the game writes while the thread of the loudspeakers reads them.
/// Neither ever waits for the other.
#[derive(Debug)]
pub struct Wishes<const N: usize>([AtomicU32; N]);

impl<const N: usize> Wishes<N> {
    pub fn new(numbers: [f32; N]) -> Self {
        Self(numbers.map(|it| AtomicU32::new(it.to_bits())))
    }

    pub fn set(&self, numbers: [f32; N]) {
        for (wish, number) in self.0.iter().zip(numbers) {
            // A sound that is not a number would stay in every filter for ever.
            if number.is_finite() {
                wish.store(number.to_bits(), Relaxed);
            }
        }
    }

    pub fn get(&self) -> [f32; N] {
        std::array::from_fn(|index| f32::from_bits(self.0[index].load(Relaxed)))
    }
}

/// Quieter than this, a sound is not worked out at all.
const SILENCE: f32 = -72.0;
/// Seconds in which a sound follows a change, so that nothing clicks.
const LAG: f32 = 0.035;
/// Seconds that sound takes from one ear to the other.
const HEAD: f32 = 0.000_66;
/// Room for that at the highest rates.
const LATE: usize = 256;

pub fn amplitude(decibels: f32) -> f32 {
    10_f32.powf(decibels / 20.0)
}

/// How much louder than in the middle a sound is in the left and the right ear.
fn balance(side: f32) -> [f32; 2] {
    let (right, left) = (FRAC_PI_4 * (1.0 + 0.5 * side)).sin_cos();
    [left * SQRT_2, right * SQRT_2]
}

/// How far a simple filter goes towards each sample to lose what lies above
/// some hertz.
fn share(hertz: f32, rate: f32) -> f32 {
    if hertz > 19_000.0 { 1.0 } else { 1.0 - (-TAU * hertz / rate).exp() }
}

/// What two ears keep of one sound from sample to sample.
pub struct Ears {
    /// Its loudness in each ear, its width, its side, and how much gets through
    /// the way and around the head, as of the last sample.
    now: Option<[f32; 6]>,
    way: [[f32; 2]; 2],
    head: f32,
    late: [f32; LATE],
    at: usize,
}

impl Default for Ears {
    fn default() -> Self {
        Self { now: None, way: [[0.0; 2]; 2], head: 0.0, late: [0.0; LATE], at: 0 }
    }
}

impl Ears {
    /// Nothing has been heard of it for a while, or ever.
    pub fn is_silent(&self) -> bool {
        self.now.is_none()
    }

    /// Whether anything is to be heard. If not, everything about the sound is
    /// forgotten, and it begins anew next time.
    pub fn hear(&mut self, wanted: &Placing) -> bool {
        let fading = self.now.is_some_and(|it| it[0].max(it[1]) > amplitude(SILENCE));
        if wanted.level > SILENCE || fading {
            return true;
        }
        if self.now.is_some() {
            *self = Self::default();
        }
        false
    }

    /// Turns a sound as it was recorded into what the ears hear. If it was silent
    /// before, it `rises`, or it is there at once.
    pub fn place(&mut self, sound: &mut [Frame], wanted: &Placing, dt: f32, rises: bool) {
        let rate = 1.0 / dt;
        let side = wanted.side.clamp(-1.0, 1.0);
        let loud = if wanted.level > SILENCE { amplitude(wanted.level) } else { 0.0 };
        let [left, right] = balance(side).map(|it| it * loud);
        let hidden = 20_000.0 * 0.15_f32.powf(side.abs());
        let goal = [left, right, wanted.width.clamp(0.0, 1.0), side, share(wanted.clear, rate), share(hidden, rate)];
        let mut now = self.now.unwrap_or(if rises { [0.0, 0.0, goal[2], goal[3], goal[4], goal[5]] } else { goal });
        let count = sound.len().max(1) as f32;
        let part = (1.0 - (-count * dt / LAG).exp()) / count;
        let step: [f32; 6] = std::array::from_fn(|index| (goal[index] - now[index]) * part);
        for frame in sound {
            for (now, step) in now.iter_mut().zip(step) {
                *now += step;
            }
            let [left, right, width, side, way, head] = now;
            let (middle, apart) = (0.5 * (frame.left + frame.right), 0.5 * width * (frame.left - frame.right));
            let mut ears = [middle + apart, middle - apart];
            for (ear, kept) in ears.iter_mut().zip(&mut self.way) {
                kept[0] += way * (*ear - kept[0]);
                kept[1] += way * (kept[0] - kept[1]);
                *ear = kept[1];
            }
            // The ear on the far side hears it later, and duller.
            let far = usize::from(side < 0.0);
            self.late[self.at] = ears[far];
            let late = (HEAD * side.abs() * rate).min((LATE - 2) as f32);
            let whole = late as usize;
            let sample = |back: usize| self.late[(self.at + LATE - back) % LATE];
            let heard = sample(whole) + (sample(whole + 1) - sample(whole)) * (late - whole as f32);
            self.at = (self.at + 1) % LATE;
            self.head += head * (heard - self.head);
            ears[far] = self.head;
            *frame = Frame::new(ears[0] * left, ears[1] * right);
        }
        self.now = Some(now);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 1.0 / 48_000.0;

    /// The strength of a tone in both ears, once everything has settled, and by
    /// how many samples it comes later to the right one.
    fn heard(placing: Placing, hertz: f32) -> ([f32; 2], i32) {
        let mut ears = Ears::default();
        let mut all = Vec::new();
        for chunk in 0..200 {
            let mut sound: Vec<Frame> = (0..128)
                .map(|it| Frame::from_mono(((chunk * 128 + it) as f32 * DT * hertz * TAU).sin()))
                .collect();
            assert!(ears.hear(&placing));
            ears.place(&mut sound, &placing, DT, true);
            all.extend(sound);
        }
        let all = &all[all.len() / 2..];
        let strength = |side: fn(&Frame) -> f32| (all.iter().map(|it| side(it).powi(2)).sum::<f32>() / all.len() as f32).sqrt();
        let alike = |late: i32| -> f32 {
            (100..all.len() - 100).map(|it| all[it].left * all[(it as i32 + late) as usize].right).sum()
        };
        let late = (-60..=60).max_by(|&a, &b| alike(a).total_cmp(&alike(b))).unwrap();
        ([strength(|it| it.left), strength(|it| it.right)], late)
    }

    #[test]
    fn a_sound_from_the_left_is_louder_and_earlier_in_the_left_ear() {
        let from = |side| heard(Placing { level: 0.0, side, width: 0.0, ..Placing::SILENT }, 500.0);
        let ([left, right], late) = from(-1.0);
        assert!(left > 2.0 * right && (25..40).contains(&late), "{left} {right} {late}");
        let ([left, right], late) = from(1.0);
        assert!(right > 2.0 * left && (-40..-25).contains(&late), "{left} {right} {late}");
        let ([left, right], late) = from(0.0);
        assert!((left - right).abs() < 0.02 && late.abs() < 2, "{left} {right} {late}");
        assert!((left - 0.707).abs() < 0.02, "and as loud as it was recorded: {left}");
    }

    #[test]
    fn the_way_swallows_high_sounds() {
        let far = Placing { level: 0.0, clear: 2000.0, ..Placing::SILENT };
        let ([low, _], _) = heard(far, 200.0);
        let ([high, _], _) = heard(far, 8000.0);
        assert!(low > 0.65 && high < 0.06, "{low} {high}");
    }

    #[test]
    fn what_is_silent_costs_nothing_and_fades_without_a_click() {
        let mut ears = Ears::default();
        assert!(!ears.hear(&Placing::SILENT));
        let loud = Placing { level: 0.0, ..Placing::SILENT };
        let mut last: f32 = 0.0;
        for (chunk, placing) in [loud; 60].into_iter().chain([Placing::SILENT; 400]).enumerate() {
            if !ears.hear(&placing) {
                assert!(chunk > 100 && last.abs() < 1e-3, "it stopped at {last} in chunk {chunk}");
                return;
            }
            let mut sound = [Frame::from_mono(1.0); 128];
            ears.place(&mut sound, &placing, DT, true);
            for frame in sound {
                assert!((frame.left - last).abs() < 0.01, "it jumps from {last} to {}", frame.left);
                last = frame.left;
            }
        }
        panic!("it never fell silent");
    }
}
