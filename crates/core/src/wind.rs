//! The wind: one for the whole island, worked out from nothing but the time. Leaves and grass, cloth
//! and hair, smoke, rain, the clouds and the sound of it all ask here, the shaders through wind.wgsl.
//! So a gust bends a palm, fills a shirt and is heard at the same moment, and all of it goes the same
//! way.

use std::f64::consts::TAU;

use glam::{DVec2, Vec2, dvec2, vec2};

use crate::right_of;

/// Which way the trade wind blows, as east and south: all year it comes from the east-south-east. The
/// waves run that way, too.
pub const TRADE: Vec2 = vec2(-0.93, -0.3676);
/// The breeze as it is most of the time, in metres a second.
pub const USUAL: f32 = 2.8;
/// How fast the clouds drift. High up the wind is stronger, and hardly ever turns.
pub const ALOFT: f32 = 6.3;
/// Gusts come from further up, where it is so many times faster than between the houses.
const CARRIED: f64 = 1.7;
/// By how much it is stronger in the heaviest rain.
const IN_RAIN: f32 = 0.5;
/// It comes and goes and turns a little: seconds from one time to the next, where in that it begins,
/// and by how many metres a second it changes along the trade wind and to the right of that.
const SWELLS: [(f64, f64, DVec2); 4] = [
    (89.0, 0.9, dvec2(0.75, 0.15)),
    (37.0, 2.2, dvec2(0.45, -0.20)),
    (131.0, 0.4, dvec2(0.10, 0.50)),
    (53.0, 4.0, dvec2(0.0, 0.35)),
];

/// The wind at a moment.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wind {
    /// Which way it blows, as east and south, one metre long.
    pub way: Vec2,
    /// Metres a second in the open, between its gusts and its lulls.
    pub speed: f32,
    /// How far its gusts have come, east and south, in metres.
    pub gone: Vec2,
}

impl Wind {
    /// The wind at so many seconds of the clock that everything in it moves by, while it rains so hard,
    /// from 0 to 1.
    pub fn at(time: f32, rain: f32) -> Self {
        let time = f64::from(time);
        // Along the trade wind, and to the right of it.
        let usual = dvec2(f64::from(USUAL), 0.0);
        let (mut velocity, mut gone) = (usual, usual * time);
        for (seconds, begins, by) in SWELLS {
            let turns = TAU / seconds;
            let (sin, cos) = (turns * time + begins).sin_cos();
            velocity += by * sin;
            gone -= by * cos / turns;
        }
        let on_the_plan = |it: DVec2| TRADE * it.x as f32 + right_of(TRADE) * it.y as f32;
        let velocity = on_the_plan(velocity);
        Self {
            way: velocity.normalize_or(TRADE),
            speed: velocity.length() * (1.0 + IN_RAIN * rain),
            gone: on_the_plan(gone * CARRIED),
        }
    }

    /// How far it has gone since an earlier moment, east and south: so far has it taken along what flies.
    pub fn since(&self, then: &Wind) -> Vec2 {
        (self.gone - then.gone) / CARRIED as f32
    }

    /// How fast it is at a place, in metres a second. Matches `wind_at` in wind.wgsl.
    pub fn here(&self, place: Vec2) -> f32 {
        self.speed * (0.5 + gust(place - self.gone))
    }

    /// How fast it is there and which way it goes, as east and south.
    pub fn velocity(&self, place: Vec2) -> Vec2 {
        self.way * self.here(place)
    }
}

/// How strong the gusts are, from 0 in a lull to 1, at a place that goes along with them: patches of 40
/// to 200 m, with crooked fronts, so that no two are alike.
fn gust(place: Vec2) -> f32 {
    let (along, aside) = (place.dot(TRADE), place.dot(right_of(TRADE)));
    let front = 0.067 * along + 0.9 * (0.031 * aside).sin();
    let waves = 0.50 * front.sin() + 0.30 * (0.151 * along - 0.058 * aside + 1.3).sin() + 0.34 * (0.027 * along + 0.045 * aside + 2.1).sin();
    let share = (0.5 + 0.5 * waves).clamp(0.0, 1.0);
    share * share * (3.0 - 2.0 * share)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_is_a_breeze_that_comes_and_goes_and_turns_a_little() {
        let hour = || (0..3600).map(|second| Wind::at(second as f32, 0.0));
        let speeds: Vec<f32> = hour().map(|it| it.speed).collect();
        let (least, most) = speeds.iter().fold((f32::MAX, 0.0_f32), |(a, b), it| (a.min(*it), b.max(*it)));
        assert!((1.2..2.2).contains(&least) && (3.5..4.5).contains(&most), "{least} to {most} m/s");
        let turned = hour().map(|it| it.way.angle_to(TRADE).to_degrees().abs()).fold(0.0, f32::max);
        assert!((10.0..35.0).contains(&turned), "{turned} degrees off the trade wind");
        // Nothing of it jumps.
        let changes = hour().zip(hour().skip(1)).map(|(a, b)| (b.way * b.speed - a.way * a.speed).length());
        assert!(changes.fold(0.0, f32::max) < 0.3);
        assert!(Wind::at(100.0, 1.0).speed > 1.3 * Wind::at(100.0, 0.0).speed, "it blows harder in the rain");
    }

    #[test]
    fn at_one_place_there_are_gusts_and_lulls() {
        let there: Vec<f32> = (0..6000).map(|it| Wind::at(0.1 * it as f32, 0.0).here(vec2(1157.0, -2231.0))).collect();
        let (least, most) = there.iter().fold((f32::MAX, 0.0_f32), |(a, b), it| (a.min(*it), b.max(*it)));
        assert!((0.7..1.6).contains(&least) && (4.0..6.2).contains(&most), "{least} to {most} m/s");
        // From one gust to the next it takes as long as a breath or two, and not a minute.
        let mean = there.iter().sum::<f32>() / there.len() as f32;
        let rises = there.windows(2).filter(|it| it[0] < mean && it[1] >= mean).count();
        assert!((25..90).contains(&rises), "{rises} gusts in ten minutes");
    }

    #[test]
    fn gusts_travel_with_the_wind() {
        let place = vec2(-900.0, 1500.0);
        for time in [0.0, 700.0, 20_000.0] {
            let (now, later) = (Wind::at(time, 0.0), Wind::at(time + 2.0, 0.0));
            let came = later.gone - now.gone;
            assert!(came.normalize().dot(now.way) > 0.98, "they go where it blows");
            assert!((came.length() / 2.0 / now.speed - CARRIED as f32).abs() < 0.1, "{came}");
            let (here, there) = (now.here(place) / now.speed, later.here(place + came) / later.speed);
            assert!((here - there).abs() < 2e-3, "what was here is there now: {here} and {there}");
        }
    }
}
