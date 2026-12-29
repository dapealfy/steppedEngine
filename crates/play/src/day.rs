//! The clock of the game. A minute of it takes two seconds, with the story and without it, so a day and
//! a night together last 48 minutes. Where the sun stands follows from the hour, and from the sun
//! follows everything else: the light, the lamps, what one hears, and who is still awake.

use std::f64::consts::PI;

use glam::{Vec2, vec2};
use studio_core::Sun;

/// So many seconds of ours a minute of the game takes.
const MINUTE: f64 = 2.0;
/// And so many a whole day.
pub const LASTS: f32 = (24.0 * 60.0 * MINUTE) as f32;
/// The hours at which the sun comes up and goes down on this island, and where it does that, in
/// degrees clockwise from north.
const UP: f64 = 6.0;
const DOWN: f64 = 18.0;
const EAST: f64 = 97.0;
const WEST: f64 = 263.0;
/// How high it gets, and how deep. It never stands right above him, where nothing has a shadow
/// beside it.
const NOON: f64 = 62.0;
/// He sleeps until it is dark, if he goes to bed between these hours, or else until the morning.
const BY_DAY: [f32; 2] = [5.5, 16.0];
const DARK: f32 = 19.5;
const MORNING: f32 = 6.6;

/// What time it is, in hours since the midnight before the day on which it began to run. Between two
/// frames hardly any of that goes by, so it takes more digits than anything else here.
#[derive(Clone, Copy, Debug, PartialEq, PartialOrd)]
pub struct Clock(f64);

impl Clock {
    /// Whatever comes after midnight counts on from 24.
    pub fn at(hour: f32) -> Self {
        Self(hour.into())
    }

    /// When the sun stands as high as that: before noon if it is in the east, or else after it.
    pub fn by(sun: Sun) -> Self {
        let from_horizon = (f64::from(sun.elevation) / NOON).clamp(-1.0, 1.0).asin() * (DOWN - UP) / PI;
        Self(if sun.azimuth.rem_euclid(360.0) < 180.0 { UP + from_horizon } else { DOWN - from_horizon })
    }

    /// So many seconds of ours go by. If it has to stay before some hour, it stops there.
    pub fn go_on(&mut self, seconds: f32, until: Option<f32>) {
        let later = self.0 + f64::from(seconds) / (60.0 * MINUTE);
        self.0 = until.map_or(later, |it| later.min(f64::from(it).max(self.0)));
    }

    /// So many seconds of ours go by at once, but it gets no later than the next time that it is this hour of the day.
    pub fn hurry(&mut self, seconds: f32, hour: f32) {
        let left = (f64::from(hour) - self.0).rem_euclid(24.0);
        // Whoever hurries it knows only how late it was a moment ago. By now it may be a little later than that hour, and not
        // a whole day too early.
        if left < 23.9 {
            self.0 += (f64::from(seconds) / (60.0 * MINUTE)).min(left);
        }
    }

    /// The hour of the day, from 0 to 24.
    pub fn hour(self) -> f32 {
        self.0.rem_euclid(24.0) as f32
    }

    pub fn sun(self) -> Sun {
        let Vec2 { x: azimuth, y: elevation } = self.sun_over();
        Sun { azimuth, elevation }
    }

    /// Where the sun stands, as the film writes it down: degrees clockwise from north, and above the
    /// horizon.
    pub(crate) fn sun_over(self) -> Vec2 {
        let since = (self.0 - UP).rem_euclid(24.0);
        let long = DOWN - UP;
        let azimuth = if since < long { EAST + (WEST - EAST) * since / long } else { WEST + (360.0 + EAST - WEST) * (since - long) / (24.0 - long) };
        vec2(azimuth.rem_euclid(360.0) as f32, (NOON * (PI * since / long).sin()) as f32)
    }

