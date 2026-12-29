//! How whoever sits at the wheel comes out of a car: by themselves, or because somebody has
//! opened the door and drags them out. Both are told as postures in the frame in which they sit
//! there, which `seat.rs` knows. Those who ride a scooter are in `alight.rs`.

use glam::{Mat4, Quat, Vec3, vec3};
use studio_assets::people::Joint;

use super::bones::{ARM, Bones, FOREARM, SHOULDER, SIDES};
use super::rise::{End, Held, foot, nod};
use super::alight::{gets_off, shoved};
use super::seat::{Place, Seat};
use crate::door::ease;

/// The door through which they leave, in the car's frame.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Exit {
    /// On which side it is: 1 for the left one.
    pub side: f32,
    /// Where somebody stands beside it.
    pub outside: Vec3,
    /// The corners of its panel while that is shut. A scooter has none.
    pub low: Vec3,
    pub high: Vec3,
}

/// Somebody on the way out of the car with this number.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Leaving {
    pub key: u32,
    pub exit: Exit,
    pub way: Way,
}

/// What makes them come out.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Way {
    /// Somebody who drags them out or pushes them off, and has had hold of them for so many
    /// seconds. Below zero they are still opening the door.
    Dragged(f32),
    /// They get out themselves: from 1 at the wheel to 0 beside the car, as the player does.
    /// Their door has moved like this meanwhile.
    Out(f32, Mat4),
}

impl Exit {
    /// How far its outer side is from the middle of the car.
    fn edge(&self) -> f32 {
        self.low.x.abs().max(self.high.x.abs())
    }
}

impl Way {
    /// How they hold themselves then, who look so many radians to the left.
    pub(super) fn held(&self, place: &Place, bones: &Bones, exit: &Exit, gaze: f32) -> Held {
        match (*self, place) {
            (Self::Dragged(time), Place::Wheel(seat)) => dragged(seat, bones, exit, time, gaze),
            (Self::Out(phase, moved), Place::Wheel(seat)) => out(seat, bones, exit, (phase, moved), gaze),
            (Self::Dragged(time), Place::Saddle(saddle)) => shoved(saddle, bones, exit.side, time, gaze),
            (Self::Out(phase, _), Place::Saddle(saddle)) => gets_off(saddle, bones, (exit.side, exit.outside), phase, gaze),
        }
    }
}

