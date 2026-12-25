//! How whoever rides a scooter comes off it: pushed over by somebody who wants to have it, or by
//! themselves. Both are told as postures in the frame in which they sit there: that of the
//! scooter, but on the road below their hips.

use glam::{Quat, Vec3, vec2, vec3};
use studio_assets::people::Joint;

use super::bones::{ARM, Bones, SHOULDER, SIDES};
use super::rise::{End, Held, foot, nod};
use super::seat::Saddle;
use crate::body::TWISTS;
use crate::door::ease;

/// Somebody stands on this side of the scooter, 1 for the left one, takes them by the shoulder
/// and the arm and pushes them over to the other side. They have been held for so many seconds.
pub(super) fn shoved(saddle: &Saddle, bones: &Bones, side: f32, time: f32, gaze: f32) -> Held {
    let sits = saddle.held(bones, vec2(gaze, 0.0));
    let from = saddle.below();
    let (size, sole) = (bones.measures.scale, bones.measures.ankle);
    // Towards whoever holds them they turn to the one side, and they tip over to the other one.
    let faces = |degrees: f32| Quat::from_rotation_y(side * degrees.to_radians());
    let tilts = |degrees: f32| Quat::from_rotation_z(side * degrees.to_radians());
    let near = usize::from(side < 0.0);
    let far = 1 - near;
    let both = |near_one: End, far_one: End| if near == 0 { [near_one, far_one] } else { [far_one, near_one] };
    let hips = sits.hips;
    // So far to their side, so high above their hips and so far ahead.
    let by = |out: f32, up: f32, ahead: f32| hips + vec3(side * out, up, ahead) * size;
    let road = |out: f32, up: f32, ahead: f32| saddle.on_the_road(side * out, sole + up, from.z + ahead) - from;
    let hand = |arm: usize, at: Vec3, yaw: f32, down: f32| End {
        at,
        turn: faces(yaw) * nod(-down),
        bends: faces(yaw) * vec3(0.80 * SIDES[arm], -0.35, -0.50),
    };
    let leg = |leg: usize, at: Vec3, out: f32, raised: f32| End {
        at,
        turn: foot(bones, leg, raised),
        bends: vec3(SIDES[leg] * (0.14 + out), 0.40, 0.90),
    };

    // One arm up between them, and drawn towards whoever swings.
    let grabbed = Held {
        hips: by(0.02, 0.0, 0.0),
        pelvis: faces(8.0) * sits.pelvis,
        chest: tilts(-8.0) * faces(20.0) * sits.chest,
        head: tilts(-3.0) * faces(54.0) * sits.head,
        hands: both(hand(near, by(0.32, 0.36, 0.24), 40.0, 75.0), sits.hands[far]),
        curl: 0.7,
        ..sits
    };
    let tips = Held {
        hips: by(-0.12, 0.03, -0.02),
        pelvis: tilts(20.0) * faces(6.0) * nod(4.0),
        chest: tilts(44.0) * faces(10.0) * nod(10.0),
        head: tilts(24.0) * faces(30.0) * nod(4.0),
        feet: both(leg(near, sits.feet[near].at + vec3(0.03 * side, 0.15, 0.04), 0.2, 8.0), leg(far, road(-0.40, 0.06, 0.18), 0.5, 4.0)),
        hands: both(hand(near, by(0.12, 0.44, 0.26), 20.0, 88.0), hand(far, by(-0.66, 0.14, 0.24), -30.0, 60.0)),
        curl: 0.5,
    };
    let falls = Held {
        hips: by(-0.36, -0.09, -0.03),
        pelvis: tilts(46.0) * nod(8.0),
        chest: tilts(70.0) * nod(14.0),
        head: tilts(54.0) * faces(12.0) * nod(4.0),
        feet: both(leg(near, by(-0.02, -0.30, 0.42), 0.3, -10.0), leg(far, road(-0.52, 0.0, 0.20), 0.5, 0.0)),
        hands: both(hand(near, by(-0.14, 0.46, 0.36), 0.0, 90.0), hand(far, by(-1.0, -0.22, 0.26), -40.0, 40.0)),
        curl: 0.2,
    };
    let keys = [(0.10, sits), (0.36, grabbed), (0.48, grabbed), (0.68, tips), (0.84, falls)];
    let next = keys.iter().position(|it| it.0 > time).unwrap_or(keys.len() - 1).max(1);
    let ((start, a), (end, b)) = (&keys[next - 1], &keys[next]);
    a.toward(b, ease(0.0, 1.0, (time - start) / (end - start)))
}

