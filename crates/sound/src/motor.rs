//! A car that drives: its engine, its tyres, and the air around it.
//!
//! The engine is the recording of one that idles, cut into its single firings.
//! They are laid side by side again as often as the engine fires now. That way
//! it keeps its own voice at every speed. Played faster as a whole, it would
//! sound like a toy. An engine that pulls also blows hard into its exhaust, which
//! no idling one does, so those pulses are made here.

use std::f32::consts::{PI, TAU};
use std::sync::Arc;

use kira::Frame;
use kira::info::Info;
use kira::sound::Sound;
use studio_assets::signal::Biquad;

use crate::ears::{Ears, Placing, Wishes, amplitude};
use crate::voices::curve;

/// What a car does, as far as one hears it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Motor {
    pub placing: Placing,
    /// From 0 for an engine that is off to 1 for one that runs.
    pub runs: f32,
    /// Turns of the engine a minute.
    pub revs: f32,
    /// How hard it pulls, from 0 to 1.
    pub load: f32,
    /// Metres a second.
    pub speed: f32,
    /// How many of its wheels are on the ground, from 0 to 1.
    pub rolls: f32,
    /// What they roll on, from 0 for asphalt to 1 for gravel and grass.
    pub rough: f32,
    /// How much they slide over it, from 0 to 1.
    pub slides: f32,
}

impl Motor {
    pub const SILENT: Self = Self {
        placing: Placing::SILENT,
        runs: 0.0,
        revs: IDLE,
        load: 0.0,
        speed: 0.0,
        rolls: 0.0,
        rough: 0.0,
        slides: 0.0,
    };

    pub fn numbers(self) -> [f32; 12] {
        let [a, b, c, d, e] = self.placing.numbers();
        let Self { runs, revs, load, speed, rolls, rough, slides, .. } = self;
        [a, b, c, d, e, runs, revs, load, speed, rolls, rough, slides]
    }
}

/// Turns a minute of an engine that has nothing to do, and the most it does.
const IDLE: f32 = 850.0;
const MOST: f32 = 6200.0;
/// Four cylinders fire twice in a turn.
const FIRINGS: f32 = 2.0;
const CYLINDERS: usize = 4;

/// An engine that was recorded while it ran evenly.
#[derive(Clone)]
pub struct Recorded {
    pub samples: Arc<[i16]>,
    pub rate: f32,
    pub gain: f32,
    /// The samples at which it fires.
    pub marks: Arc<[usize]>,
}

/// One firing on its way.
#[derive(Clone, Copy)]
struct Firing {
    middle: f32,
    /// How far from its middle it is, and how far it reaches, in samples of the
    /// recording.
    at: f32,
    reach: f32,
    loud: f32,
}

/// How strongly each cylinder fires. In a real engine they are never quite alike,
/// and one hears that as a growl.
const STRENGTHS: [f32; CYLINDERS] = [1.0, 0.84, 1.10, 0.93];
/// Where the exhaust and the engine bay ring: hertz, how narrowly, and how loud.
const PIPES: [[f32; 3]; 6] = [
    [92.0, 1.5, 1.0],
    [285.0, 3.2, 0.95],
    [560.0, 4.0, 0.62],
    [985.0, 4.5, 0.55],
    [1650.0, 4.5, 0.42],
    [2800.0, 4.0, 0.28],
];

/// The exhaust: a push of gas at every firing, and pipes that ring with it.
struct Exhaust {
    /// Seconds since it was pushed for the last time, for how many, and how hard.
    since: f32,
    lasts: f32,
    push: f32,
    pipes: [Ring; 6],
}

impl Exhaust {
    fn next(&mut self, dt: f32) -> f32 {
        let part = self.since / self.lasts;
        // As strong in all, however short it is.
        let push = if part < 1.0 { self.push * (1.0 - (TAU * part).cos()) / (2000.0 * self.lasts) } else { 0.0 };
        self.since += dt;
        let ringing = self.pipes.iter_mut().zip(PIPES);
        ringing.map(|(pipe, [hertz, narrow, loud])| pipe.next(push, hertz, narrow, dt) * loud).sum()
    }
}

