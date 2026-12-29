//! How the singers of the temple sit and move their arms, all of them at once. Their dance has hardly any steps: they sit
//! on the ground with their legs crossed, sway, and stretch out hands that tremble.

use std::f32::consts::TAU;

use glam::{Mat3, Quat, Vec3, vec2, vec3};
use studio_assets::people::Joint;

use crate::crowd::bones::{ARM, Bones, NECK, SHOULDER, SIDES};
use crate::crowd::gait::turned_out;
use crate::crowd::party::manners::{ease, planted};
use crate::crowd::rise::{End, Held, hand_to, nod};

/// What somebody does with both arms.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Arms {
    /// The hands lie on the knees, or on the thighs of those who sit on a bench.
    Knees,
    Thighs,
    /// They reach up, or towards the middle.
    Up,
    Out,
    /// They are bent beside the body with the hands up, as dancers carry them.
    Carried,
    /// The palms lie on each other in front of the chest.
    Prays,
    /// They clap, with the hands so far apart, from 0 to 1.
    Claps(f32),
}

/// How the trunk of somebody bends: to the left, forwards, and how far it turns to the left, in degrees.
#[derive(Clone, Copy, Debug, Default)]
pub struct Bend {
    pub left: f32,
    pub ahead: f32,
    pub turn: f32,
}

impl Bend {
    fn turned(self) -> Quat {
        let [left, ahead, turn] = [self.left, self.ahead, self.turn].map(f32::to_radians);
        Quat::from_rotation_y(turn) * Quat::from_rotation_z(-left) * Quat::from_rotation_x(ahead)
    }
}

/// Bends the trunk of somebody who already holds themselves in some way. The hands come along.
pub fn bends(bones: &Bones, held: &mut Held, bend: Bend, placed: &mut Vec<Joint>) {
    held.trunk(bones, 0.0, placed);
    let before = SHOULDER.map(|it| placed[it + ARM].place);
    let turn = bend.turned();
    held.chest = turn * held.chest;
    held.head = Quat::IDENTITY.slerp(turn, 0.7) * held.head;
    held.trunk(bones, 0.0, placed);
    for side in [0, 1] {
        held.hands[side].at += placed[SHOULDER[side] + ARM].place - before[side];
    }
}

/// Sits on the ground with crossed legs. One of the feet is further ahead than the other.
pub fn crossed(bones: &Bones, chance: f32) -> Held {
    let size = bones.measures.scale;
    let first = if chance > 0.5 { 1.0 } else { -1.0 };
    let feet = [0, 1].map(|side| {
        let own = SIDES[side];
        let ahead = if own == first { 0.085 } else { 0.0 };
        // It lies on its outer edge below the other leg, and its toes point to the other side.
        let points = vec3(-0.80 * own, -0.16, 0.42).normalize();
        let across = own * (Vec3::NEG_Y + points * points.y).normalize();
        let turn = Quat::from_mat3(&Mat3::from_cols(across, points.cross(across), points)) * turned_out(bones, side).inverse();
        End { at: vec3(-0.055 * own, 0.075, 0.285 + ahead) * size, turn, bends: vec3(0.86 * own, 0.30, 0.42) }
    });
    let mut held = Held {
        hips: vec3(0.0, 0.105, 0.0) * size,
        pelvis: nod(-9.0),
        chest: nod(3.0 + 5.0 * chance),
        head: nod(-2.0),
        feet,
        hands: feet,
        curl: 0.35,
    };
    held.hands = arms(bones, &held, Arms::Knees, 0.0, &mut Vec::new());
    held
}

/// In between standing and sitting on the ground, deep in the knees.
fn squats(bones: &Bones) -> Held {
    let size = bones.measures.scale;
    let feet = [0, 1].map(|side| planted(bones, side, vec2(0.13 * SIDES[side], 0.06) * size, 0.45, 22.0, 0.0));
    let mut held = Held { hips: vec3(0.0, 0.40, -0.10) * size, pelvis: nod(18.0), chest: nod(38.0), head: nod(6.0), feet, hands: feet, curl: 0.3 };
    held.hands = arms(bones, &held, Arms::Thighs, 0.0, &mut Vec::new());
    held
}

