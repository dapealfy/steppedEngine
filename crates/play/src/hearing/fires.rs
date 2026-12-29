//! What one hears of fires: the crackle and the roar of what burns, and the bang of an explosion,
//! which takes its time to get to somebody far away. Houses and hills throw it back, duller and
//! later.

use glam::{Vec2, Vec3, vec2};

use super::survey::Sum;
use super::{CLEAR, Hearing, Noise};
use crate::Play;
use crate::math::smoothing;

/// The names of its short sounds in the library, and of the one that goes on.
pub const SHORT: [&str; 1] = ["blast"];
pub const BURNS: &str = "blaze";
/// So many metres sound goes in a second.
const GOES: f32 = 340.0;
/// How loud a car that is all in flames is from close by, in decibels, and so many metres away it has
/// lost half of its power.
const ROARS: f32 = 9.0;
const CARRIES: f32 = 7.0;
/// How loud the explosion of a car is from 15 m away, in decibels. Any louder, and what keeps the
/// loudspeakers from clipping would press the bang down to the roar that follows it.
const LOUD: f32 = 20.0;
/// What comes of a bang: so many seconds later, by so many decibels quieter, with nothing left
/// above so many hertz, and so much deeper.
const BANGS: [(f32, f32, f32, f32); 4] = [(0.0, 0.0, CLEAR, 1.0), (0.05, -8.0, 900.0, 0.55), (0.42, -11.0, 1300.0, 0.86), (1.05, -16.0, 700.0, 0.72)];

/// A bang that is still on its way.
struct Bang {
    at: Vec3,
    /// 1 for that of a car.
    strong: f32,
    /// Seconds since then, and how many of [`BANGS`] have been heard.
    since: f32,
    heard: usize,
}

#[derive(Default)]
pub struct Bangs {
    all: Vec<Bang>,
    /// How loud what burns is that one hears.
    roar: f32,
    /// The kick into the ring of fire at the temple that one hears right now.
    kick: Option<usize>,
}

impl Hearing {
    /// Something has exploded.
    pub fn blast(&mut self, at: Vec3, strong: f32) {
        self.bangs.all.push(Bang { at, strong, since: 0.0, heard: 0 });
    }

    /// Lets explosions arrive at somebody at `eye`, `seconds` after the last time.
    pub(super) fn bangs(&mut self, eye: Vec3, seconds: f32) {
        let mut all = std::mem::take(&mut self.bangs.all);
        for it in &mut all {
            it.since += seconds;
            let way = it.at.distance(eye) / GOES;
            while let Some(&(_, quieter, clear, pitch)) = BANGS.get(it.heard).filter(|bang| it.since >= way + bang.0) {
                it.heard += 1;
                // A small one is quieter and higher.
                self.call_near("blast", it.at, LOUD + 12.0 * it.strong.log10() + quieter, clear, pitch / it.strong.powf(0.25), 6.0);
            }
        }
        all.retain(|it| it.heard < BANGS.len());
        self.bangs.all = all;
    }

    /// The foot of the white monkey that hits a pile of husks at the temple, and the husks that scatter over the floor.
    fn kicks(&mut self, play: &Play) {
        let now = play.streets.as_ref().and_then(|it| it.dance.as_ref()).and_then(|it| it.kicked(0.5));
        if let Some((kick, at)) = now
            && self.bangs.kick != Some(kick)
        {
            self.call_near("step_hard", at, 7.0, 800.0, 0.5, 1.0);
            self.call_near("step_leaves", at, 9.0, CLEAR, 0.66, 1.2);
            self.call_near("step_sand", at, 6.0, CLEAR, 0.8, 1.2);
        }
        self.bangs.kick = now.map(|it| it.0);
    }

    /// Everything that burns, for somebody at `eye` who looks along `ahead`.
    pub(super) fn burning(&mut self, play: &Play, (eye, ahead): (Vec3, Vec2), key: u64, seconds: f32) -> Option<Noise> {
        self.kicks(play);
        let mut sum = Sum::default();
        for it in play.blazes(1.0).flames.iter().filter(|it| it.loud > 0.01) {
            let metres = it.place.distance(eye);
            sum.add(vec2(it.place.x - eye.x, it.place.z - eye.z), metres, it.loud * CARRIES * CARRIES / (metres * metres + CARRIES * CARRIES));
        }
        self.bangs.roar += (sum.power - self.bangs.roar) * smoothing(seconds, 0.25);
        if self.bangs.roar < 1e-4 {
            return None;
        }
        let mut placing = sum.placing(ROARS, ahead);
        placing.level = ROARS + 10.0 * self.bangs.roar.log10();
        Some(Noise { key, sound: BURNS, placing })
    }
}
