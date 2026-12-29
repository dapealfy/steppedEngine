//! What one hears of a scooter or a car that somebody else drives, from wherever the camera is: of one that has been
//! called for the player, or of the closest one that somebody drives for their life. And the engines of the traffic
//! around him, of which the two closest cars and the two closest scooters are heard.

use studio_core::right_of;

use super::*;
use crate::traffic::Vehicle;

/// As loud as that it is up to so many metres away, and further than the last ones nobody hears it.
const CLOSE: f32 = 4.5;
const FAR: f32 = 150.0;
/// Whoever drives for their life is so many decibels louder. The tyres squeal if they brake harder than this, in metres a
/// second, every second, or turn round in the road.
const ROARS: f32 = 5.0;
const SQUEALS: (f32, f32) = (-5.0, 0.8);

/// The engines of the traffic: two of cars, and two of scooters. How loud they are from close by, in decibels, so many
/// metres away they have lost half of their power, and further than the last ones nobody hears them.
pub const MOTORS: [[&str; 2]; 2] = [["engine_car", "engine_car2"], ["engine_bike", "engine_bike2"]];
const PURRS: [f32; 2] = [-5.0, -3.0];
const HALF: f32 = 7.0;
const HEARD: f32 = 70.0;
/// Seconds in which one comes and goes, so that nobody hears that another one is closer now.
const SWAPS: f32 = 0.25;

/// Whose engine that is, and how much one hears of it, from 0 to 1.
#[derive(Clone, Copy, Default)]
pub(super) struct Motor {
    key: Option<u32>,
    share: f32,
    placing: Option<Placing>,
}

/// How an engine sounds to somebody who looks `ahead`, and from whom it is as far away as that.
fn engine_at(offset: Vec3, ahead: Vec2) -> Placing {
    let (metres, flat) = (offset.length(), vec2(offset.x, offset.z));
    let far = (metres / CLOSE).max(1.0);
    let side = 0.8 * flat.dot(right_of(ahead)) / flat.length().max(CLOSE);
    Placing { level: -20.0 * far.log10(), side, width: 0.6 / far, clear: CLEAR / (1.0 + metres / 45.0), pitch: 1.0 }
}

/// How his own engine sounds to the camera that films him on his way. It is not that much quieter from far away, so that he
/// doesn't get lost in the noise around it.
pub(super) fn filmed(offset: Vec3, ahead: Vec2) -> Placing {
    let far = engine_at(offset, ahead);
    Placing { level: 0.6 * far.level, ..far }
}

impl Hearing {
    pub(super) fn hired(&mut self, play: &Play, eye: Vec3, ahead: Vec2, seconds: f32) -> Option<CarNoise> {
        self.engine(play.hired()?, eye, ahead, seconds)
    }

    pub(super) fn races_by(&mut self, play: &Play, eye: Vec3, ahead: Vec2, seconds: f32) -> Option<CarNoise> {
        let it = play.traffic.as_ref()?.races_by(vec2(eye.x, eye.z))?;
        let mut noise = self.engine(it, eye, ahead, seconds)?;
        noise.placing.level += ROARS;
        let squeals = it.speed > 2.0 && (it.pushes() < SQUEALS.0 || it.turns_round_now());
        self.slides += (if squeals { SQUEALS.1 } else { 0.0 } - self.slides) * smoothing(seconds, 0.08);
        Some(CarNoise { slides: self.slides, ..noise })
    }

    /// The engine and the tyres of one of the traffic.
    fn engine(&mut self, it: &Vehicle, eye: Vec3, ahead: Vec2, seconds: f32) -> Option<CarNoise> {
        let offset = it.place() - eye;
        if offset.length() > FAR {
            return None;
        }
        let (speed, fast) = (it.speed, (it.speed / it.kind.top).min(1.0));
        // To keep its pace it needs a little, and more to get faster.
        let throttle = if it.pushes() < -0.25 || speed < 0.1 { 0.0 } else { (0.14 + 0.45 * fast + 0.30 * it.pushes()).clamp(0.0, 1.0) };
        let (revs, pull) = match it.kind.class {
            Class::Scooter => (self.gearbox.approach(1500.0 + 2300.0 * throttle + 1900.0 * fast, seconds), 0.7),
            _ => self.gearbox.turn(speed, throttle, seconds),
        };
        self.load += (throttle * pull - self.load) * smoothing(seconds, 0.12);
        Some(CarNoise { placing: engine_at(offset, ahead), runs: 1.0, revs, load: self.load, speed, rolls: (speed / 0.5).min(1.0), rough: 0.0, slides: 0.0 })
    }

    /// The engines of the traffic around somebody.
    pub(super) fn motors(&mut self, play: &Play, (eye, ahead): (Vec3, Vec2), seconds: f32) -> Vec<Noise> {
        let mut noises = Vec::new();
        let Some(traffic) = play.traffic.as_ref() else { return noises };
        for (class, slots) in self.motors.iter_mut().enumerate() {
            let mut close: Vec<(f32, &Vehicle)> = traffic.running().filter(|it| usize::from(it.kind.class == Class::Scooter) == class)
                .map(|it| (it.place().distance(eye), it)).filter(|it| it.0 < HEARD).collect();
            close.sort_by(|a, b| a.0.total_cmp(&b.0));
            close.truncate(slots.len());
            // Whoever is heard already stays where they are.
            let new: Vec<u32> = close.iter().map(|it| it.1.key).filter(|key| slots.iter().all(|it| it.key != Some(*key))).collect();
            let mut new = new.into_iter();
            for (slot, sound) in slots.iter_mut().zip(MOTORS[class]) {
                let own = close.iter().find(|it| Some(it.1.key) == slot.key);
                if let Some((metres, it)) = own {
                    let offset = it.place() - eye;
                    let flat = vec2(offset.x, offset.z);
                    let fast = (it.speed / it.kind.top).min(1.0);
                    let pushes = it.pushes().clamp(0.0, 3.0) / 3.0;
                    // It sounds higher as long as it comes closer.
                    let towards = -it.velocity().dot(offset / metres.max(1.0));
                    let fades = ((HEARD - metres) / (0.35 * HEARD)).clamp(0.0, 1.0);
                    let level = PURRS[class] + 7.0 * fast + 3.0 * pushes - 10.0 * (1.0 + (metres / HALF).powi(2)).log10() + 20.0 * fades.max(1e-3).log10();
                    slot.placing = Some(Placing {
                        level,
                        side: 0.85 * flat.dot(right_of(ahead)) / flat.length().max(5.0),
                        width: 0.4 / (metres / 6.0).max(1.0),
                        clear: CLEAR / (1.0 + metres / 30.0),
                        pitch: (0.62 + 0.75 * fast + 0.18 * pushes) * (1.0 + towards / 340.0),
                    });
                    slot.share = (slot.share + seconds / SWAPS).min(1.0);
                } else {
                    slot.share -= seconds / SWAPS;
                    if slot.share <= 0.0 {
                        *slot = Motor { key: new.next(), ..Motor::default() };
                    }
                }
                if let Some(placing) = slot.placing.filter(|_| slot.share > 0.0) {
                    let level = placing.level + 20.0 * slot.share.max(1e-3).log10();
                    if level > FAINT {
                        noises.push(Noise { key: 0, sound, placing: Placing { level, ..placing } });
                    }
                }
            }
        }
        noises
    }

    /// A door falls shut.
    pub fn shut(&mut self) {
        self.add("door", 0.0);
    }
}
