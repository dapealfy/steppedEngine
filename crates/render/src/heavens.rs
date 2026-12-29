//! What stands in the sky at a time of day: the sun, across from it the moon, which of
//! the two throws the shadows, and how far night has fallen.

use glam::{Vec3, Vec4, vec4};
use studio_core::Sun;

/// So many degrees high the sun no longer lights even the clouds, and the moon begins to.
const HANDOVER: f32 = -2.2;
/// And until it is so much higher again, whatever it gives then is not to be told from nothing.
const HARDLY: f32 = 0.3;
/// So low the moon is as bright as it gets.
const MOONLIT: f32 = -12.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Heavens {
    /// Which way the sun is, also when it is below the horizon.
    pub sun: Vec3,
    pub moon: Vec3,
    /// How much of its light the moon gives, from 0 to 1. Then it throws the shadows.
    pub moonlit: f32,
    /// How far night has fallen, from 0 to 1.
    pub night: f32,
    /// How bright windows and signs are: from 0 by day to 1 from sunset on.
    pub dusk: f32,
    /// How far the sun is down, as `evening` in frame.wgsl: from 0 two degrees above the
    /// horizon to 1 one degree below it. So much of the light of lamps is to be seen.
    pub evening: f32,
    /// How many of the lamps in the streets burn, from 0 to 1.
    pub lamps: f32,
    /// How many people have gone to bed, from 0 to 1.
    pub late: f32,
    /// 1 for a sun that is about to rise, 0 for one that has set.
    pub dawn: f32,
    /// Neither sun nor moon has any light to speak of, and the shadows are those of the moon already.
    pub between: bool,
    /// The same, and also right after the sun has taken over from the moon in the morning.
    pub faint: bool,
}

/// From 0 to 1 as something goes from one number to another, without edges.
pub fn share(from: f32, to: f32, it: f32) -> f32 {
    let t = ((it - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

impl Heavens {
    pub fn of(sun: Sun) -> Self {
        let height = sun.elevation;
        let direction = sun.direction();
        // It rises in the evening, and never stands so high that shadows get short.
        let moon = Sun { azimuth: sun.azimuth + 150.0, elevation: 12.0 + 38.0 * (1.0 - (height / 28.0).exp()) };
        let dawn = share(-0.35, 0.35, sun.azimuth.to_radians().sin());
        let moonlit = share(HANDOVER, MOONLIT, height);
        // In the morning those who get up early are awake.
        let asleep = [share(-15.0, -70.0, height), 0.8 * share(2.0, -7.0, height)];
        Self {
            sun: direction,
            moon: moon.direction(),
            moonlit,
            night: share(-1.0, -9.0, height),
            dusk: 1.0 - share(0.02, 0.17, direction.y),
            evening: 1.0 - share(-0.0175, 0.0349, direction.y),
            lamps: ((1.5 - height) / 4.5).clamp(0.0, 1.0),
            late: asleep[0] + (asleep[1] - asleep[0]) * dawn,
            dawn,
            between: height < HANDOVER && moonlit < 0.06,
            faint: height < HANDOVER + HARDLY && moonlit < 0.06,
        }
    }

    /// Which way the light is that throws the shadows.
    pub fn light(&self) -> Vec3 {
        if self.moonlit > 0.0 || self.between { self.moon } else { self.sun }
    }

    /// For `day`, `moon` and `lamps` in frame.wgsl.
    pub fn uniforms(&self) -> [Vec4; 3] {
        [self.sun.extend(self.night), self.moon.extend(self.moonlit), vec4(self.dusk, self.lamps, self.late, self.dawn)]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn evening(elevation: f32) -> Heavens {
        Heavens::of(Sun { azimuth: 262.0, elevation })
    }

    #[test]
    fn the_day_knows_nothing_of_the_night() {
        for height in [2.0, 6.0, 40.0, 90.0] {
            for azimuth in [75.0, 262.0] {
                let it = Heavens::of(Sun { azimuth, elevation: height });
                assert_eq!([it.moonlit, it.night, it.late, it.lamps, it.evening], [0.0; 5], "at {height}");
                assert_eq!(it.light(), it.sun);
            }
        }
        assert!(evening(4.0).dusk > 0.5 && evening(11.0).dusk == 0.0);
    }

    #[test]
    fn the_moon_takes_over_while_nothing_throws_shadows() {
        let mut before = evening(5.0);
        for step in 0..500 {
            let now = evening(5.0 - 0.05 * step as f32);
            if before.light().dot(now.light()) < 0.99 {
                assert!(now.moonlit < 0.01 && now.sun.y < -0.03, "the shadows jump at {}", now.sun.y);
            }
            assert!((now.night - before.night).abs() < 0.02 && (now.moonlit - before.moonlit).abs() < 0.02);
            before = now;
        }
        // In the morning it is the other way round.
        let morning = |step: i32| Heavens::of(Sun { azimuth: 95.0, elevation: -4.0 + 0.005 * step as f32 });
        let [moon, sun] = (1..800).map(|step| [morning(step - 1), morning(step)]).find(|[last, now]| last.light() != last.sun && now.light() == now.sun).unwrap();
        assert!(moon.faint && sun.faint && !morning(800).faint, "nobody sees from where the light comes as the sun takes over");
        assert_eq!((before.moonlit, before.night, before.lamps), (1.0, 1.0, 1.0));
        assert!(before.moon.y > 0.35 && before.moon.dot(before.sun) < -0.6, "it stands across from the sun");
    }
}