/// Pulled by the arm next to the door, they turn on the seat, come out over the sill with
/// their head first and stumble onto the road, bent over, until they fall.
fn dragged(seat: &Seat, bones: &Bones, exit: &Exit, time: f32, gaze: f32) -> Held {
    let sits = seat.held(bones, gaze);
    let (from, size) = (seat.place(bones), bones.measures.scale);
    let &Exit { side, outside, low, high } = exit;
    let edge = exit.edge();
    // So far from the middle of the car, so high, and so far along the door from its rear end.
    let at = |out: f32, up: f32, along: f32| vec3(side * out, up, low.z + (high.z - low.z) * along) - from;
    let faces = |degrees: f32| Quat::from_rotation_y(side * degrees.to_radians());
    let (road, sill, sole) = (outside.y, low.y, bones.measures.ankle);
    // The arm and the leg next to the door.
    let near = usize::from(side < 0.0);
    let both = |near_one: End, far_one: End| if near == 0 { [near_one, far_one] } else { [far_one, near_one] };
    let stands = |leg: usize, at: Vec3, yaw: f32, raised: f32| End {
        at,
        turn: faces(yaw) * foot(bones, leg, raised),
        bends: faces(yaw) * vec3(0.14 * SIDES[leg], 0.40, 0.90),
    };
    let reaches = |arm: usize, at: Vec3, yaw: f32, down: f32| End {
        at,
        turn: faces(yaw) * nod(-down),
        bends: faces(yaw) * vec3(0.80 * SIDES[arm], -0.35, -0.50),
    };
    let far = 1 - near;

    // Startled, with one hand up, while the arm is already on its way.
    let tilts = |degrees: f32| Quat::from_rotation_z(-side * degrees.to_radians());
    let grabbed = Held {
        hips: sits.hips + vec3(0.05 * side, 0.01, 0.0),
        pelvis: faces(16.0) * sits.pelvis,
        chest: faces(24.0) * tilts(15.0) * sits.chest,
        head: faces(52.0) * tilts(4.0) * sits.head,
        feet: sits.feet,
        hands: both(reaches(near, sits.hips + vec3(0.36 * side, 0.36, 0.20) * size, 40.0, 70.0), sits.hands[far]),
        curl: 0.7,
    };
    let on_the_sill = Held {
        hips: at(edge - 0.27, sill + 0.22, 0.42),
        pelvis: faces(62.0) * nod(6.0),
        chest: faces(74.0) * nod(38.0),
        head: faces(78.0) * nod(6.0),
        feet: both(stands(near, at(edge + 0.20, road + sole, 0.46), 62.0, 0.0), stands(far, at(edge - 0.42, sill + 0.16, 0.86), 40.0, 12.0)),
        hands: both(
            reaches(near, at(edge + 0.30, sill + 0.42, 0.34), 80.0, 60.0),
            reaches(far, at(edge - 0.02, sill + 0.66, 0.88), 60.0, 85.0),
        ),
        curl: 0.8,
    };
    let outside_of_it = Held {
        hips: at(edge + 0.30, road + 0.74 * size, 0.36),
        pelvis: faces(92.0) * nod(32.0),
        chest: faces(98.0) * nod(58.0),
        head: faces(98.0) * nod(26.0),
        feet: both(stands(near, at(edge + 0.26, road + sole + 0.02, 0.28), 90.0, 16.0), stands(far, at(edge + 0.52, road + sole + 0.10, 0.54), 92.0, -6.0)),
        hands: both(
            reaches(near, at(edge + 0.76, road + 0.62, 0.24), 95.0, 62.0),
            reaches(far, at(edge + 0.80, road + 0.72, 0.58), 95.0, 68.0),
        ),
        curl: 0.5,
    };
    let stumbles = Held {
        hips: at(edge + 0.80, road + 0.62 * size, 0.28),
        pelvis: faces(100.0) * nod(48.0),
        chest: faces(102.0) * nod(76.0),
        head: faces(102.0) * nod(40.0),
        feet: both(stands(near, at(edge + 0.36, road + sole + 0.06, 0.22), 96.0, 44.0), stands(far, at(edge + 1.02, road + sole, 0.44), 98.0, 0.0)),
        hands: both(
            reaches(near, at(edge + 1.30, road + 0.46, 0.14), 100.0, 50.0),
            reaches(far, at(edge + 1.34, road + 0.50, 0.46), 100.0, 54.0),
        ),
        curl: 0.2,
    };
    // The leg next to the door comes out first, and the rest of them turns after it: nobody is
    // pulled out over their own knees.
    let turns = Held {
        hips: sits.hips.lerp(on_the_sill.hips, 0.45),
        pelvis: faces(40.0) * sits.pelvis,
        chest: faces(50.0) * tilts(8.0) * sits.chest,
        head: faces(66.0) * sits.head,
        feet: both(stands(near, at(edge + 0.10, sill + 0.10, 0.50), 55.0, 10.0), sits.feet[far]),
        hands: grabbed.hands,
        curl: 0.75,
    };
    let keys = [(0.06, sits), (0.30, grabbed), (0.46, turns), (0.60, on_the_sill), (0.80, outside_of_it), (1.03, stumbles)];
    let next = keys.iter().position(|it| it.0 > time).unwrap_or(keys.len() - 1).max(1);
    let ((start, a), (end, b)) = (&keys[next - 1], &keys[next]);
    a.toward(b, ((time - start) / (end - start)).clamp(0.0, 1.0))
}

