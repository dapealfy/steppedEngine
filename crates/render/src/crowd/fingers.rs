//! The fingers of the people in the story. Their acts are made for hands like those of the crowd,
//! with one joint for all fingers and one for their tips. How far those two are bent tells which
//! of the shapes the hand has that scripts/character/acts/hands.py knows, and that says where
//! each finger goes.

use glam::{Quat, Vec3, Vec4};
use studio_assets::crowd::{Bone, FINGER_BONES, FIRST_FINGER, Hands, Look};
use studio_assets::people::Joint;

/// What a hand can be like: how far the index bends at each of its joints, and then the others
/// after it, in degrees; how far they spread; how far the thumb bends, and how far it comes round
/// in front of the palm, in radians.
struct Shape {
    bend: [[f32; 3]; 4],
    spread: f32,
    thumb: [f32; 3],
    across: f32,
}

const fn shape(bend: [[f32; 3]; 4], spread: f32, thumb: [f32; 3], across: f32) -> Shape {
    Shape { bend, spread, thumb, across }
}

/// As at rest, and then all of hands.py.
const SHAPES: [Shape; 19] = [
    shape([[0.0; 3]; 4], 0.0, [0.0; 3], 0.0),
    // Hanging down.
    shape([[22.0, 34.0, 18.0], [30.0, 40.0, 20.0], [36.0, 44.0, 22.0], [40.0, 46.0, 22.0]], -3.0, [0.21, 0.24, 0.28], 0.0),
    // Open, asking for something, and flat.
    shape([[10.0, 18.0, 10.0], [14.0, 22.0, 12.0], [18.0, 26.0, 14.0], [22.0, 30.0, 16.0]], 4.0, [0.05, 0.15, 0.2], 0.1),
    shape([[12.0, 20.0, 12.0], [16.0, 22.0, 12.0], [20.0, 24.0, 12.0], [24.0, 28.0, 14.0]], 5.0, [-0.05, 0.1, 0.15], 0.0),
    shape([[6.0, 8.0, 5.0], [8.0, 8.0, 5.0], [8.0, 10.0, 5.0], [10.0, 12.0, 6.0]], 1.0, [0.05, 0.05, 0.1], 0.1),
    // A fist.
    shape([[78.0, 92.0, 55.0], [80.0, 96.0, 55.0], [82.0, 96.0, 55.0], [82.0, 92.0, 55.0]], -3.0, [0.35, 0.55, 0.75], 0.75),
    // Around a phone, looking at it and talking into it.
    shape([[12.0, 46.0, 34.0], [14.0, 50.0, 36.0], [16.0, 52.0, 38.0], [20.0, 56.0, 40.0]], 2.0, [0.20, 0.25, 0.25], 0.55),
    shape([[20.0, 30.0, 18.0], [34.0, 46.0, 26.0], [40.0, 52.0, 28.0], [46.0, 56.0, 30.0]], 2.0, [0.25; 3], 0.55),
    // With a pen, with something small, and with a cigarette.
    shape([[4.0, 46.0, 42.0], [12.0, 52.0, 42.0], [34.0, 60.0, 36.0], [44.0, 60.0, 36.0]], -2.0, [0.30, 0.28, 0.30], 0.80),
    shape([[44.0, 42.0, 18.0], [50.0, 48.0, 22.0], [58.0, 56.0, 28.0], [62.0, 58.0, 30.0]], -2.0, [0.35, 0.25, 0.25], 0.8),
    shape([[20.0, 22.0, 12.0], [24.0, 26.0, 14.0], [36.0, 44.0, 24.0], [42.0, 50.0, 28.0]], 1.0, [0.20, 0.25, 0.25], 0.35),
    // Around a handle, lying on something, with the thumb up, and around a cup.
    shape([[62.0, 68.0, 32.0], [64.0, 72.0, 34.0], [66.0, 74.0, 36.0], [68.0, 74.0, 36.0]], 0.0, [0.2, 0.3, 0.4], 0.3),
    shape([[22.0, 24.0, 12.0], [24.0, 26.0, 14.0], [26.0, 28.0, 14.0], [28.0, 30.0, 16.0]], 6.0, [0.0, 0.15, 0.2], 0.1),
    shape([[74.0, 90.0, 52.0], [78.0, 94.0, 52.0], [80.0, 94.0, 52.0], [80.0, 90.0, 52.0]], -3.0, [-0.45, -0.15, -0.1], -0.1),
    shape([[34.0, 38.0, 20.0], [38.0, 40.0, 22.0], [42.0, 44.0, 24.0], [48.0, 48.0, 26.0]], -4.0, [0.25, 0.2, 0.25], 0.5),
    // Around a hot glass, by the ends of the fingers.
    shape([[45.0, 21.0, 12.0], [50.0, 23.0, 12.0], [52.0, 22.0, 12.0], [54.0, 22.0, 12.0]], -9.0, [-1.08, -0.06, 0.22], -0.88),
    // Counting: one, two, three.
    shape([[0.0, 4.0, 3.0], [86.0, 72.0, 30.0], [88.0, 70.0, 28.0], [88.0, 66.0, 26.0]], 0.0, [0.05, 0.62, 0.62], 0.55),
    shape([[0.0, 4.0, 3.0], [3.0, 5.0, 3.0], [87.0, 74.0, 30.0], [86.0, 70.0, 28.0]], 5.0, [0.10, 0.70, 0.66], 0.72),
    shape([[0.0, 4.0, 3.0], [2.0, 4.0, 3.0], [6.0, 7.0, 4.0], [92.0, 66.0, 24.0]], 5.0, [0.16, 0.78, 0.70], 0.92),
];

