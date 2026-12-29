//! Sounds that are made here instead of being recorded. The siren of the police is an oscillator in the
//! world as well. The helicopter is made of noise that its blades cut into pieces, a deep thud for each
//! of them, the hum of the rotor at its tail and the hiss of its turbine. What a radio makes between two
//! stations is noise as well, which comes and goes, with a whistle that glides through it.

use std::f32::consts::TAU;
use std::sync::Arc;

use kira::Frame;
use kira::info::Info;
use kira::sound::Sound;

use crate::ears::{Ears, Placing, Wishes};
use crate::motor::Chance;

/// How large their samples are, so that they are as loud as what is in the library.
const SIREN: f32 = 0.045;
const ROTOR: f32 = 0.10;
const TUNING: f32 = 0.16;

/// How a siren goes: the hertz that it wails between, seconds up and down again, and how it goes when it is
/// in a hurry. It wails a few times, then it hurries for a while.
const HERTZ: [f32; 2] = [560.0, 1420.0];
const WAIL: [f32; 2] = [1.5, 2.3];
const HURRY: [f32; 2] = [0.20, 0.14];
const ROUNDS: [f32; 2] = [11.4, 5.1];

/// So many blades pass a second, and the tones of the rotor at the tail and of the turbine.
const BLADES: f32 = 12.8;
const TAIL: f32 = 92.0;
const TURBINE: f32 = 2650.0;

/// How often a second the noise between two stations comes and goes, and between which tones it whistles.
const FLUTTERS: [f32; 2] = [13.0, 7.3];
const WHISTLES: [f32; 2] = [900.0, 2400.0];

/// All of them, by the names that Play asks for.
pub fn all() -> impl Iterator<Item = (&'static str, Voice)> {
    let siren = |clock: f32| Voice::Siren { clock, phase: 0.0, low: 0.0, high: 0.0 };
    // The one that he flies, or stands beside. Its turbine is closer than that of the police.
    let close = Rotor { chance: Chance(0x7b_20c1), whines: 0.028, ..Rotor::default() };
    let tuning = Voice::Tuning(Tuning { chance: Chance(0x2f_90b3), clock: 0.0, whistle: 0.0, air: [0.0; 2] });
    [("siren", siren(0.0)), ("horn_car", Voice::Horn { phase: 0.0, bike: false }), ("horn_bike", Voice::Horn { phase: 0.0, bike: true }), ("siren2", siren(13.7)), ("rotor", Voice::Rotor(Rotor::default())), ("rotor2", Voice::Rotor(close)), ("tuning", tuning)].into_iter()
}

pub enum Voice {
    /// Seconds since it began, where its wave is, and what its horn keeps of it.
    Siren { clock: f32, phase: f32, low: f32, high: f32 },
    Horn { phase: f32, bike: bool },
    Rotor(Rotor),
    Tuning(Tuning),
}

/// A radio between two stations.
pub struct Tuning {
    chance: Chance,
    /// Seconds since it began, and where the wave of its whistle is, from 0 to 1.
    clock: f32,
    whistle: f32,
    /// Noise without its highest part, and only its lowest one.
    air: [f32; 2],
}

impl Tuning {
    fn next(&mut self, dt: f32) -> f32 {
        let noise = self.chance.next();
        self.clock = (self.clock + dt) % 60.0;
        for (kept, hertz) in self.air.iter_mut().zip([5600.0, 520.0]) {
            *kept += share(hertz, dt) * (noise - *kept);
        }
        let [quick, slow] = FLUTTERS.map(|it| (TAU * it * self.clock).sin());
        let glides = 0.5 + 0.5 * (TAU * 0.83 * self.clock).sin();
        self.whistle = (self.whistle + (WHISTLES[0] + (WHISTLES[1] - WHISTLES[0]) * glides) * dt).fract();
        (self.air[0] - self.air[1]) * (0.72 + 0.20 * quick + 0.14 * slow) + 0.05 * (TAU * self.whistle).sin()
    }
}

pub struct Rotor {
    chance: Chance,
    /// Where the blades are, the rotor at the tail, and the turbine, each from 0 to 1.
    blades: f32,
    tail: f32,
    whine: f32,
    /// Noise of which the higher part is lost, a little and more, and the lowest part.
    air: [f32; 3],
    thud: f32,
    /// How loud the turbine is.
    whines: f32,
}

impl Default for Rotor {
    fn default() -> Self {
        Self { chance: Chance(0x5e_1a47), blades: 0.0, tail: 0.0, whine: 0.0, air: [0.0; 3], thud: 0.0, whines: 0.01 }
    }
}

/// How far a simple filter goes towards each sample to lose what lies above some hertz.
fn share(hertz: f32, dt: f32) -> f32 {
    1.0 - (-TAU * hertz * dt).exp()
}

