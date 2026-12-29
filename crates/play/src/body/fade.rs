//! Goes from one move over to another without a jolt. The new one begins at once, and
//! how far the body was from it, and how fast it moved differently, dies away.

use std::f32::consts::LN_2;

use glam::{Quat, Vec3};
use studio_assets::people::Posture;

use crate::STEP;

/// Something that dies away like a spring that doesn't swing.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rest {
    pub off: Vec3,
    /// How much that changes in a second.
    pub speed: Vec3,
}

impl Rest {
    /// One step of the physics, if about half of it goes in `half` seconds.
    pub fn fade(&mut self, half: f32) {
        let stiff = 2.0 * LN_2 / half.max(1e-3);
        let pull = self.speed + self.off * stiff;
        let left = (-stiff * STEP).exp();
        self.off = left * (self.off + pull * STEP);
        self.speed = left * (self.speed - pull * stiff * STEP);
    }
}

/// A number that goes where it shall be, and neither starts nor stops all at once.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Follow {
    pub now: f32,
    speed: f32,
}

impl Follow {
    pub fn at(now: f32) -> Self {
        Self { now, speed: 0.0 }
    }

    /// One step of the physics, if about half of the way takes `half` seconds.
    pub fn go(&mut self, goal: f32, half: f32) {
        let mut rest = Rest { off: Vec3::X * (self.now - goal), speed: Vec3::X * self.speed };
        rest.fade(half);
        (self.now, self.speed) = (goal + rest.off.x, rest.speed.x);
    }
}

/// What is left of older moves in a posture.
#[derive(Clone, Debug)]
pub struct Fade {
    turns: Vec<Rest>,
    hips: Rest,
    /// Seconds until half of it is gone.
    half: f32,
}

/// Nothing of a body turns faster than this against the rest of it, in radians a second.
const FASTEST: f32 = 16.0;

/// The shortest turn from one posture of a bone to another one.
fn apart(to: Quat, from: Quat) -> Vec3 {
    let turn = to * from.conjugate();
    (if turn.w < 0.0 { -turn } else { turn }).to_scaled_axis()
}

impl Fade {
    pub fn new(bones: usize) -> Self {
        Self { turns: vec![Rest::default(); bones], hips: Rest::default(), half: 0.1 }
    }

    /// Forgets all of it.
    pub fn clear(&mut self) {
        self.turns.fill(Rest::default());
        self.hips = Rest::default();
    }

    /// Goes over from one move to another. Of each it takes how the body was a step ago
    /// and how it is now, so that it knows how fast that went.
    pub fn over(&mut self, from: [&Posture; 2], to: [&Posture; 2], half: f32) {
        self.half = half;
        let speed = |it: [&Posture; 2], bone: usize| apart(it[1].turns[bone], it[0].turns[bone]) / STEP;
        for (bone, rest) in self.turns.iter_mut().enumerate() {
            let shown = Quat::from_scaled_axis(rest.off) * from[1].turns[bone];
            rest.off = apart(shown, to[1].turns[bone]);
            rest.speed = (rest.speed + speed(from, bone) - speed(to, bone)).clamp_length_max(FASTEST);
        }
        self.hips.off += from[1].hips - to[1].hips;
        self.hips.speed += (from[1].hips - from[0].hips - to[1].hips + to[0].hips) / STEP;
        self.hips.speed = self.hips.speed.clamp_length_max(3.0);
    }

    /// Adds what is left to a posture.
    pub fn onto(&self, posture: &mut Posture) {
        for (turn, rest) in posture.turns.iter_mut().zip(&self.turns) {
            *turn = Quat::from_scaled_axis(rest.off) * *turn;
        }
        posture.hips += self.hips.off;
    }

    pub fn step(&mut self) {
        self.turns.iter_mut().for_each(|it| it.fade(self.half));
        self.hips.fade(self.half);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::vec3;

    #[test]
    fn half_of_it_is_gone_in_time_and_it_never_swings() {
        let mut rest = Rest { off: Vec3::X, speed: Vec3::ZERO };
        let mut before = 1.0;
        for step in 1..=120 {
            rest.fade(0.2);
            assert!(rest.off.x < before && rest.off.x > -1e-6, "{} after {before}", rest.off.x);
            before = rest.off.x;
            if step == 12 {
                assert!((0.4..0.7).contains(&before), "{before} is left after 0.2 s");
            }
        }
        assert!(before < 1e-3);
    }

    #[test]
    fn what_follows_a_goal_starts_softly_and_gets_there() {
        let mut it = Follow::at(1.0);
        let (mut before, mut speed) = (it.now, 0.0_f32);
        for step in 1..=60 {
            it.go(3.0, 0.1);
            let now = (it.now - before) / STEP;
            assert!(now >= -1e-4 && (now - speed).abs() < 6.5, "after {step} steps from {speed} to {now} a second");
            (before, speed) = (it.now, now);
        }
        assert!((it.now - 3.0).abs() < 1e-2, "{}", it.now);
    }

    #[test]
    fn a_change_of_moves_goes_unnoticed_at_first() {
        let posture = |turn: f32, up: f32| Posture { turns: vec![Quat::from_rotation_x(turn)], hips: vec3(0.0, up, 0.0) };
        let mut fade = Fade::new(1);
        // From one that bends at 3 rad/s to one that holds still.
        fade.over([&posture(0.45, 0.9), &posture(0.50, 0.9)], [&posture(-0.2, 1.0), &posture(-0.2, 1.0)], 0.1);
        let shown = |fade: &Fade| {
            let mut it = posture(-0.2, 1.0);
            fade.onto(&mut it);
            (it.turns[0].to_scaled_axis().x, it.hips.y)
        };
        let (turn, up) = shown(&fade);
        assert!((turn - 0.5).abs() < 1e-4 && (up - 0.9).abs() < 1e-5);
        fade.step();
        let next = shown(&fade).0;
        assert!((0.51..0.55).contains(&next), "it goes on bending, though less: {next}");
        (0..60).for_each(|_| fade.step());
        let (turn, up) = shown(&fade);
        assert!((turn + 0.2).abs() < 0.02 && (up - 1.0).abs() < 0.01);
    }
}
