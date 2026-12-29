//! What becomes of somebody whom a car hits. Their body is thirteen pieces for that long,
//! which hang together by joints that bend as far as real ones do. The physics throws
//! them over the bonnet, turns them over and lets them slide until they lie. For the first
//! second or two their muscles pull them together, as those of anybody who falls.

use std::f32::consts::PI;

use glam::{Mat3, Quat, Vec2, Vec3, Vec3Swizzles, vec2, vec3};
use rapier3d::prelude::*;
use studio_assets::people::Joint;

use super::bones::*;
use crate::land::{Surroundings, kind};
use crate::limits::Limits;
use crate::math::{from_physics, from_pose, pose, to_physics};
use crate::rolling::Tread;
use crate::{STEP, water};

/// The pieces, the left ones first.
const PELVIS: usize = 0;
const CHEST: usize = 1;
const SKULL: usize = 2;
const UPPER_ARM: [usize; 2] = [3, 5];
const LOWER_ARM: [usize; 2] = [4, 6];
const UPPER_LEG: [usize; 2] = [7, 10];
const LOWER_LEG: [usize; 2] = [8, 11];
const SOLE: [usize; 2] = [9, 12];
const PIECES: usize = 13;
/// Every piece after the one on which it hangs, beginning with the chest.
const INWARDS: [(usize, Option<usize>); PIECES] = [
    (CHEST, None),
    (PELVIS, Some(CHEST)),
    (SKULL, Some(CHEST)),
    (3, Some(CHEST)),
    (4, Some(3)),
    (5, Some(CHEST)),
    (6, Some(5)),
    (7, Some(PELVIS)),
    (8, Some(7)),
    (9, Some(8)),
    (10, Some(PELVIS)),
    (11, Some(10)),
    (12, Some(11)),
];

/// Nothing of somebody moves faster than this, in metres and radians a second, however
/// they get jammed.
const FASTEST: f32 = 32.0;
const SPINS: f32 = 26.0;
/// They have come to rest below this speed, in metres a second.
const RESTS: f32 = 0.16;
/// A jolt of so many metres a second in one step is a thud.
const THUD: f32 = 1.5;
/// A wheel that rolls over somebody pulls them along with this part of its speed.
const DRAGS: f32 = 0.35;
/// Nothing of them comes back from a wall or from the ground faster than this, in metres a
/// second: nobody bounces like a ball.
const BOUNCES: f32 = 0.7;
/// That holds for all of them together if they came at it with more metres a second than the
/// first, for so many seconds.
const AGAINST: (f32, f32) = (1.0, 0.35);
/// Whoever has not got further than this in so many seconds has come to rest as well, even if a
/// hand or a foot still twitches.
const STAYS: (f32, f32) = (0.10, 0.9);
/// Whoever is slower than this can pull themselves together, in metres a second.
const CALMS: f32 = 0.7;

pub struct Ragdoll {
    bodies: [RigidBodyHandle; PIECES],
    /// Every piece as a rod: from where to where in its own frame, and how thick.
    rods: [([Vec3; 2], f32); PIECES],
    joints: Vec<(ImpulseJointHandle, Muscle)>,
    /// How far their joints go, and those that are balls.
    limits: Limits,
    balls: Vec<Ball>,
    /// Where all pieces are in the world, and where they were a step before.
    now: [Joint; PIECES],
    before: [Joint; PIECES],
    /// How fast the chest moved in the last step, and all pieces on the average.
    velocity: Vec3,
    goes: Vec3,
    /// What they have just hit: which way that faces, and for how many seconds more they do not
    /// come back from there.
    against: Vec<(Vec3, f32)>,
    /// Seconds since the hit, and since they came to rest.
    time: f32,
    still: f32,
    /// The same since they have been slow enough to pull themselves together.
    calm: f32,
    /// Where their hips were, and for how many seconds they have been about there.
    stays: (Vec3, f32),
    /// The hardest jolt so far, and seconds since the last thud.
    pub hardest: f32,
    quiet: f32,
    size: f32,
}

/// A joint between two pieces that turns any way, `at` this place in the frame of the second one.
struct Ball {
    pieces: [usize; 2],
    at: Vec3,
    hangs: Hangs,
}

/// The bones that share how far such a joint turns, how hard its flesh holds it back before it is at its
/// end, in newton metres for each radian, and the pieces that move if it is turned back, with how much of
/// that each of them does.
#[derive(Clone, Copy)]
struct Hangs {
    bones: &'static [usize],
    firm: f32,
    moves: &'static [(usize, f32)],
}

/// Both halves of a body are about as heavy, so each does half of what the back has to turn back.
const BACK: Hangs = Hangs {
    bones: &[SPINE, SPINE1, SPINE2],
    firm: 100.0,
    moves: &[(1, 0.5), (2, 0.5), (3, 0.5), (4, 0.5), (5, 0.5), (6, 0.5), (0, -0.5), (7, -0.5), (8, -0.5), (9, -0.5), (10, -0.5), (11, -0.5), (12, -0.5)],
};
const NAPE: Hangs = Hangs { bones: &[NECK, HEAD], firm: 10.0, moves: &[(SKULL, 1.0)] };
const SHOULDERS: [Hangs; 2] = [
    Hangs { bones: &[SHOULDER[0] + ARM], firm: 8.0, moves: &[(3, 1.0), (4, 1.0)] },
    Hangs { bones: &[SHOULDER[1] + ARM], firm: 8.0, moves: &[(5, 1.0), (6, 1.0)] },
];
const HIP: [Hangs; 2] = [
    Hangs { bones: &[THIGH[0]], firm: 25.0, moves: &[(7, 1.0), (8, 1.0), (9, 1.0)] },
    Hangs { bones: &[THIGH[1]], firm: 25.0, moves: &[(10, 1.0), (11, 1.0), (12, 1.0)] },
];
const ANKLE: [Hangs; 2] = [
    Hangs { bones: &[THIGH[0] + FOOT], firm: 4.0, moves: &[(9, 1.0)] },
    Hangs { bones: &[THIGH[1] + FOOT], firm: 4.0, moves: &[(12, 1.0)] },
];