struct Engine {
    recorded: Recorded,
    exhaust: Exhaust,
    firings: [Option<Firing>; 12],
    /// How far it is until it fires next, from 0 to 1, and which firing that is.
    turn: f32,
    next: usize,
    /// What lies low in its sound, to make the rest brighter or duller.
    low: f32,
}

impl Engine {
    fn next(&mut self, revs: f32, load: f32, dt: f32, chance: &mut Chance) -> f32 {
        let Recorded { samples, rate, gain, marks } = &self.recorded;
        if marks.len() < 2 * CYLINDERS {
            return 0.0;
        }
        let step = rate * dt;
        let work = load * (0.35 + 0.65 * share_of(revs));
        self.turn += revs / 60.0 * FIRINGS * dt;
        if self.turn >= 1.0 {
            self.turn -= 1.0;
            // The cylinders take turns, and each of them sounds a little different.
            let whole = marks.len() / CYLINDERS;
            let after = self.next + 1;
            self.next = if after >= whole * CYLINDERS || chance.next() > 0.88 {
                (chance.next().abs() * whole as f32) as usize % whole * CYLINDERS + after % CYLINDERS
            } else {
                after
            };
            let first = marks[self.next.min(marks.len() - 2)];
            let period = (marks[marks.len() - 1] - marks[0]) as f32 / (marks.len() - 1) as f32;
            // Close together, they get shorter, or they would smear into a hum.
            let spacing = rate * 60.0 / (FIRINGS * revs) / period;
            let reach = period * spacing.sqrt().clamp(0.42, 1.0);
            let loud = (spacing * period / reach).sqrt() * (1.0 + 0.07 * chance.next());
            let late = self.turn / (revs / 60.0 * FIRINGS * dt) * step;
            let firing = Firing { middle: first as f32, at: late - reach, reach, loud };
            if let Some(free) = self.firings.iter_mut().find(|it| it.is_none()) {
                *free = Some(firing);
            }
            self.exhaust.since = late / rate;
            self.exhaust.lasts = 0.0026 - 0.0017 * work;
            self.exhaust.push = STRENGTHS[self.next % CYLINDERS] * (1.0 + 0.05 * chance.next());
        }
        let mut sum = 0.0;
        for slot in &mut self.firings {
            let Some(firing) = slot else { continue };
            let place = (firing.middle + firing.at).max(1.0);
            let first = place as usize - 1;
            let four = std::array::from_fn(|it| f32::from(samples.get(first + it).copied().unwrap_or(0)));
            let here = curve(four, place.fract());
            sum += here * firing.loud * (0.5 + 0.5 * (PI * firing.at / firing.reach).cos());
            firing.at += step;
            if firing.at >= firing.reach {
                *slot = None;
            }
        }
        let sum = sum * gain / 32_768.0;
        // An engine that pulls is brighter, and one that is dragged along is dull.
        self.low += (1.0 - (-TAU * 320.0 * dt).exp()) * (sum - self.low);
        let bright = 0.55 + 0.35 * share_of(revs) + 2.1 * work;
        let toned = self.low + (sum - self.low) * bright;
        // The more often it fires, the more there is of the exhaust, so each push
        // counts less.
        let blown = self.exhaust.next(dt) * (0.10 + 0.55 * work) * (IDLE / revs).sqrt();
        let both = toned * (1.0 - 0.45 * work) + blown;
        // What goes over the edge comes back as a growl.
        let drive = 5.0 + 9.0 * work;
        (both * drive).tanh() / drive
    }
}

/// From 0 for an idling engine to 1 for one at its limit.
fn share_of(revs: f32) -> f32 {
    ((revs - IDLE) / (MOST - IDLE)).clamp(0.0, 1.0)
}

/// Numbers from -1 to 1, one after the other.
pub struct Chance(pub u32);

impl Chance {
    pub fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 >> 8) as f32 / 8_388_608.0 - 1.0
    }
}