impl Voice {
    /// The next sample, `dt` seconds after the last one.
    fn next(&mut self, dt: f32) -> f32 {
        match self {
            Self::Siren { clock, phase, low, high } => {
                *clock = (*clock + dt) % (ROUNDS[0] + ROUNDS[1]);
                let (at, [up, down]) = if *clock < ROUNDS[0] { (*clock, WAIL) } else { (*clock - ROUNDS[0], HURRY) };
                let at = at % (up + down);
                let rises = if at < up { at / up } else { 1.0 - (at - up) / down };
                // Ears hear steps between tones, not between hertz.
                let hertz = HERTZ[0] * (HERTZ[1] / HERTZ[0]).powf(rises * rises * (3.0 - 2.0 * rises));
                *phase = (*phase + hertz * dt).fract();
                let wave = (2.6 * (TAU * *phase).sin()).tanh() + 0.25 * (TAU * 2.0 * *phase).sin();
                // The horn on the roof has no bass, and not much above its own tone.
                *low += share(3400.0, dt) * (wave - *low);
                *high += share(420.0, dt) * (*low - *high);
                (*low - *high) * SIREN
            }
            Self::Horn { phase, bike } => {
                let hz = if *bike { 510.0 } else { 360.0 };
                *phase = (*phase + hz * dt).fract();
                let wave = (TAU * *phase).sin() + 0.45 * (TAU * 2.0 * *phase).sin() + 0.2 * (TAU * 3.0 * *phase).sin();
                wave * 0.078
            }
            Self::Rotor(it) => it.next(dt) * ROTOR,
            Self::Tuning(it) => it.next(dt) * TUNING,
        }
    }
}

impl Rotor {
    fn next(&mut self, dt: f32) -> f32 {
        let noise = self.chance.next();
        self.blades = (self.blades + BLADES * dt).fract();
        self.tail = (self.tail + TAIL * dt).fract();
        self.whine = (self.whine + TURBINE * dt).fract();
        for (kept, hertz) in self.air.iter_mut().zip([4200.0, 900.0, 170.0]) {
            *kept += share(hertz, dt) * (noise - *kept);
        }
        // Each blade slaps the air: loud at once, and gone before the next one comes.
        let since = self.blades / BLADES;
        let slap = (since / 0.004).min(1.0) * (-since * 34.0).exp();
        let push = slap * (TAU * (74.0 - 260.0 * since) * since).sin();
        self.thud += share(260.0, dt) * (push - self.thud);
        let [hiss, rush, rumble] = self.air;
        let air = (rush - rumble) * (0.35 + 2.4 * slap) + 0.05 * (hiss - rush);
        let hum = (TAU * self.tail).sin() + 0.6 * (TAU * 2.0 * self.tail).sin() + 0.3 * (TAU * 3.0 * self.tail).sin();
        1.95 * self.thud + 1.2 * air + 0.045 * hum + self.whines * (TAU * self.whine).sin()
    }
}

/// One of them, which goes on for as long as somebody holds its placing.
pub struct Made {
    voice: Voice,
    ears: Ears,
    placing: Arc<Wishes<5>>,
}

impl Made {
    pub fn new(voice: Voice, placing: Arc<Wishes<5>>) -> Self {
        Self { voice, ears: Ears::default(), placing }
    }
}

impl Sound for Made {
    fn process(&mut self, out: &mut [Frame], dt: f64, _: &Info) {
        let wanted = Placing::from_numbers(self.placing.get());
        if !self.ears.hear(&wanted) {
            return;
        }
        // A rotor that only begins to turn is this slow.
        let step = dt as f32 * wanted.pitch.clamp(0.08, 2.0);
        for frame in &mut *out {
            *frame = Frame::from_mono(self.voice.next(step));
        }
        self.ears.place(out, &wanted, dt as f32, true);
    }

    fn finished(&self) -> bool {
        Arc::strong_count(&self.placing) == 1
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: usize = 48_000;

    fn heard(voice: &mut Voice, seconds: f32) -> Vec<f32> {
        (0..(seconds * RATE as f32) as usize).map(|_| voice.next(1.0 / RATE as f32)).collect()
    }

    fn loud(samples: &[f32]) -> f32 {
        (samples.iter().map(|it| it * it).sum::<f32>() / samples.len() as f32).sqrt()
    }

    #[test]
    fn all_of_them_are_about_as_loud_as_the_library_and_never_too_loud() {
        for (name, mut voice) in all() {
            let samples = heard(&mut voice, 6.0);
            let decibels = 20.0 * loud(&samples).log10();
            let most = samples.iter().fold(0.0, |most: f32, it| most.max(it.abs()));
            assert!((-33.0..-24.0).contains(&decibels) && most < 0.5, "{name}: {decibels:.1} dB, {most:.2} at most");
        }
    }

    #[test]
    fn a_siren_goes_up_and_down_between_its_two_tones() {
        let (_, mut voice) = all().next().unwrap();
        let mut hertz = Vec::new();
        for part in heard(&mut voice, 3.8).chunks(RATE / 20) {
            let crossings = part.windows(2).filter(|it| it[0] <= 0.0 && it[1] > 0.0).count();
            hertz.push(crossings as f32 * 20.0);
        }
        let (low, high) = hertz.iter().fold((f32::MAX, 0.0_f32), |(low, high), it| (low.min(*it), high.max(*it)));
        assert!((520.0..660.0).contains(&low) && (1300.0..1480.0).contains(&high), "{low} to {high}");
    }

    #[test]
    fn one_hears_every_blade_of_a_helicopter() {
        let mut voice = Voice::Rotor(Rotor::default());
        let samples = heard(&mut voice, 2.0);
        let parts: Vec<f32> = samples.chunks(RATE / 100).map(loud).collect();
        let middle = parts.iter().sum::<f32>() / parts.len() as f32;
        let begins = parts.windows(2).filter(|it| it[0] < middle && it[1] >= middle).count();
        assert!((21..=30).contains(&begins), "{begins} of them in two seconds");
    }
}