/// How muscles hold a joint while somebody falls: to which angle around each axis.
#[derive(Clone, Copy)]
struct Muscle {
    toward: Vec3,
    /// Around how many axes it turns.
    axes: usize,
    strong: f32,
}

/// What one jolt was like, for those who hear it.
#[derive(Clone, Copy, Debug)]
pub struct Thud {
    pub at: Vec3,
    pub hard: f32,
}

/// The bone that each piece moves.
fn bone(piece: usize) -> usize {
    match piece {
        PELVIS => HIPS,
        CHEST => SPINE2,
        SKULL => HEAD,
        3 => SHOULDER[0] + ARM,
        4 => SHOULDER[0] + FOREARM,
        5 => SHOULDER[1] + ARM,
        6 => SHOULDER[1] + FOREARM,
        7..=9 => THIGH[0] + piece - 7,
        _ => THIGH[1] + piece - 10,
    }
}

/// The shape of a piece around its bone while they stand relaxed, and what it weighs in
/// somebody of 1.75 m.
fn flesh(bones: &Bones, piece: usize) -> (Pose, SharedShape, f32) {
    let at = |bone: usize| bones.at[bone];
    let own = at(bone(piece));
    let size = bones.measures.scale;
    let rod = |from: Vec3, to: Vec3, thick: f32| {
        let shape = SharedShape::capsule(to_physics(from - own), to_physics(to - own), thick * size);
        (Pose::IDENTITY, shape)
    };
    let side = |pieces: [usize; 2]| usize::from(piece == pieces[1]);
    let ((place, shape), mass) = match piece {
        PELVIS => {
            let wide = vec3(0.075 * size, 0.0, 0.0);
            let middle = at(HIPS) + vec3(0.0, 0.02, -0.005) * size;
            (rod(middle - wide, middle + wide, 0.112), 13.0)
        }
        CHEST => {
            // From the lowest ribs to the collar bones, flatter than it is wide.
            let (low, high) = (at(SPINE1), at(NECK) - Vec3::Y * 0.02 * size);
            let middle = 0.5 * (low + high) + Vec3::Z * 0.012 * size;
            let half = vec3(0.150, 0.0, 0.106) * size + Vec3::Y * 0.5 * (high.y - low.y);
            let round = 0.06 * size;
            let shape = SharedShape::round_cuboid(half.x - round, half.y - round, half.z - round, round);
            ((Pose::from_translation(to_physics(middle - own)), shape), 26.0)
        }
        SKULL => {
            let middle = own + vec3(0.0, 0.075, 0.018) * size;
            ((Pose::from_translation(to_physics(middle - own)), SharedShape::ball(0.098 * size)), 5.2)
        }
        3 | 5 => {
            let first = SHOULDER[side(UPPER_ARM)];
            (rod(at(first + ARM), at(first + FOREARM), 0.045), 2.3)
        }
        4 | 6 => {
            let first = SHOULDER[side(LOWER_ARM)];
            let (elbow, wrist) = (at(first + FOREARM), at(first + HAND));
            (rod(elbow, wrist + (wrist - elbow) * 0.36, 0.036), 1.9)
        }
        7 | 10 => {
            let first = THIGH[side(UPPER_LEG)];
            (rod(at(first).lerp(at(first + SHIN), 0.12), at(first + SHIN), 0.070), 9.2)
        }
        8 | 11 => {
            let first = THIGH[side(LOWER_LEG)];
            (rod(at(first + SHIN), at(first + FOOT), 0.047), 3.9)
        }
        _ => {
            let first = THIGH[side(SOLE)];
            let (ankle, ball) = (at(first + FOOT), at(first + TOES));
            let heel = vec3(ankle.x, ball.y, ankle.z - 0.03 * size);
            (rod(heel, ball + (ball - heel) * 0.22, 0.034), 1.3)
        }
    };
    (place, shape, mass * size.powi(3))
}

/// Whoever is just getting up at a wall may have a foot in it. The physics would keep it on the far
/// side, so they go limp that much further away from the wall.
fn in_front_of_walls(around: &Surroundings, bones: &Bones, mut placed: [Joint; PIECES]) -> [Joint; PIECES] {
    /// No further than this, in metres.
    const MOST: f32 = 0.35;
    let chest = placed[CHEST].place;
    let mut away = Vec3::ZERO;
    for (piece, it) in placed.iter().enumerate() {
        let (own, shape, _) = flesh(bones, piece);
        let ([from, to], thick) = rod_of(own, &shape);
        for end in [from, to].map(|at| it.place + it.turn * at) {
            let Some((at, normal)) = crossed(around, chest, end, &[kind::HOUSES]) else { continue };
            let lacks = (at + normal * thick - end - away).dot(normal);
            away += normal * lacks.max(0.0);
        }
    }
    let away = away.with_y(0.0).clamp_length_max(MOST);
    placed.iter_mut().for_each(|it| it.place += away);
    placed
}