/// The door open, one foot out, up from the seat below the edge of the roof, and the door shut
/// again: the way in backwards.
fn out(seat: &Seat, bones: &Bones, exit: &Exit, (phase, moved): (f32, Mat4), gaze: f32) -> Held {
    let sits = seat.held(bones, gaze);
    let (from, measures) = (seat.place(bones), &bones.measures);
    let &Exit { side, outside, low, high } = exit;
    let sit = ease(0.39, 0.72, phase);
    let turn = ease(0.20, 0.48, phase);
    let duck = ease(0.33, 0.55, phase) * (1.0 - ease(0.58, 0.78, phase));
    let pull = ease(0.66, 0.78, phase) * (1.0 - ease(0.92, 1.0, phase));
    let grasp = ease(0.01, 0.14, phase) * (1.0 - ease(0.33, 0.51, phase));
    let yaw = Quat::from_rotation_y(-side * (0.9 * (1.0 - turn) - 0.38 * duck - 0.20 * pull));
    let lean = |angle: f32| yaw * Quat::from_rotation_x(angle);
    let leans = yaw * Quat::from_rotation_z(-side * 0.18 * pull);
    let stood = outside - from + vec3(0.0, measures.hip - 0.025, 0.32 * turn);
    // Whoever gets out on the other side has slid across before.
    let seated = if sits.hips.x * side + from.x * side < 0.0 { sits.hips - Vec3::X * 2.0 * from.x * (1.0 - ease(0.80, 1.0, phase)) } else { sits.hips };
    let hips = stood.lerp(seated, sit) + vec3(side * 0.07 * pull, -0.13 * duck, 0.0);
    let mut held = Held {
        hips,
        pelvis: lean(0.02 + 0.18 * duck).slerp(leans * sits.pelvis, sit),
        chest: lean(0.06 + 0.63 * duck).slerp(leans * sits.chest, sit),
        head: lean(0.02 + 0.33 * duck).slerp(leans * sits.head, sit),
        ..sits
    };
    let mut placed: Vec<Joint> = Vec::new();
    held.trunk(bones, 0.0, &mut placed);
    let sill = low.y - from.y;
    let handle = low.y + 0.41 * (high.y - low.y);
    let edge = side * exit.edge();
    for part in 0..2 {
        let left = SIDES[part];
        let outer = left == side;
        let step = if outer { ease(0.57, 0.81, phase) } else { ease(0.34, 0.61, phase) };
        let toward = |share: f32| Quat::from_rotation_y(-side * 0.62 * (1.0 - share));
        let plant = outside - from + toward(0.0) * vec3(0.105 * left, measures.ankle, if outer { 0.04 } else { -0.03 });
        let lift = 4.0 * step * (1.0 - step);
        let up = Vec3::Y * lift * (0.16 + 0.75 * (sill - plant.y).max(0.0));
        let points = toward(step);
        held.feet[part] = End {
            at: plant.lerp(sits.feet[part].at, step) + up,
            turn: (points * foot(bones, part, 0.0)).slerp(sits.feet[part].turn, step),
            bends: points * vec3(left * (0.15 + 0.45 * lift), 0.72, 1.0),
        };
        let shoulder = placed[SHOULDER[part] + ARM].place;
        let hangs = shoulder + yaw * vec3(0.08 * left, -0.46 + 0.14 * duck, 0.08 + 0.17 * duck);
        let holds = ease(if outer { 0.71 } else { 0.42 }, if outer { 0.99 } else { 0.68 }, phase);
        let wheel = &sits.hands[part];
        let mut hand = hangs.lerp(wheel.at, holds);
        if outer {
            // The handle outside of it at first, and the inside of it on the seat.
            let grip = if phase < 0.6 { vec3(edge + side * 0.05, handle, low.z + 0.17) } else { vec3(edge - side * 0.19, handle, high.z - 0.46) };
            hand = hand.lerp(moved.transform_point3(grip) - from, grasp.max(pull));
        }
        held.hands[part] = End { at: hand, turn: (yaw * nod(-22.0)).slerp(wheel.turn, holds), bends: yaw * vec3(0.65 * left, -0.9, -0.65) };
    }
    held.curl = 0.3 + (sits.curl - 0.3) * sit;
    held
}

/// What somebody holds on to who drags them out: their shoulder next to the door, and the
/// middle of that arm.
pub(super) fn grips(placed: &[Joint], side: f32) -> Option<[Vec3; 2]> {
    let first = SHOULDER[usize::from(side < 0.0)];
    let [shoulder, elbow] = [ARM, FOREARM].map(|it| placed.get(first + it).map(|it| it.place));
    Some([shoulder?, shoulder?.lerp(elbow?, 0.55)])
}