impl Shape {
    /// How far the two joints of a hand of the crowd are bent for it, in degrees, as rigs.py says.
    fn seen(&self) -> [f32; 2] {
        let mean = |of: fn(&[f32; 3]) -> f32| 0.25 * self.bend.iter().map(of).sum::<f32>();
        [mean(|it| it[0]), 0.6 * mean(|it| it[1] + it[2])]
    }

    /// The shape of a hand whose joints are bent so far.
    fn of(seen: [f32; 2]) -> Self {
        let mut result = shape([[0.0; 3]; 4], 0.0, [0.0; 3], 0.0);
        let mut whole = 0.0;
        for it in &SHAPES {
            let [a, b] = it.seen();
            let much = ((a - seen[0]).powi(2) + (b - seen[1]).powi(2) + 0.3).powi(-2);
            whole += much;
            let add = |to: &mut f32, value: f32| *to += (value - *to) * much / whole;
            for (to, from) in result.bend.as_flattened_mut().iter_mut().zip(it.bend.as_flattened()) {
                add(to, *from);
            }
            for (to, &from) in result.thumb.iter_mut().zip(&it.thumb) {
                add(to, from);
            }
            add(&mut result.spread, it.spread);
            add(&mut result.across, it.across);
        }
        // On the whole the fingers are bent as far as the acts say, also between two shapes.
        let [a, b] = result.seen();
        for it in &mut result.bend {
            it[0] += seen[0] - a;
            it[1] += (seen[1] - b) / 1.2;
            it[2] += (seen[1] - b) / 1.2;
        }
        result
    }
}

/// One arm at rest.
struct Side {
    /// Which bones the lower arm, the hand, its fingers and their tips are.
    bones: [usize; 4],
    left: f32,
    elbow: Vec3,
    wrist: Vec3,
    /// Where the fingers point, and where the palm looks.
    points: Vec3,
    palm: Vec3,
    /// The joints of the thumb and of the fingers.
    joints: [[Vec3; 3]; 5],
}

/// The hands of somebody in the story.
pub struct Fingers([Side; 2]);

impl Fingers {
    pub fn new(hands: &Hands, look: &Look) -> Option<Self> {
        let of = |name: &str| look.bones.iter().position(|it: &Bone| it.name == name);
        let side = |name: &str, left: f32| -> Option<Side> {
            let bones = [of(&format!("{name}ForeArm"))?, of(&format!("{name}Hand"))?, of(&format!("{name}Fingers"))?, of(&format!("{name}Tips"))?];
            let [elbow, wrist, knuckles, _] = bones.map(|it| look.bones[it].at);
            let points = (knuckles - wrist).normalize_or(Vec3::NEG_Y);
            let palm = Vec3::NEG_X * left;
            let place = |it: Vec3| Vec3::new(it.x * left, it.y, it.z) * look.size + Vec3::Y * look.lift;
            let mut joints = [[Vec3::ZERO; 3]; 5];
            for (to, &from) in joints.as_flattened_mut().iter_mut().zip(hands.joints.get(..15)?) {
                *to = place(from);
            }
            Some(Side { bones, left, elbow, wrist, points, palm: (palm - points * palm.dot(points)).normalize_or(palm), joints })
        };
        Some(Self([side("Left", 1.0)?, side("Right", -1.0)?]))
    }