/// About the same shape as a rod.
fn rod_of(place: Pose, shape: &SharedShape) -> ([Vec3; 2], f32) {
    if let Some(it) = shape.as_capsule() {
        return ([it.segment.a, it.segment.b].map(|it| from_physics(place * it)), it.radius);
    }
    let half = from_physics(shape.compute_local_aabb().half_extents());
    let middle = from_physics(place.translation);
    let thick = half.min_element();
    // As long as it is high.
    let along = Vec3::Y * (half.y - thick).max(0.0);
    ([middle - along, middle + along], thick)
}

impl Ragdoll {
    /// Lets somebody go limp whose bones are at `placed` in their own frame, which stands
    /// at `place` and faces `heading`. They keep the speed that they had.
    pub fn new(around: &mut Surroundings, bones: &Bones, placed: &[Joint], (place, heading): (Vec2, f32), velocity: Vec2) -> Self {
        let frame = Joint { turn: Quat::from_rotation_y(PI - heading), place: vec3(place.x, 0.0, place.y) };
        let now: [Joint; PIECES] = std::array::from_fn(|piece| {
            let it = frame.after(placed[bone(piece)]);
            Joint { turn: it.turn.normalize(), place: it.place }
        });
        let now = in_front_of_walls(around, bones, now);
        let speed = vec3(velocity.x, 0.0, velocity.y);
        let mut rods = [([Vec3::ZERO; 2], 0.0); PIECES];
        let bodies = std::array::from_fn(|piece| {
            let (own, shape, mass) = flesh(bones, piece);
            rods[piece] = rod_of(own, &shape);
            // Thin limbs would spin too easily around themselves for the physics to hold
            // on to them.
            let mut weighs = shape.mass_properties(1.0);
            weighs.set_mass(mass, true);
            let least = mass * (0.075 * bones.measures.scale).powi(2);
            let inertia = weighs.principal_inertia().max(Vector::splat(least));
            let weighs = MassProperties::with_principal_inertia_frame(own * weighs.local_com, mass, inertia, own.rotation * weighs.principal_inertia_local_frame);
            let body = RigidBodyBuilder::dynamic()
                .pose(pose(now[piece].place, now[piece].turn))
                .linvel(to_physics(speed))
                .additional_mass_properties(weighs)
                .linear_damping(0.04)
                .angular_damping(0.9)
                .additional_solver_iterations(6)
                .ccd_enabled(piece <= SKULL)
                .can_sleep(false);
            let collider = ColliderBuilder::new(shape)
                .position(own)
                .density(0.0)
                .friction(0.75)
                .restitution(0.0)
                .user_data(kind::PEOPLE)
                .collision_groups(limbs());
            around.world.insert(body, collider).0
        });
        let mut it = Self {
            bodies,
            rods,
            joints: Vec::new(),
            limits: bones.limits.clone(),
            balls: Vec::new(),
            now,
            before: now,
            velocity: speed,
            goes: speed,
            against: Vec::new(),
            time: 0.0,
            still: 0.0,
            calm: 0.0,
            stays: (now[PELVIS].place, 0.0),
            hardest: 0.0,
            quiet: 1.0,
            size: bones.measures.scale,
        };
        it.connect(around, bones);
        it
    }

    /// They lay there already, and no muscle pulls them together any more.
    pub fn slacken(&mut self) {
        self.time = 2.0;
    }

    /// Something takes their chest and arms along, by so many metres a second.
    pub fn push(&self, around: &mut Surroundings, by: Vec2) {
        for (piece, share) in [(PELVIS, 0.7), (CHEST, 1.0), (SKULL, 0.8), (3, 1.0), (4, 1.0), (5, 1.0), (6, 1.0), (7, 0.4), (10, 0.4)] {
            if let Some(body) = around.world.bodies.get_mut(self.bodies[piece]) {
                let velocity = from_physics(body.linvel()) + vec3(by.x, 0.0, by.y) * share;
                body.set_linvel(to_physics(velocity), true);
            }
        }
    }

    /// Everything of them goes faster by that, and turns around their hips.
    pub fn toss(&self, around: &mut Surroundings, by: Vec3, spin: Vec3) {
        let hips = self.now[PELVIS].place;
        for (piece, handle) in self.bodies.iter().enumerate() {
            let Some(body) = around.world.bodies.get_mut(*handle) else { continue };
            let velocity = from_physics(body.linvel()) + by + spin.cross(self.now[piece].place - hips);
            body.set_linvel(to_physics(velocity), true);
            body.set_angvel(to_physics(from_physics(body.angvel()) + spin), true);
        }
    }