    /// When he gets up again who goes to bed now.
    pub(crate) fn wakes(self) -> Self {
        Self::at(if (BY_DAY[0]..BY_DAY[1]).contains(&self.hour()) { DARK } else { MORNING })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// How the hour changes in so many seconds, as frames of that length make it.
    fn hours_in(seconds: f32, frame: f32) -> f32 {
        let mut clock = Clock::at(17.0);
        (0..(seconds / frame).round() as u32).for_each(|_| clock.go_on(frame, None));
        (clock.0 - 17.0) as f32
    }

    #[test]
    fn a_minute_of_the_game_takes_two_seconds() {
        for frame in [1.0 / 120.0, 1.0 / 60.0, 1.0 / 28.0, 0.1] {
            let minutes = 60.0 * hours_in(60.0, frame);
            assert!((minutes - 30.0).abs() < 0.06, "{minutes} in a minute, at {frame} s a frame");
        }
        let mut clock = Clock::at(9.0);
        clock.go_on(LASTS, None);
        assert!((clock.0 - 33.0).abs() < 1e-3 && (clock.hour() - 9.0).abs() < 1e-3, "{clock:?} after a whole day");
        assert_eq!(LASTS, 48.0 * 60.0);
    }

    #[test]
    fn whoever_hurries_stops_at_the_hour_that_they_wait_for() {
        let mut clock = Clock::at(22.0);
        clock.hurry(120.0, 6.0);
        assert!((clock.hour() - 23.0).abs() < 1e-3);
        clock.hurry(LASTS, 6.0);
        assert!((clock.hour() - 6.0).abs() < 1e-3 && clock > Clock::at(24.0), "{clock:?}");
    }

    #[test]
    fn the_sun_goes_around_without_a_jump() {
        let sun = |hour: f32| Clock::at(hour).sun_over();
        assert!(sun(6.0).y.abs() < 1e-3 && sun(18.0).y.abs() < 1e-3);
        assert!((sun(12.0) - vec2(180.0, 62.0)).length() < 1e-3);
        assert!((sun(0.0) - vec2(0.0, -62.0)).length() < 1e-3 || (sun(0.0) - vec2(360.0, -62.0)).length() < 1e-3);
        for step in 0..960 {
            let (now, then) = (sun(step as f32 / 40.0), sun((step + 1) as f32 / 40.0));
            let turned = (then.x - now.x).rem_euclid(360.0);
            assert!((0.2..0.6).contains(&turned) && (then.y - now.y).abs() < 0.6, "{now} and then {then}");
        }
    }

    #[test]
    fn it_begins_where_the_sun_stands() {
        for step in 0..240 {
            let hour = 0.1 * step as f32 + 0.05;
            let again = Clock::by(Clock::at(hour).sun()).hour();
            assert!((again - hour).abs() < 0.01, "{again} instead of {hour}");
        }
        // The sun of the island as one gets it, one straight above, and one that no hour has.
        let by = |azimuth, elevation| Clock::by(Sun { azimuth, elevation }).hour();
        assert!((by(118.0, 34.0) - 8.22).abs() < 0.01 && by(180.0, 90.0) == 12.0 && by(300.0, -90.0) == 0.0);
    }

    #[test]
    fn it_stops_where_the_night_has_to_last() {
        let mut clock = Clock::at(23.9);
        clock.go_on(60.0, Some(28.5));
        assert!((clock.hour() - 0.4).abs() < 1e-3, "after midnight it goes on: {clock:?}");
        clock.go_on(LASTS, Some(28.5));
        assert_eq!(clock.hour(), 4.5);
        // What is over already does not come back.
        clock.go_on(10.0, Some(5.0));
        assert_eq!(clock.hour(), 4.5);
    }

    #[test]
    fn he_never_sleeps_for_longer_than_a_night() {
        for hour in 0..24 {
            let sleeps = (Clock::at(hour as f32).wakes().hour() - hour as f32).rem_euclid(24.0);
            assert!((1.0..16.0).contains(&sleeps), "{sleeps} hours from {hour}");
        }
    }
}