/// Up from the saddle and beside it, the way on backwards: from 1 for whoever rides it to 0 on
/// their feet at `outside`, on this side of it.
pub(super) fn gets_off(saddle: &Saddle, bones: &Bones, (side, outside): (f32, Vec3), phase: f32, gaze: f32) -> Held {
    let sits = saddle.held(bones, vec2(gaze, 0.0));
    let measures = &bones.measures;
    let outside = outside - saddle.below();
    // Their foot next to it goes over its floor.
    let first = usize::from(side > 0.0);
    let facing = -0.55 * side;
    let (over, after) = (ease(0.16, 0.58, phase), ease(0.62, 0.94, phase));
    let (go, sink) = (ease(0.26, 0.70, phase), ease(0.48, 0.90, phase));
    let rides = ease(0.45, 0.95, phase);
    let bow = 0.30 * 4.0 * go * (1.0 - go);
    let turn = Quat::from_rotation_y(facing * (1.0 - ease(0.34, 0.70, phase)));
    let high = outside.y + measures.hip - 0.025;
    let hips = outside.lerp(sits.hips, go).with_y(high + (sits.hips.y - high) * sink);
    let lean = |angle: f32| turn * Quat::from_rotation_x(angle);
    // As long as one of their hands is still on its handle.
    let twist = -side * TWISTS * ease(0.04, 0.24, phase) * (1.0 - ease(0.30, 0.62, phase));
    let chest = turn * Quat::from_rotation_y(twist);
    let mut held = Held {
        hips,
        pelvis: lean(0.02 + 0.4 * bow).slerp(sits.pelvis, rides),
        chest: (chest * Quat::from_rotation_x(0.05 + bow)).slerp(sits.chest, rides),
        head: lean(0.03 + 0.5 * bow).slerp(sits.head, rides),
        ..sits
    };
    let mut placed: Vec<Joint> = Vec::new();
    held.trunk(bones, 0.0, &mut placed);
    for part in 0..2 {
        let left = SIDES[part];
        let (share, lift) = if part == first { (over, 0.30) } else { (after, 0.07) };
        let plant = outside + Quat::from_rotation_y(facing) * vec3(0.10 * left, measures.ankle, 0.0);
        let rests = &sits.feet[part];
        held.feet[part] = End {
            at: plant.lerp(rests.at, share) + Vec3::Y * 4.0 * share * (1.0 - share) * lift,
            turn: (turn * foot(bones, part, 0.0)).slerp(rests.turn, share),
            bends: (turn * vec3(0.15 * left, 0.3, 1.0)).lerp(rests.bends, rides),
        };
        let shoulder = placed[SHOULDER[part] + ARM].place;
        let hangs = shoulder + chest * vec3(0.10 * left, -0.44 * measures.scale, 0.08 + 0.25 * bow);
        // The hand next to it keeps hold of its handle for the longest.
        let holds = if part == first { ease(0.22, 0.48, phase) } else { ease(0.04, 0.24, phase) };
        let grip = &sits.hands[part];
        held.hands[part] = End {
            at: hangs.lerp(grip.at, holds),
            turn: (turn * nod(-22.0)).slerp(grip.turn, holds),
            bends: (chest * vec3(0.55 * left, -0.9, -0.6)).lerp(grip.bends, holds),
        };
    }
    held.curl = 0.3 + (sits.curl - 0.3) * rides;
    held
}