    /// Hangs all pieces together, by joints that go as far as those of anybody. Where muscles pull
    /// them is told in degrees, around the axes of somebody who stands: around x they bend forwards,
    /// around y they turn to the left, and around z their left side goes up.
    fn connect(&mut self, around: &mut Surroundings, bones: &Bones) {
        let at = |bone: usize| bones.at[bone];
        let own = |piece: usize| at(bone(piece));
        let mut ball = |it: &mut Self, [from, to]: [usize; 2], place: Vec3, hangs: Hangs, toward: [f32; 3], strong: f32| {
            let Some((frames, limits)) = bones.limits.hangs(hangs.bones) else { return };
            it.balls.push(Ball { pieces: [from, to], at: place - own(to), hangs });
            let mut joint = GenericJointBuilder::new(JointAxesMask::LOCKED_SPHERICAL_AXES)
                .local_frame1(pose(place - own(from), frames[0]))
                .local_frame2(pose(place - own(to), frames[1]))
                .contacts_enabled(false);
            for (axis, limits) in ANGLES.into_iter().zip(limits) {
                joint = joint.limits(axis, limits);
            }
            let handle = around.world.insert_impulse_joint(it.bodies[from], it.bodies[to], joint.build());
            // The physics counts how far it is turned around each axis from the middle.
            let goal = frames[0].inverse() * Quat::from_scaled_axis(Vec3::from_array(toward) * PI / 180.0) * frames[1];
            let goal = if goal.w < 0.0 { -goal } else { goal };
            let toward = Vec3::from_array(goal.xyz().to_array().map(|it| 2.0 * it.clamp(-1.0, 1.0).asin()));
            it.joints.push((handle, Muscle { toward, axes: 3, strong }));
        };
        let spine = at(SPINE1).lerp(at(SPINE), 0.3);
        ball(self, [PELVIS, CHEST], spine, BACK, [24.0, 0.0, 0.0], 1.0);
        let nape = at(NECK).lerp(at(HEAD), 0.45);
        ball(self, [CHEST, SKULL], nape, NAPE, [18.0, 0.0, 0.0], 1.3);
        for side in 0..2 {
            let left = SIDES[side];
            let (arm, leg) = (SHOULDER[side], THIGH[side]);
            ball(self, [CHEST, UPPER_ARM[side]], at(arm + ARM), SHOULDERS[side], [-58.0, 0.0, 26.0 * left], 0.8);
            ball(self, [PELVIS, UPPER_LEG[side]], at(leg), HIP[side], [-42.0, 0.0, 8.0 * left], 0.7);
            ball(self, [LOWER_LEG[side], SOLE[side]], at(leg + FOOT), ANKLE[side], [22.0, 0.0, 0.0], 0.8);
        }
        for side in 0..2 {
            let (arm, leg) = (SHOULDER[side], THIGH[side]);
            let hinge = bones.arms[side].hinge;
            // Flesh is in the way before a joint is at its end.
            let high = [arm + FOREARM, leg + SHIN].map(|it| bones.limits.bends(it) - 10.0);
            self.hinge(around, bones, [UPPER_ARM[side], LOWER_ARM[side]], [at(arm + ARM), at(arm + FOREARM), at(arm + HAND)], hinge, (3.0, high[0], 96.0));
            self.hinge(around, bones, [UPPER_LEG[side], LOWER_LEG[side]], [at(leg), at(leg + SHIN), at(leg + FOOT)], Vec3::X, (2.0, high[1], 62.0));
        }
    }

    /// An elbow or a knee between two pieces, where the limb goes through these places at
    /// rest. It bends around `axis` between two angles, and muscles pull it to the third.
    fn hinge(&mut self, around: &mut Surroundings, bones: &Bones, [from, to]: [usize; 2], limb: [Vec3; 3], axis: Vec3, (low, high, toward): (f32, f32, f32)) {
        // How far it is bent right now. However the lower part is turned around itself, it
        // stays like that, as long as it can be.
        let turned = bones.limits.held(bone(to), self.now[from].turn.inverse() * self.now[to].turn);
        let upper = (limb[1] - limb[0]).normalize();
        let lower = turned * (limb[2] - limb[1]).normalize();
        let flat = |it: Vec3| (it - axis * it.dot(axis)).normalize_or(upper);
        let (a, b) = (flat(upper), flat(lower));
        let bent = a.cross(b).dot(axis).atan2(a.dot(b));
        let other = axis.any_orthonormal_vector();
        let frame = Quat::from_mat3(&Mat3::from_cols(axis, other, axis.cross(other)));
        let second = turned.inverse() * Quat::from_axis_angle(axis, bent) * frame;
        let joint = GenericJointBuilder::new(JointAxesMask::LOCKED_REVOLUTE_AXES)
            .local_frame1(pose(limb[1] - limb[0], frame))
            .local_frame2(pose(Vec3::ZERO, second.normalize()))
            .limits(JointAxis::AngX, [low.to_radians().min(bent), high.to_radians()])
            .contacts_enabled(false);
        let handle = around.world.insert_impulse_joint(self.bodies[from], self.bodies[to], joint.build());
        self.joints.push((handle, Muscle { toward: vec3(toward.to_radians(), 0.0, 0.0), axes: 1, strong: 1.0 }));
    }

