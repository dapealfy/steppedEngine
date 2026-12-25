//! The highest waves of the sea, for whatever floats on it. The renderer draws
//! thousands of waves, but a few hundred of them carry nearly all of its height.

use glam::Vec2;

/// One wave.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Wave {
    /// Radians that it turns by with every metre to the east and to the south.
    pub turns: Vec2,
    /// And with every second.
    pub speed: f32,
    /// How high it is at the origin when time begins, and a quarter of a turn later.
    pub height: Vec2,
    /// Water has to be so deep for the first of it to come in, and for all of it.
    pub depths: [f32; 2],
}

/// The sea at every place and time.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Swell {
    pub waves: Vec<Wave>,
}

impl Swell {
    /// How far the sea stands above its level at a place, where it is so many
    /// metres deep, after so many seconds.
    pub fn height(&self, place: Vec2, depth: f32, time: f32) -> f32 {
        let share = |[low, high]: [f32; 2]| {
            let x = ((depth - low) / (high - low)).clamp(0.0, 1.0);
            x * x * (3.0 - 2.0 * x)
        };
        let one = |wave: &Wave| {
            let all = share(wave.depths);
            if all == 0.0 {
                return 0.0;
            }
            let (sin, cos) = (wave.turns.dot(place) - wave.speed * time).sin_cos();
            all * (wave.height.x * cos - wave.height.y * sin)
        };
        self.waves.iter().map(one).sum()
    }
}