/// How the monkey crouches on the gate, so many seconds after he got there: he looks around, scratches himself, rises with both
/// arms up, and drums on his chest.
pub fn perches(bones: &Bones, since: f32, placed: &mut Vec<Joint>) -> Held {
    let size = bones.measures.scale;
    let during = |from: f32, until: f32| ease(((since - from) / 0.35).min((until - since) / 0.35).clamp(0.0, 1.0));
    let mut held = squats(bones);
    let (rises, drums, scratches) = (during(3.3, 4.9), during(5.0, 6.9), during(1.2, 3.1));
    held.hips.y += (0.20 * rises + 0.10 * drums + 0.015 * (5.0 * since).sin()) * size;
    held.chest = nod(38.0 - 26.0 * rises - 14.0 * drums);
    // He never looks at one place for long.
    let looks = (1.9 * since).sin() + 0.6 * (3.1 * since).sin();
    held.head = Quat::from_rotation_y(0.75 * looks.clamp(-1.0, 1.0) * (1.0 - rises)) * nod(8.0 - 14.0 * rises);
    held.hands = arms(bones, &held, Arms::Thighs, 0.0, placed);
    let up = arms(bones, &held, Arms::Up, since, placed);
    let chest = placed[SHOULDER[1] + ARM].place.lerp(placed[SHOULDER[0] + ARM].place, 0.5);
    for side in [0, 1] {
        let own = SIDES[side];
        held.hands[side] = held.hands[side].toward(&up[side], rises);
        let beat = (TAU * 3.2 * since + if side == 0 { 0.0 } else { 0.5 * TAU }).sin().max(0.0);
        let at = chest + held.chest * vec3(0.10 * own, -0.12, 0.17 + 0.11 * beat) * size;
        let fist = End { at, turn: hand_to(bones, side, held.chest * vec3(-0.75 * own, 0.30, 0.55).normalize(), held.chest * Vec3::NEG_Z), bends: vec3(0.95 * own, -0.25, -0.1) };
        held.hands[side] = held.hands[side].toward(&fist, drums);
    }
    // His right hand goes up and down over his ribs.
    let ribs = chest + held.chest * vec3(-0.17, -0.26 + 0.05 * (TAU * 2.7 * since).sin(), 0.06) * size;
    let hand = End { at: ribs, turn: hand_to(bones, 1, held.chest * vec3(0.72, -0.30, 0.62).normalize(), held.chest * Vec3::X), bends: vec3(-0.95, -0.2, 0.2) };
    held.hands[1] = held.hands[1].toward(&hand, scratches);
    held.curl = 0.3 + 0.9 * drums;
    held
}

/// So far on the way from standing on their feet, held like `up`, to sitting like `down`.
pub fn sits_down(bones: &Bones, up: &Held, down: &Held, share: f32) -> Held {
    let between = squats(bones);
    if share < 0.55 {
        up.toward(&between, ease(share / 0.55))
    } else {
        between.toward(down, ease((share - 0.55) / 0.45))
    }
}