    /// Right before the world moves on: muscles pull, and water carries.
    pub fn pull(&mut self, around: &mut Surroundings) {
        // Strong at first, and hardly any more once they have lain down.
        let tense = 1.0 - ((self.time - 0.55) / 1.3).clamp(0.0, 1.0);
        for (handle, muscle) in &self.joints {
            let Some(joint) = around.world.impulse_joints.get_mut(*handle, false) else { continue };
            let (stiff, soft) = (muscle.strong * 85.0 * tense * tense, 3.5 + 8.5 * tense);
            for (index, axis) in ANGLES.into_iter().enumerate().take(muscle.axes) {
                joint.data.set_motor_position(axis, muscle.toward[index], stiff, soft);
            }
        }
        self.resist(around);
        for handle in self.bodies {
            let Some(body) = around.world.bodies.get_mut(handle) else { continue };
            let middle = from_physics(body.center_of_mass());
            let Some(level) = water::surface(&around.land, middle, around.time) else { continue };
            // Nearly as heavy as water, so they float just below its surface.
            let deep = ((level - middle.y) / (0.22 * self.size)).clamp(0.0, 1.0);
            if deep > 0.0 {
                // Waves take them along to the beach.
                let flow = water::breaks(&around.land, middle).map_or(Vec2::ZERO, |(spot, depth)| spot.drift(middle.xz(), depth, around.time));
                let (mass, velocity) = (body.mass(), from_physics(body.linvel()) - vec3(flow.x, 0.0, flow.y));
                let push = Vec3::Y * 9.81 * 1.05 * deep - velocity * (1.6 + 0.7 * velocity.length()) * deep;
                body.apply_impulse(to_physics(push * mass * STEP), true);
            }
        }
    }

    /// The two pieces of a joint, how fast each of them turns, and which turn would take the second one from
    /// how it is to how `goes` would have each of its bones.
    fn way_back(&self, around: &Surroundings, ball: &Ball, goes: impl Fn(usize, Quat) -> Quat) -> Option<([Joint; 2], [Vec3; 2], Vec3)> {
        let bodies = &around.world.bodies;
        let [from, to] = ball.pieces.map(|it| bodies.get(self.bodies[it]));
        let [from, to] = [from?, to?].map(|it| (from_pose(it.position()), from_physics(it.angvel())));
        let count = ball.hangs.bones.len() as f32;
        let part = Quat::IDENTITY.slerp(from.0.1.inverse() * to.0.1, 1.0 / count);
        let back = goes(ball.hangs.bones[0], part) * part.inverse();
        let back = from.0.1 * (if back.w < 0.0 { -back } else { back }).to_scaled_axis() * count;
        Some(([from, to].map(|((place, turn), _)| Joint { turn, place }), [from.1, to.1], back))
    }

    /// Nobody lies there with their neck wrung and their back like a bridge: long before a joint is at its
    /// end, flesh holds it back.
    fn resist(&self, around: &mut Surroundings) {
        /// How much of that slows it down, in seconds.
        const SLOWS: f32 = 0.03;
        for ball in &self.balls {
            let Some((_, [first, second], back)) = self.way_back(around, ball, |bone, turn| self.limits.eased(bone, turn)) else { continue };
            let axis = back.normalize_or_zero();
            if back.length() < 0.02 {
                continue;
            }
            let pull = (back + axis * SLOWS * (first - second).dot(axis)) * ball.hangs.firm * STEP;
            for (piece, sign) in ball.pieces.into_iter().zip([-1.0, 1.0]) {
                if let Some(body) = around.world.bodies.get_mut(self.bodies[piece]) {
                    body.apply_torque_impulse(to_physics(pull * sign), true);
                }
            }
        }
    }

    /// Turns back what a blow has turned further than anybody's joints go. The physics only knows how
    /// far a joint turns around each of its axes, and is content with much that is beyond them all;
    /// and once somebody lies there with a leg like that, their weight keeps it there.
    fn stop(&self, around: &mut Surroundings) {
        /// Such a part of what is too much is gone after one step, but no more than so many radians.
        const RETURNS: f32 = 0.25;
        const MOST: f32 = 0.10;
        for ball in &self.balls {
            let Some(([_, to], [first, second], back)) = self.way_back(around, ball, |bone, turn| self.limits.held(bone, turn)) else { continue };
            let bodies = &around.world.bodies;
            let (far, axis) = (back.length(), back.normalize_or_zero());
            if far < 1e-3 {
                continue;
            }
            // What hangs on the joint turns back around it, unless a wall is in its way, and goes no
            // further out.
            let (by, stops) = (axis * (RETURNS * far).min(MOST), axis * (first - second).dot(axis).max(0.0));
            let middle = to.place + to.turn * ball.at;
            let moved = |piece: usize, share: f32| {
                let (place, turn) = from_pose(bodies.get(self.bodies[piece])?.position());
                let turned = Quat::from_scaled_axis(by * share);
                Some([Joint { turn, place }, Joint { turn: (turned * turn).normalize(), place: middle + turned * (place - middle) }])
            };
            let hits = |[old, new]: [Joint; 2], piece: usize| {
                let ([from, to], thick) = self.rods[piece];
                let [a, b] = [old, new].map(|it| it.place + it.turn * (0.5 * (from + to)));
                crossed(around, a, b + (b - a).normalize_or_zero() * 2.0 * thick, &[kind::HOUSES]).is_some()
            };
            let there: Vec<_> = ball.hangs.moves.iter().filter_map(|&(piece, share)| Some((piece, share, moved(piece, share)?))).collect();
            let free = !there.iter().any(|&(piece, _, way)| hits(way, piece));
            for (piece, share, [_, new]) in there {
                let Some(body) = around.world.bodies.get_mut(self.bodies[piece]) else { continue };
                if free {
                    body.set_position(pose(new.place, new.turn), true);
                }
                let away = from_physics(body.center_of_mass()) - middle;
                let (velocity, spin) = (from_physics(body.linvel()), from_physics(body.angvel()));
                body.set_linvel(to_physics(velocity + (stops * share).cross(away)), true);
                body.set_angvel(to_physics(spin + stops * share), true);
            }
        }
    }