/// Noise of which only a band is left, on both sides, as loud as the library
/// brings its sounds to.
struct Hiss {
    filters: [[Biquad; 2]; 2],
    gain: f32,
}

impl Hiss {
    /// `gain` is for a rate of 48,000. At others the same noise is spread wider.
    fn new(rate: f32, [low, high]: [f32; 2], gain: f32) -> Self {
        let one = [Biquad::pass(true, rate as u32, low, 0.6), Biquad::pass(false, rate as u32, high, 0.6)];
        Self { filters: [one; 2], gain: gain * (rate / 48_000.0).sqrt() }
    }

    fn next(&mut self, noise: [f32; 2]) -> [f32; 2] {
        std::array::from_fn(|side| {
            let [low, high] = &mut self.filters[side];
            high.next(low.next(noise[side])) * self.gain
        })
    }
}

/// Something that rings at one pitch when it is shaken.
#[derive(Clone, Copy, Default)]
struct Ring {
    pushed: [f32; 2],
    rung: [f32; 2],
}

impl Ring {
    fn next(&mut self, push: f32, hertz: f32, narrow: f32, dt: f32) -> f32 {
        let keeps = (-PI * hertz / narrow * dt).exp();
        let [a, b] = self.rung;
        let y = 0.5 * (1.0 - keeps * keeps) * (push - self.pushed[1]) + 2.0 * keeps * (TAU * hertz * dt).cos() * a
            - keeps * keeps * b;
        (self.pushed, self.rung) = ([push, self.pushed[0]], [y, a]);
        y
    }
}

/// Two tyres that sing: rubber that sticks and slips, over and over.
#[derive(Clone, Copy, Default)]
struct Squeal {
    turns: [f32; 2],
}

impl Squeal {
    /// `hertz` for each of the two.
    fn next(&mut self, hertz: [f32; 2], dt: f32) -> f32 {
        let voices = self.turns.iter_mut().zip(hertz).map(|(turn, hertz)| {
            *turn = (*turn + hertz * dt).fract();
            let at = TAU * *turn;
            at.sin() + 0.5 * (2.0 * at + 0.6).sin() + 0.28 * (3.0 * at + 1.9).sin()
        });
        voices.sum()
    }
}

/// Everything else about it that makes noise.
struct Rolling {
    rate: f32,
    tyres: Hiss,
    rumble: Hiss,
    air: Hiss,
    whistle: Hiss,
    stones: Hiss,
    squeal: Squeal,
    /// How rough the squeal is at this moment.
    rasp: f32,
    /// Slow changes, so that nothing sounds like a machine.
    drift: [f32; 3],
}

impl Rolling {
    fn new(rate: f32) -> Self {
        Self {
            rate,
            tyres: Hiss::new(rate, [380.0, 1300.0], 0.21),
            rumble: Hiss::new(rate, [38.0, 130.0], 0.90),
            air: Hiss::new(rate, [70.0, 420.0], 0.34),
            whistle: Hiss::new(rate, [900.0, 3800.0], 0.115),
            stones: Hiss::new(rate, [900.0, 5200.0], 0.30),
            squeal: Squeal::default(),
            rasp: 0.0,
            drift: [0.0; 3],
        }
    }
}

/// The voice of a car. It lasts for as long as somebody holds its wishes.
pub struct Driving {
    wishes: Arc<Wishes<12>>,
    engine: Engine,
    rolling: Rolling,
    chance: Chance,
    ears: Ears,
    now: [f32; 7],
}

impl Driving {
    pub fn new(recorded: Recorded, wishes: Arc<Wishes<12>>) -> Self {
        Self {
            wishes,
            engine: Engine {
                recorded,
                exhaust: Exhaust { since: 1.0, lasts: 1e-3, push: 0.0, pipes: [Ring::default(); 6] },
                firings: [None; 12],
                turn: 0.0,
                next: 0,
                low: 0.0,
            },
            rolling: Rolling::new(48_000.0),
            chance: Chance(0x2545_f491),
            ears: Ears::default(),
            now: Motor::SILENT.numbers()[5..].try_into().expect("seven are left"),
        }
    }
}