/// Where the hands go for that, once hips, back and legs are where they should be. `time` lets them tremble.
pub fn arms(bones: &Bones, held: &Held, which: Arms, time: f32, placed: &mut Vec<Joint>) -> [End; 2] {
    held.trunk(bones, 0.0, placed);
    let size = bones.measures.scale;
    let neck = placed[NECK];
    let chest = held.chest;
    [0, 1].map(|side| {
        let own = SIDES[side];
        let shoulder = placed[SHOULDER[side] + ARM].place;
        let shakes = |fast: f32, from: f32| (TAU * fast * time + from + 1.9 * own).sin();
        match which {
            Arms::Knees => {
                // On the knees that lie on both sides of whoever sits on the ground.
                let at = held.hips * vec3(1.0, 0.0, 1.0) + vec3(0.335 * own, 0.185, 0.315) * size;
                End { at, turn: hand_to(bones, side, vec3(0.30 * own, -0.42, 0.86).normalize(), vec3(0.0, -0.90, -0.42)), bends: vec3(0.80 * own, -0.45, -0.40) }
            }
            Arms::Thighs => {
                let at = held.hips + vec3(0.115 * own, 0.100, 0.265) * size;
                End { at, turn: hand_to(bones, side, vec3(-0.18 * own, -0.12, 0.97).normalize(), Vec3::NEG_Y), bends: vec3(0.80 * own, -0.30, -0.52) }
            }
            Arms::Up => {
                let at = shoulder + chest * (vec3(0.13 * own, 0.44, 0.19) + 0.012 * vec3(shakes(6.1, 0.3), shakes(6.7, 1.2), shakes(5.6, 2.0))) * size;
                let points = chest * vec3(0.16 * own + 0.22 * shakes(6.4, 0.0), 0.95, 0.16).normalize();
                End { at, turn: hand_to(bones, side, points, chest * vec3(-0.35 * own, -0.12, 0.93)), bends: chest * vec3(0.92 * own, -0.30, -0.25) }
            }
            Arms::Out => {
                let at = shoulder + chest * (vec3(0.05 * own, 0.13, 0.50) + 0.012 * vec3(shakes(6.1, 0.3), shakes(6.7, 1.2), shakes(5.6, 2.0))) * size;
                let points = chest * vec3(0.05 * own + 0.20 * shakes(6.4, 0.0), 0.52, 0.84).normalize();
                End { at, turn: hand_to(bones, side, points, chest * vec3(-0.15 * own, -0.84, 0.52)), bends: chest * vec3(0.72 * own, -0.68, -0.10) }
            }
            Arms::Carried => {
                let at = shoulder + chest * vec3(0.31 * own, -0.07 + 0.03 * shakes(0.9, 0.0), 0.24) * size;
                let points = chest * vec3(0.42 * own, 0.88, 0.22).normalize();
                End { at, turn: hand_to(bones, side, points, chest * vec3(0.72 * own, -0.10, 0.68)), bends: chest * vec3(0.90 * own, -0.12, -0.42) }
            }
            Arms::Prays => {
                let at = neck.place + neck.turn * vec3(0.016 * own, -0.215, 0.235) * size;
                End { at, turn: hand_to(bones, side, chest * vec3(-0.06 * own, 0.90, 0.42).normalize(), chest * vec3(-own, 0.0, 0.0)), bends: chest * vec3(0.86 * own, -0.50, 0.05) }
            }
            Arms::Claps(apart) => {
                let at = neck.place + neck.turn * vec3((0.020 + 0.115 * apart) * own, -0.200, 0.290) * size;
                End { at, turn: hand_to(bones, side, chest * vec3(-0.22 * own, 0.62, 0.75).normalize(), chest * vec3(-own, 0.0, -0.10)), bends: chest * vec3(0.85 * own, -0.52, -0.05) }
            }
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::crowd::bones::{FOOT, HAND, HIPS, SHIN, THIGH};
    use crate::crowd::kecak::tests::everybody;

    /// Knees and elbows, hands and feet get to where they are told to, for the singers of every size.
    #[test]
    fn they_sit_on_the_ground_with_crossed_legs() {
        let Some(cast) = everybody() else { return };
        for (name, bones) in cast.iter().filter(|it| it.0.starts_with("singer")) {
            let bones = &bones.as_ref().clone().supple();
            for chance in [0.2, 0.8] {
                let mut placed = Vec::new();
                let mut held = crossed(bones, chance);
                let posture = held.posture(bones, 0.0, &mut placed);
                bones.placed(&posture, &mut placed);
                for side in [0, 1] {
                    let own = SIDES[side];
                    let (foot, knee) = (placed[THIGH[side] + FOOT].place, placed[THIGH[side] + SHIN].place);
                    assert!(foot.distance(held.feet[side].at) < 0.09, "{name}: a foot at {foot} instead of {}", held.feet[side].at);
                    assert!(foot.x * own < 0.02 && knee.x * own > 0.27, "{name}: the foot at {foot}, the knee at {knee}");
                    assert!((0.03..0.24).contains(&knee.y), "{name}: a knee at {knee}");
                }
                assert!((0.05..0.16).contains(&placed[HIPS].place.y));
                for which in [Arms::Knees, Arms::Up, Arms::Out, Arms::Prays, Arms::Claps(1.0)] {
                    held.hands = arms(bones, &held, which, 0.4, &mut placed);
                    let posture = held.posture(bones, 0.0, &mut placed);
                    bones.placed(&posture, &mut placed);
                    for side in [0, 1] {
                        let (is, wants) = (placed[SHOULDER[side] + HAND].place, held.hands[side].at);
                        assert!(is.distance(wants) < 0.07, "{name}: {which:?} with a hand at {is} instead of {wants}");
                    }
                }
            }
        }
    }
}