    /// Wheels that roll over them take hold of what is below, and pull it along a little.
    /// By how much each of them has to rise for that, in metres.
    pub fn roll_over(&self, around: &mut Surroundings, treads: &[Tread; 4]) -> [f32; 4] {
        treads.map(|tread| {
            let mut most = 0.0_f32;
            for (piece, &([from, to], thick)) in self.rods.iter().enumerate() {
                let it = &self.now[piece];
                let ends = [from, to].map(|at| it.place + it.turn * at);
                let Some((lift, at)) = tread.lift(ends, thick) else { continue };
                most = most.max(lift);
                let Some(body) = around.world.bodies.get_mut(self.bodies[piece]) else { continue };
                let way = tread.velocity.with_y(0.0);
                let fast = way.length();
                let velocity = from_physics(body.velocity_at_point(to_physics(at)));
                let lacks = DRAGS * fast - velocity.dot(way.normalize_or_zero());
                // Down onto the road, and along with the wheel.
                let pull = way.normalize_or_zero() * (0.25 * lacks.max(0.0)) - Vec3::Y * 0.3;
                body.apply_impulse_at_point(to_physics(pull * body.mass()), to_physics(at), true);
            }
            most
        })
    }

    /// Nothing gets through a wall or the ground, however hard a car presses it against
    /// that: for the physics, both are only as thick as a sheet of paper.
    fn stay_outside(&mut self, around: &mut Surroundings) {
        let middle = |piece: usize, it: &Joint| {
            let ([from, to], _) = self.rods[piece];
            it.place + it.turn * (0.5 * (from + to))
        };
        let mut middles: [Vec3; PIECES] = std::array::from_fn(|piece| middle(piece, &self.now[piece]));
        for (piece, before) in INWARDS {
            let handle = self.bodies[piece];
            let Some(body) = around.world.bodies.get(handle) else { continue };
            let (thick, (place, turn)) = (self.rods[piece].1, from_pose(body.position()));
            let (old, own) = (middles[piece], middle(piece, &Joint { turn, place }));
            if !own.is_finite() {
                continue;
            }
            // No wall between what hangs together, nor between where the chest is and was.
            let from = before.map_or(old, |it| middles[it]);
            let wall = crossed(around, from, own, &[kind::HOUSES]);
            let back = wall.map(|(at, normal)| (at + normal * thick - own, normal));
            let back = back.map(|(by, normal)| (if before.is_some() { by.clamp_length_max(0.16) } else { by }, normal));
            // Only down is the wrong way through the ground.
            let ground = || crossed(around, old, own, &[kind::GROUND, kind::ROOF, kind::KERBS]).filter(|_| own.y < old.y);
            let back = back.or_else(|| ground().map(|(at, normal)| (at + normal * thick - own, normal)));
            middles[piece] = own;
            let (Some((by, normal)), Some(body)) = (back, around.world.bodies.get_mut(handle)) else { continue };
            middles[piece] += by;
            let velocity = from_physics(body.linvel());
            body.set_translation(to_physics(place + by), true);
            body.set_linvel(to_physics(velocity - normal * velocity.dot(normal).min(0.0)), true);
        }
    }

    /// What has hit a wall or the ground does not come back from there, neither a limb nor all of
    /// them together. The physics would push whatever got a little into it out again as fast as
    /// it can.
    fn deaden(&mut self, around: &mut Surroundings) {
        let world = &mut around.world;
        let mut carried = false;
        for handle in self.bodies {
            let Some(body) = world.bodies.get(handle) else { continue };
            let Some(&own) = body.colliders().first() else { continue };
            let old = from_physics(body.linvel());
            let mut velocity = old;
            for pair in world.contact_pairs_with(own) {
                let (other, side) = if pair.collider1 == own { (pair.collider2, -1.0) } else { (pair.collider1, 1.0) };
                let mut touches = pair.solver_manifolds().iter().filter(|it| it.points.iter().any(|it| it.data.impulse > 0.0)).peekable();
                let fixed = |it: &Collider| it.parent().and_then(|it| world.bodies.get(it)).is_none_or(RigidBody::is_fixed);
                if !world.colliders.get(other).is_some_and(fixed) {
                    // A car takes them along wherever it likes.
                    carried |= touches.peek().is_some();
                    continue;
                }
                for it in touches {
                    let away = (from_physics(it.data.normal) * side).normalize_or_zero();
                    velocity -= away * (velocity.dot(away) - BOUNCES).max(0.0);
                    if self.goes.dot(away) < -AGAINST.0 {
                        self.against.retain(|it| it.0.dot(away) < 0.9);
                        self.against.push((away, AGAINST.1));
                    }
                }
            }
            if velocity != old && let Some(body) = world.bodies.get_mut(handle) {
                body.set_linvel(to_physics(velocity), true);
            }
        }
        if carried {
            self.against.clear();
        }
        let whole = |world: &PhysicsWorld| {
            let moving = self.bodies.iter().filter_map(|it| world.bodies.get(*it)).map(|it| (from_physics(it.linvel()) * it.mass(), it.mass()));
            let (push, mass) = moving.fold((Vec3::ZERO, 0.0), |sum, it| (sum.0 + it.0, sum.1 + it.1));
            push / f32::max(mass, 1.0)
        };
        for &(away, _) in &self.against {
            let back = whole(world).dot(away) - BOUNCES;
            for handle in self.bodies.iter().filter(|_| back > 0.0) {
                if let Some(body) = world.bodies.get_mut(*handle) {
                    body.set_linvel(body.linvel() - to_physics(away * back), true);
                }
            }
        }
        self.goes = whole(world);
        self.against.iter_mut().for_each(|it| it.1 -= STEP);
        self.against.retain(|it| it.1 > 0.0);
    }

