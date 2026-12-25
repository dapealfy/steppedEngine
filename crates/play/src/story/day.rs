//! The day goes by while the player has Rafael: where the sun stands at an hour, and when he wakes
//! up who has gone to bed.

use std::f32::consts::PI;

use glam::{Vec2, vec2};

/// The hours at which the sun comes up and goes down on this island, and where it does that, in
/// degrees clockwise from north.
const UP: f32 = 6.0;
const DOWN: f32 = 18.0;
const EAST: f32 = 97.0;
const WEST: f32 = 263.0;
/// How high it gets, and how deep. It never stands right above him, where nothing has a shadow
/// beside it.
const NOON: f32 = 62.0;
/// He sleeps until it is dark, if he goes to bed between these hours, or else until the morning.
const BY_DAY: [f32; 2] = [5.5, 16.0];
const DARK: f32 = 19.5;
const MORNING: f32 = 6.6;

/// Where the sun stands: degrees clockwise from north, and above the horizon.
pub fn sun(hour: f32) -> Vec2 {
    let since = (hour - UP).rem_euclid(24.0);
    let long = DOWN - UP;
    let azimuth = if since < long { EAST + (WEST - EAST) * since / long } else { WEST + (360.0 + EAST - WEST) * (since - long) / (24.0 - long) };
    vec2(azimuth.rem_euclid(360.0), NOON * (PI * since / long).sin())
}

/// When he gets up again who goes to bed at that hour.
pub fn wakes(hour: f32) -> f32 {
    if (BY_DAY[0]..BY_DAY[1]).contains(&hour.rem_euclid(24.0)) { DARK } else { MORNING }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sun_goes_around_without_a_jump() {
        assert!(sun(UP).y.abs() < 1e-3 && sun(DOWN).y.abs() < 1e-3);
        assert!((sun(12.0) - vec2(180.0, NOON)).length() < 1e-3);
        assert!((sun(0.0) - vec2(0.0, -NOON)).length() < 1e-3 || (sun(0.0) - vec2(360.0, -NOON)).length() < 1e-3);
        for step in 0..960 {
            let (now, then) = (sun(step as f32 / 40.0), sun((step + 1) as f32 / 40.0));
            let turned = (then.x - now.x).rem_euclid(360.0);
            assert!((0.2..0.6).contains(&turned) && (then.y - now.y).abs() < 0.6, "{now} and then {then}");
        }
    }

    #[test]
    fn he_never_sleeps_for_longer_than_a_night() {
        for hour in 0..24 {
            let sleeps = (wakes(hour as f32) - hour as f32).rem_euclid(24.0);
            assert!((1.0..16.0).contains(&sleeps), "{sleeps} hours from {hour}");
        }
    }
}