    /// Adds all bones of somebody to a list, whose own ones moved like that: those first, and from
    /// `FIRST_FINGER` on those of their hands.
    pub fn follow(&self, own: &[[Vec4; 2]], to: &mut Vec<[Vec4; 2]>) {
        let first = to.len();
        to.extend(own);
        to.resize(first + FIRST_FINGER, Joint::IDENTITY.dual());
        for side in &self.0 {
            side.follow(own, to);
        }
        debug_assert_eq!(to.len(), first + FIRST_FINGER + 2 * FINGER_BONES);
    }
}

/// How far a turn goes around an axis, in radians.
fn turned_around(turn: Quat, axis: Vec3) -> f32 {
    let angle = 2.0 * turn.xyz().dot(axis).atan2(turn.w);
    // The shorter way round.
    (angle + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI
}

/// Turns something around a place.
fn around(place: Vec3, turn: Quat) -> Joint {
    Joint { turn, place: place - turn * place }
}

impl Side {
    fn follow(&self, own: &[[Vec4; 2]], to: &mut Vec<[Vec4; 2]>) {
        let [lower, hand, fingers, tips] = self.bones.map(|it| Joint::of(own[it]));
        let hinge = Vec3::new(0.0, 0.0, -self.left);
        let bent = |inner: Joint, outer: Joint| turned_around(inner.turn.conjugate() * outer.turn, hinge).to_degrees();
        let shape = Shape::of([bent(hand, fingers).clamp(-30.0, 110.0), bent(fingers, tips).clamp(-30.0, 110.0)]);

        let [thumb, rest @ ..] = &self.joints;
        // Before it bends it comes around, in front of the palm.
        let mut whole = Quat::from_axis_angle(self.points, -shape.across * self.left);
        let toward = rest[1][0] - thumb[0] + 0.02 * self.palm;
        let axis = (thumb[2] - thumb[1]).cross(toward).normalize_or(self.palm);
        let mut place = thumb[0];
        for joint in 0..3 {
            if joint > 0 {
                place += whole * (thumb[joint] - thumb[joint - 1]);
            }
            whole *= Quat::from_axis_angle(axis, shape.thumb[joint]);
            to.push(hand.after(Joint { turn: whole, place: place - whole * thumb[joint] }).dual());
        }
        for (number, (finger, bend)) in rest.iter().zip(&shape.bend).enumerate() {
            let mut whole = Quat::from_axis_angle(self.palm, (shape.spread * (1.5 - number as f32) * self.left).to_radians());
            let mut place = finger[0];
            for joint in 0..3 {
                if joint > 0 {
                    place += whole * (finger[joint] - finger[joint - 1]);
                }
                let start = joint.min(1);
                let axis = (finger[start + 1] - finger[start]).cross(self.palm).normalize_or(hinge);
                whole *= Quat::from_axis_angle(axis, bend[joint].to_radians());
                to.push(hand.after(Joint { turn: whole, place: place - whole * finger[joint] }).dual());
            }
        }
        // The lower arm turns along with the hand, more and more towards the wrist.
        let along = (self.wrist - self.elbow).normalize_or(Vec3::NEG_Y);
        let twist = turned_around(lower.turn.conjugate() * hand.turn, along);
        for share in [0.5, 1.0] {
            to.push(lower.after(around(self.elbow, Quat::from_axis_angle(along, share * twist))).dual());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hand_has_the_shape_that_its_two_joints_tell() {
        for it in &SHAPES {
            let found = Shape::of(it.seen());
            for (a, b) in found.bend.as_flattened().iter().zip(it.bend.as_flattened()) {
                assert!((a - b).abs() < 6.0, "{a} degrees instead of {b}");
            }
        }
    }

    #[test]
    fn a_turn_around_an_axis_is_found_again() {
        for angle in [-2.0_f32, -0.3, 0.0, 1.4, 3.0] {
            let axis = Vec3::new(0.2, -0.9, 0.3).normalize();
            assert!((turned_around(Quat::from_axis_angle(axis, angle), axis) - angle).abs() < 1e-3);
        }
    }
}