    /// After the world has moved on.
    pub fn feel(&mut self, around: &mut Surroundings) -> Option<Thud> {
        self.deaden(around);
        self.stop(around);
        self.stay_outside(around);
        self.before = self.now;
        self.time += STEP;
        self.quiet += STEP;
        let mut fastest = 0.0_f32;
        for (piece, &handle) in self.bodies.iter().enumerate() {
            let Some(body) = around.world.bodies.get_mut(handle) else { continue };
            let (velocity, spin) = (from_physics(body.linvel()), from_physics(body.angvel()));
            if velocity.length() > FASTEST || spin.length() > SPINS {
                body.set_linvel(to_physics(velocity.clamp_length_max(FASTEST)), true);
                body.set_angvel(to_physics(spin.clamp_length_max(SPINS)), true);
            }
            let (place, turn) = from_pose(body.position());
            if place.is_finite() && turn.is_finite() {
                self.now[piece] = Joint { turn, place };
            }
            if piece <= SKULL {
                fastest = fastest.max(velocity.length());
            }
        }
        self.still = if fastest < RESTS { self.still + STEP } else { 0.0 };
        self.calm = if fastest < CALMS { self.calm + STEP } else { 0.0 };
        let hips = self.now[PELVIS].place;
        self.stays = if hips.distance(self.stays.0) < STAYS.0 { (self.stays.0, self.stays.1 + STEP) } else { (hips, 0.0) };
        let velocity = around.world.bodies.get(self.bodies[CHEST]).map_or(Vec3::ZERO, |it| from_physics(it.linvel()));
        let hard = (velocity - self.velocity + Vec3::Y * 9.81 * STEP).length();
        self.velocity = velocity;
        self.hardest = self.hardest.max(hard);
        if hard > THUD && self.quiet > 0.12 {
            self.quiet = 0.0;
            return Some(Thud { at: self.now[CHEST].place, hard });
        }
        None
    }

    /// Seconds since they went limp.
    pub fn time(&self) -> f32 {
        self.time
    }

    /// Whether they lie still, or will not come to rest any more.
    pub fn has_settled(&self) -> bool {
        self.still > 0.35 || self.stays.1 > STAYS.1 || self.time > 14.0
    }

    /// For how many seconds they have been slow enough to pull themselves together, even if they do not lie still yet.
    pub fn calm(&self) -> f32 {
        self.calm
    }

    pub fn speed(&self) -> f32 {
        self.velocity.length()
    }

    /// How fast they fall, in metres a second. Whoever only turns over does not fall.
    pub fn falls(&self) -> f32 {
        let hips = (self.before[PELVIS].place.y - self.now[PELVIS].place.y) / STEP;
        hips.min(-self.velocity.y).max(0.0)
    }

    /// Where their hips are, `share` of the way from the last step to this one.
    pub fn place(&self, share: f32) -> Vec3 {
        self.before[PELVIS].place.lerp(self.now[PELVIS].place, share)
    }

    /// The middles of all pieces.
    #[cfg(test)]
    pub fn middles(&self) -> impl Iterator<Item = Vec3> {
        self.now.iter().zip(&self.rods).map(|(it, ([from, to], _))| it.place + it.turn * (0.5 * (from + to)))
    }

    /// Where all pieces hang on the one before.
    pub fn places(&self) -> impl Iterator<Item = Vec3> {
        self.now.iter().map(|it| it.place)
    }

    pub fn velocity(&self) -> Vec2 {
        vec2(self.velocity.x, self.velocity.z)
    }

    /// How they are bent, as seen from a frame at sea level. A hard blow forces the joints of the
    /// physics further than those of anybody go.
    pub fn posture(&self, bones: &Bones, seen_from: (Vec2, f32), share: f32) -> Posture {
        let mut posture = self.forced(bones, seen_from, share);
        let mut placed = Vec::new();
        let lowest = |placed: &[Joint]| placed[..SWING].iter().map(|it| it.place.y).fold(f32::MAX, f32::min);
        bones.placed(&posture, &mut placed);
        let low = lowest(&placed);
        bones.limits.hold(&mut posture.turns);
        // What is held back does not get into the ground for that.
        bones.placed(&posture, &mut placed);
        posture.hips.y += (low - lowest(&placed)).max(0.0);
        posture
    }

