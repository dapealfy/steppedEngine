//! Where two people look who ride along together. Nobody stares at the road for minutes, and
//! nobody who drives looks away from it for long.

use glam::{Mat4, Vec2, Vec3, vec2};

use super::Ride;
use crate::crowd::Luck;
use crate::math::smoothing;

/// So far to the side and up or down somebody looks who sits, in radians.
const MOST: Vec2 = vec2(1.30, 0.55);
/// Whoever drives looks to the side only so far while they are on their way.
const DRIVES: f32 = 0.95;
/// Radians a second that a head turns at most, and in how many seconds it follows the eyes.
const TURNS: f32 = 3.4;
const LAGS: f32 = 0.17;

/// Where somebody looks.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Gaze {
    /// Whoever drives at the road, the other one wherever there is something to see, and each
    /// of them at the other one now and then while something is said.
    #[default]
    Free,
    /// At the other one.
    Other,
    /// At a place in the world.
    At(Vec3),
    /// So far to the left and up, in radians.
    Turned(Vec2),
}

/// What somebody likes to look at: at the other one, or so far to the left and up, for how
/// many seconds at least and at most, and how often compared to the rest.
type Habit = (Option<Vec2>, [f32; 2], f32);

pub(super) struct Eyes {
    pub gaze: Gaze,
    /// How far to the left and up they look now, in radians.
    pub looks: Vec2,
    luck: Luck,
    wants: Option<Vec2>,
    left: f32,
    /// What there was to choose from the last time.
    of: usize,
}

/// What whoever drives looks at, how fast and how far steered to the left.
pub(super) fn driver((ride, speed, steered): (Ride, f32, f32), speaks: bool, waits: bool) -> &'static [Habit] {
    static WAITS: &[Habit] = &[(None, [2.0, 5.0], 5.0), (Some(vec2(0.0, 0.0)), [0.6, 1.4], 1.0)];
    static STANDS: &[Habit] = &[(None, [1.2, 2.6], 2.0), (Some(vec2(0.0, 0.02)), [1.2, 3.0], 2.0), (Some(vec2(-0.5, 0.0)), [0.8, 1.6], 1.0)];
    static TALKS: &[Habit] = &[(None, [0.7, 1.2], 1.0), (Some(vec2(0.0, 0.0)), [1.3, 2.4], 1.6)];
    static CALLS: &[Habit] = &[(Some(vec2(0.62, 0.0)), [0.7, 1.3], 1.0), (Some(vec2(0.0, 0.0)), [1.2, 2.2], 1.4)];
    static ROAD: &[Habit] = &[
        (Some(vec2(0.0, 0.0)), [2.5, 6.0], 7.0),
        (Some(vec2(0.30, -0.03)), [0.4, 0.8], 1.0),
        (Some(vec2(-0.34, -0.03)), [0.4, 0.8], 1.0),
    ];
    let _ = steered;
    match (waits, speed < 0.5, speaks, ride) {
        (true, ..) => WAITS,
        (_, true, true, Ride::Car) => STANDS,
        (_, _, true, Ride::Car) => TALKS,
        (_, _, true, Ride::Bike) => CALLS,
        _ => ROAD,
    }
}

/// What the player looks at.
pub(super) fn player((ride, ..): (Ride, f32, f32), speaks: bool) -> &'static [Habit] {
    static WINDOW: &[Habit] = &[
        (Some(vec2(0.95, 0.02)), [2.5, 5.0], 3.0),
        (Some(vec2(0.60, 0.04)), [1.6, 3.5], 2.0),
        (Some(vec2(0.05, 0.0)), [1.5, 3.0], 2.0),
        (None, [0.8, 1.4], 0.7),
    ];
    static LISTENS: &[Habit] = &[(None, [1.6, 3.4], 3.0), (Some(vec2(0.10, 0.0)), [0.8, 1.6], 1.4), (Some(vec2(0.70, 0.0)), [0.8, 1.6], 0.8)];
    static FIELDS: &[Habit] = &[
        (Some(vec2(1.00, 0.02)), [2.2, 4.5], 2.4),
        (Some(vec2(0.55, 0.12)), [1.4, 3.0], 1.6),
        (Some(vec2(0.16, 0.0)), [1.2, 2.4], 1.8),
        (Some(vec2(-0.90, 0.02)), [1.8, 3.6], 1.6),
        (Some(vec2(-0.45, 0.10)), [1.2, 2.4], 1.0),
    ];
    static HEARS: &[Habit] = &[(Some(vec2(0.24, -0.02)), [1.4, 2.8], 3.0), (Some(vec2(-0.20, 0.0)), [1.0, 2.0], 1.0), (Some(vec2(0.85, 0.0)), [0.9, 1.8], 0.8)];
    match (ride, speaks) {
        (Ride::Car, false) => WINDOW,
        (Ride::Car, true) => LISTENS,
        (Ride::Bike, false) => FIELDS,
        (Ride::Bike, true) => HEARS,
    }
}

impl Eyes {
    pub fn new(seed: u64) -> Self {
        let luck = Luck::new(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ 0x51de);
        Self { gaze: Gaze::Free, looks: Vec2::ZERO, luck, wants: Some(Vec2::ZERO), left: 0.0, of: 0 }
    }

    /// Goes on for `seconds`. The places of their own eyes and of those of the other one are in
    /// the frame of what they ride in, and `into` leads from the world there.
    pub fn go_on(&mut self, habits: &[Habit], (own, other): (Vec3, Vec3), into: Mat4, seconds: f32) {
        self.left -= seconds;
        let choices = habits.as_ptr() as usize;
        if self.left <= 0.0 || self.of != choices {
            let all: f32 = habits.iter().map(|it| it.2).sum();
            let mut ticket = self.luck.share() * all;
            let choice = habits.iter().find(|it| {
                ticket -= it.2;
                ticket <= 0.0
            });
            if let Some(&(wants, [least, most], _)) = choice.or(habits.last()) {
                let little = vec2(self.luck.between(-0.08, 0.08), self.luck.between(-0.03, 0.03));
                (self.wants, self.left) = (wants.map(|it| it + little), self.luck.between(least, most));
            }
            self.of = choices;
        }
        let toward = |place: Vec3| {
            let way = place - own;
            vec2(way.x.atan2(way.z), way.y.atan2(vec2(way.x, way.z).length()))
        };
        let goal = match self.gaze {
            Gaze::Free => self.wants.unwrap_or_else(|| toward(other)),
            Gaze::Other => toward(other),
            Gaze::At(place) => toward(into.transform_point3(place)),
            Gaze::Turned(it) => it,
        };
        let most = if self.gaze == Gaze::Free && habits.len() < 4 { MOST.with_x(MOST.x.min(DRIVES + 0.2)) } else { MOST };
        let by = (goal.clamp(-most, most) - self.looks) * smoothing(seconds, LAGS);
        self.looks += by.clamp_length_max(TURNS * seconds);
    }
}
