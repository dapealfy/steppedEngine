//! Rapier counts with its own copy of glam, an older one than the studio's. The
//! numbers are the same, so they only have to be handed across.

use glam::{Quat, Vec3};
use rapier3d::math::{Pose, Rotation, Vector};

use crate::STEP;

pub fn to_physics(it: Vec3) -> Vector {
    Vector::new(it.x, it.y, it.z)
}

pub fn from_physics(it: Vector) -> Vec3 {
    Vec3::new(it.x, it.y, it.z)
}

pub fn turn_to_physics(it: Quat) -> Rotation {
    Rotation::from_xyzw(it.x, it.y, it.z, it.w)
}

pub fn turn_from_physics(it: Rotation) -> Quat {
    Quat::from_xyzw(it.x, it.y, it.z, it.w)
}

pub fn pose(place: Vec3, turn: Quat) -> Pose {
    Pose::from_parts(to_physics(place), turn_to_physics(turn))
}

/// Where a pose stands and how it is turned.
pub fn from_pose(pose: &Pose) -> (Vec3, Quat) {
    (from_physics(pose.translation), turn_from_physics(pose.rotation))
}

/// Seen from above, clockwise from north, as the studio's camera counts headings.
pub fn heading_of(way: Vec3) -> f32 {
    way.x.atan2(-way.z).rem_euclid(std::f32::consts::TAU)
}

/// The level way that a heading points to.
pub fn way_of(heading: f32) -> Vec3 {
    let (sin, cos) = heading.sin_cos();
    Vec3::new(sin, 0.0, -cos)
}

/// The shortest turn from one heading to another, from -π to π.
pub fn turn_between(from: f32, to: f32) -> f32 {
    use std::f32::consts::{PI, TAU};
    (to - from + PI).rem_euclid(TAU) - PI
}

/// Moves towards a value at a given rate, without overshooting it.
pub fn approach(from: f32, to: f32, step: f32) -> f32 {
    from + (to - from).clamp(-step, step)
}

/// One step of the physics of something that hangs from a place, so far below it, and swings there: where
/// it was after the last two steps.
pub fn dangle([before, now]: [Vec3; 2], from: Vec3, long: f32) -> [Vec3; 2] {
    if now.distance(from) > 3.0 {
        return [from - Vec3::Y * long; 2];
    }
    let swings = now + 0.985 * (now - before) - Vec3::Y * 9.81 * STEP * STEP;
    [now, from + (swings - from).normalize_or(Vec3::NEG_Y) * long]
}

/// The share of the way to go that a soft follower covers in `seconds`, if it
/// covers about two thirds in `lag` seconds.
pub fn smoothing(seconds: f32, lag: f32) -> f32 {
    1.0 - (-seconds / lag.max(1e-4)).exp()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn headings_count_clockwise_from_north() {
        assert!(heading_of(Vec3::NEG_Z).abs() < 1e-6);
        let east = heading_of(Vec3::X);
        assert!((east - std::f32::consts::FRAC_PI_2).abs() < 1e-6);
        assert!(way_of(east).abs_diff_eq(Vec3::X, 1e-6));
        assert!((turn_between(6.2, 0.1) - (0.1 + std::f32::consts::TAU - 6.2)).abs() < 1e-5);
    }
}
