//! What one hears of a scooter or a car that somebody else drives for the player, from
//! wherever the camera is.

use super::*;

/// As loud as that it is up to so many metres away, and further than the last ones nobody hears it.
const CLOSE: f32 = 4.5;
const FAR: f32 = 150.0;

impl Hearing {
    pub(super) fn hired(&mut self, play: &Play, eye: Vec3, ahead: Vec2, seconds: f32) -> Option<CarNoise> {
        let it = play.hired()?;
        let offset = it.place() - eye;
        let metres = offset.length();
        if metres > FAR {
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
        let level = -20.0 * (metres / CLOSE).max(1.0).log10();
        let flat = vec2(offset.x, offset.z);
        let side = flat.dot(vec2(-ahead.y, ahead.x)) / flat.length().max(CLOSE);
        let placing = Placing { level, side: 0.8 * side, width: 0.6 / (metres / CLOSE).max(1.0), clear: CLEAR / (1.0 + metres / 45.0), pitch: 1.0 };
        Some(CarNoise { placing, runs: 1.0, revs, load: self.load, speed, rolls: (speed / 0.5).min(1.0), rough: 0.0, slides: 0.0 })
    }

    /// A door falls shut.
    pub fn shut(&mut self) {
        self.add("door", 0.0);
    }
}
