//! What one hears of a scooter or a car that somebody else drives, from wherever the camera is: of one that has been
//! called for the player, or of the closest one that somebody drives for their life.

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

    /// A door falls shut.
    pub fn shut(&mut self) {
        self.add("door", 0.0);
    }
}