    /// The same as the physics has them.
    fn forced(&self, bones: &Bones, (place, heading): (Vec2, f32), share: f32) -> Posture {
        let back = Quat::from_rotation_y(heading - PI);
        let own: [Joint; PIECES] = std::array::from_fn(|piece| {
            let (a, b) = (&self.before[piece], &self.now[piece]);
            let at = a.place.lerp(b.place, share) - vec3(place.x, 0.0, place.y);
            Joint { turn: (back * a.turn.slerp(b.turn, share)).normalize(), place: back * at }
        });
        let against = |from: usize, to: usize| own[from].turn.inverse() * own[to].turn;
        let mut posture = bones.relaxed();
        posture.hips = own[PELVIS].place - bones.at[HIPS];
        let turns = &mut posture.turns;
        turns[HIPS] = own[PELVIS].turn;
        let spine = Quat::IDENTITY.slerp(against(PELVIS, CHEST), 1.0 / 3.0);
        turns[SPINE..=SPINE2].fill(spine);
        let nape = against(CHEST, SKULL);
        turns[NECK] = Quat::IDENTITY.slerp(nape, 0.45);
        turns[HEAD] = turns[NECK].inverse() * nape;
        for side in 0..2 {
            let (arm, leg) = (SHOULDER[side], THIGH[side]);
            turns[arm + ARM] = against(CHEST, UPPER_ARM[side]);
            turns[arm + FOREARM] = against(UPPER_ARM[side], LOWER_ARM[side]);
            // Hands that nobody moves are half open.
            let palm = vec3(0.0, 0.0, -SIDES[side]);
            turns[arm + HAND] = Quat::from_axis_angle(palm, 0.12);
            turns[arm + FINGERS] = Quat::from_axis_angle(palm, 0.32);
            turns[arm + TIPS] = Quat::from_axis_angle(palm, 0.42);
            turns[leg] = against(PELVIS, UPPER_LEG[side]);
            turns[leg + SHIN] = against(UPPER_LEG[side], LOWER_LEG[side]);
            turns[leg + FOOT] = against(LOWER_LEG[side], SOLE[side]);
        }
        posture
    }

    /// How far a piece is from where it is drawn at most, in metres, and which joint of the physics
    /// has gone beyond what it can.
    pub fn strays(&self, bones: &Bones) -> (f32, String) {
        let mut placed = Vec::new();
        bones.placed(&self.posture(bones, (Vec2::ZERO, PI), 1.0), &mut placed);
        let far = (0..PIECES).map(|piece| self.now[piece].place.distance(placed[bone(piece)].place)).fold(0.0, f32::max);
        let forced = self.forced(bones, (Vec2::ZERO, PI), 1.0).turns;
        let beyond = |it: &usize| bones.limits.beyond(*it, forced[*it]).map_or(0.0, |it| it.into_iter().fold(0.0, f32::max));
        let worst = (0..forced.len()).max_by(|a, b| beyond(a).total_cmp(&beyond(b))).unwrap_or(0);
        (far, format!("{:?} {:.0?}", bones.limits.kind(worst), bones.limits.angles(worst, forced[worst])))
    }

    /// Everything that has to leave the world with them.
    pub fn bodies(&self) -> impl Iterator<Item = RigidBodyHandle> {
        self.bodies.into_iter()
    }

    /// How far any two pieces have come apart that hang together, in metres.
    pub fn torn(&self, bones: &Bones) -> f32 {
        let apart = |from: usize, to: usize, place: Vec3| {
            let there = |piece: usize| {
                let it = &self.now[piece];
                it.place + it.turn * (place - bones.at[bone(piece)])
            };
            there(from).distance(there(to))
        };
        let mut most = apart(CHEST, SKULL, bones.at[NECK].lerp(bones.at[HEAD], 0.45));
        for side in 0..2 {
            let (arm, leg) = (SHOULDER[side], THIGH[side]);
            most = most.max(apart(CHEST, UPPER_ARM[side], bones.at[arm + ARM]));
            most = most.max(apart(UPPER_ARM[side], LOWER_ARM[side], bones.at[arm + FOREARM]));
            most = most.max(apart(PELVIS, UPPER_LEG[side], bones.at[leg]));
            most = most.max(apart(UPPER_LEG[side], LOWER_LEG[side], bones.at[leg + SHIN]));
        }
        most
    }
}

const ANGLES: [JointAxis; 3] = [JointAxis::AngX, JointAxis::AngY, JointAxis::AngZ];

/// Where the way from one place to another goes through a surface of one of these kinds,
/// and which way that faces towards the first place.
fn crossed(around: &Surroundings, from: Vec3, to: Vec3, kinds: &[u128]) -> Option<(Vec3, Vec3)> {
    let way = to - from;
    let far = way.length();
    if far < 1e-4 {
        return None;
    }
    let thin = |_: ColliderHandle, it: &Collider| kinds.contains(&it.user_data);
    let filter = QueryFilter::only_fixed().exclude_sensors().predicate(&thin);
    let ray = Ray::new(to_physics(from), to_physics(way / far));
    let (_, hit) = around.world.cast_ray_and_get_normal(&ray, far, true, filter)?;
    let normal = from_physics(hit.normal);
    let normal = if normal.dot(way) > 0.0 { -normal } else { normal };
    Some((from + way / far * hit.time_of_impact, normal.normalize_or(-way / far)))
}

/// Limbs touch the world and the smooth hulls of cars, but neither each other nor litter,
/// nor the boxes that cars are for everything else.
fn limbs() -> InteractionGroups {
    let not = Group::GROUP_2 | Group::GROUP_3 | Group::GROUP_4;
    InteractionGroups::new(Group::GROUP_4, !not, InteractionTestMode::And)
}

/// Whether somebody has just been hit: by how much it closes in on them, in metres a second.
pub const FALLS: f32 = 2.3;
