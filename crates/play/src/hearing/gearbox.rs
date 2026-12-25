//! An automatic gearbox, to know how fast the engine turns. The physics of the
//! car knows nothing about gears: it only pushes.

use crate::math::approach;

/// Turns of the engine a minute for each metre a second, in every gear.
const GEARS: [f32; 5] = [479.0, 263.0, 173.0, 128.0, 102.0];
pub const IDLE: f32 = 850.0;
pub const MOST: f32 = 6200.0;
/// Seconds from one shift to the next, and for how long of them nothing pulls.
const REST: f32 = 0.5;
const SHIFT: f32 = 0.2;

#[derive(Debug, Default)]
pub struct Gearbox {
    gear: usize,
    revs: f32,
    rest: f32,
}

impl Gearbox {
    /// Turns of the engine a minute at a speed in metres a second, and how much of
    /// its pull arrives at the wheels.
    pub fn turn(&mut self, speed: f32, throttle: f32, seconds: f32) -> (f32, f32) {
        self.rest = (self.rest - seconds).max(0.0);
        let wheels = GEARS[self.gear] * speed;
        if self.rest == 0.0 {
            // With a heavy foot, it shifts up late and down early.
            if wheels > 2500.0 + 3100.0 * throttle && self.gear + 1 < GEARS.len() {
                (self.gear, self.rest) = (self.gear + 1, REST);
            } else if wheels < 1200.0 + 1300.0 * throttle && self.gear > 0 {
                (self.gear, self.rest) = (self.gear - 1, REST);
            }
        }
        // The clutch slips until the wheels are fast enough.
        let goal = (GEARS[self.gear] * speed).max(IDLE + 1300.0 * throttle).min(MOST);
        self.revs = approach(self.revs.max(IDLE), goal, 6500.0 * seconds);
        (self.revs, if self.rest > REST - SHIFT { 0.3 } else { 1.0 })
    }
}

impl Gearbox {
    /// An engine without gears, which gets to so many turns a minute as fast as it can.
    pub fn approach(&mut self, goal: f32, seconds: f32) -> f32 {
        self.revs = approach(self.revs.max(IDLE), goal.min(MOST), 5200.0 * seconds);
        self.revs
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Speeds up or slows down evenly, and returns the revs and gears on the way.
    fn drive(gearbox: &mut Gearbox, from: f32, to: f32, throttle: f32) -> Vec<(f32, usize)> {
        let seconds = 1.0 / 60.0;
        let steps = ((to - from).abs() / 4.0 / seconds) as usize;
        (0..=steps)
            .map(|step| {
                let speed = from + (to - from) * step as f32 / steps as f32;
                (gearbox.turn(speed, throttle, seconds).0, gearbox.gear)
            })
            .collect()
    }

    #[test]
    fn it_shifts_up_through_all_gears_and_down_again() {
        let mut gearbox = Gearbox::default();
        let faster = drive(&mut gearbox, 0.0, 44.0, 1.0);
        let slower = drive(&mut gearbox, 44.0, 0.0, 0.0);
        assert_eq!(faster.last().unwrap().1, 4);
        assert_eq!(slower.last().unwrap(), &(IDLE, 0));
        for (revs, _) in faster.iter().chain(&slower) {
            assert!((IDLE..=MOST).contains(revs), "{revs} turns a minute");
        }
        // One gear after the other, and each only once.
        let shifts = |drive: &[(f32, usize)]| drive.windows(2).filter(|it| it[0].1 != it[1].1).count();
        assert_eq!((shifts(&faster), shifts(&slower)), (4, 4));
        // Under full power it uses what it has.
        assert!(faster.iter().any(|(revs, _)| *revs > 5000.0));
    }

    #[test]
    fn it_does_not_hunt_for_a_gear_at_an_even_speed() {
        for speed in 0..44 {
            for throttle in [0.0, 0.5, 1.0] {
                let mut gearbox = Gearbox::default();
                drive(&mut gearbox, 0.0, speed as f32, throttle);
                for _ in 0..240 {
                    gearbox.turn(speed as f32, throttle, 1.0 / 60.0);
                }
                let gear = gearbox.gear;
                for _ in 0..240 {
                    gearbox.turn(speed as f32, throttle, 1.0 / 60.0);
                    assert_eq!(gearbox.gear, gear, "at {speed} m/s with throttle {throttle}");
                }
            }
        }
    }
}