impl Sound for Driving {
    fn process(&mut self, out: &mut [Frame], dt: f64, _: &Info) {
        let numbers = self.wishes.get();
        let placing = Placing::from_numbers(numbers[..5].try_into().expect("there are twelve"));
        if !self.ears.hear(&placing) {
            return;
        }
        let dt = dt as f32;
        if (self.rolling.rate * dt - 1.0).abs() > 1e-3 {
            self.rolling = Rolling::new(1.0 / dt);
        }
        let count = out.len().max(1) as f32;
        let part = (1.0 - (-count * dt / 0.04).exp()) / count;
        let step: [f32; 7] = std::array::from_fn(|index| (numbers[index + 5] - self.now[index]) * part);

        let [_, revs, load, speed, rolls, rough, slides] = self.now;
        let quick = |at: f32, slope: f32| slope * (speed.abs().max(0.2) / at).log10();
        let work = load * (0.4 + 0.6 * share_of(revs));
        let engine = amplitude(-3.5 + 9.5 * share_of(revs).powf(0.8) + 6.0 * work);
        let grounded = amplitude(quick(14.0, 30.0).min(14.0)) * rolls;
        let tyres = grounded * (1.0 - 0.6 * rough) * amplitude(-4.0);
        let rumble = grounded * amplitude(-6.0 + 7.0 * rough);
        let stones = amplitude(quick(6.0, 22.0).min(9.0) - 10.0) * rolls * rough * (1.0 + 1.6 * slides);
        let air = amplitude((quick(14.0, 52.0) - 13.0).min(8.0));
        let sings = slides * slides * (1.0 - rough) * 0.030;
        let scrapes = slides * amplitude(-2.0);

        let drift = &mut self.rolling.drift;
        for slow in &mut *drift {
            *slow += (self.chance.next() * 5.0 - *slow) * (count * dt * 7.0).min(1.0);
        }
        let pitches = [(735.0, drift[0]), (890.0, drift[1])].map(|(it, slow)| it * (1.0 + 0.10 * slow));
        let swells = (1.0 + 1.3 * drift[2]).clamp(0.3, 1.8);
        // No engine turns quite evenly.
        let uneven = 1.0 + 0.02 * drift[0];

        for frame in &mut *out {
            for (now, step) in self.now.iter_mut().zip(step) {
                *now += step;
            }
            let motor = if self.now[0] > 1e-3 {
                let revs = (self.now[1] * uneven).clamp(300.0, 9000.0);
                self.engine.next(revs, self.now[2], dt, &mut self.chance) * self.now[0] * engine
            } else {
                0.0
            };
            let noise = [self.chance.next(), self.chance.next()];
            // Most of it is quiet, and now and then a stone cracks.
            let cracks = noise.map(|it| it.powi(7) * 2.2);
            let rolling = &mut self.rolling;
            let mut sum = [motor; 2];
            for (hiss, noise, loud) in [
                (&mut rolling.tyres, noise, tyres + scrapes),
                (&mut rolling.rumble, noise, rumble),
                (&mut rolling.air, noise, air),
                (&mut rolling.whistle, noise, air * 0.55),
                (&mut rolling.stones, cracks, stones),
            ] {
                let heard = hiss.next(noise);
                for (sum, heard) in sum.iter_mut().zip(heard) {
                    *sum += heard * loud;
                }
            }
            if sings > 1e-4 {
                rolling.rasp += (noise[0] * 9.0 - rolling.rasp) * (380.0 * dt).min(1.0);
                let voice = rolling.squeal.next(pitches, dt) * sings * swells * (1.0 + 0.8 * rolling.rasp);
                sum = sum.map(|it| it + voice);
            }
            *frame = Frame::new(sum[0], sum[1]);
        }
        self.ears.place(out, &placing, dt, true);
    }

    fn finished(&self) -> bool {
        Arc::strong_count(&self.wishes) == 1
    }
}
