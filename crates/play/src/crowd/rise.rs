//! How somebody gets up who has fallen. Whoever lies on their back pulls up their knees,
//! sits up and comes to stand over a squat. Whoever lies on their front pushes the ground
//! away, comes onto all fours and stands up from one knee.
//!
//! A posture is told here by where the hips, the feet and the hands are. Knees and elbows
//! follow from that, so feet and hands stay where they hold on to the ground.

use std::f32::consts::{PI, TAU};

use glam::{Mat3, Quat, Vec2, Vec3, vec2, vec3};
use rapier3d::parry::query::ShapeCastOptions;
use rapier3d::prelude::*;
use studio_assets::people::Joint;
use studio_core::right_of;

use super::bones::*;
use super::gait::{bent, turned_out};
use super::streets::{clear_between, surface};
use crate::land::{Surroundings, is_litter, no_door};
use crate::limits::{arm_turned, leg_turned, within};
use crate::math::{heading_of, smoothing, to_physics, turn_between};

/// Radians a second that a joint of somebody turns on the average who begins to get up.
const TURNS: f32 = 3.6;
/// So high above the ground is the middle of a knee that lies on it, and so high that of anything else
/// at least.
const KNEE: f32 = 0.05;
const LIMB: f32 = 0.03;
/// Whoever lies below something crawls out from there, no further than the last of these, in metres, to the side where it is
/// closest, and so many metres in a second.
const OUT: [f32; 6] = [0.9, 1.2, 1.6, 2.0, 2.5, 3.0];
const CRAWLS: f32 = 1.9;

/// Where a foot or a hand is, how it is turned, and where the knee or the elbow points.
#[derive(Clone, Copy, Debug)]
pub(super) struct End {
    pub at: Vec3,
    pub turn: Quat,
    pub bends: Vec3,
}

/// A posture, in somebody's own frame with the ground at 0.
#[derive(Clone, Copy, Debug)]
pub(super) struct Held {
    pub hips: Vec3,
    pub pelvis: Quat,
    pub chest: Quat,
    pub head: Quat,
    pub feet: [End; 2],
    pub hands: [End; 2],
    /// How far the fingers are closed.
    pub curl: f32,
}

impl End {
    pub fn toward(&self, other: &Self, share: f32) -> Self {
        Self {
            at: self.at.lerp(other.at, share),
            turn: self.turn.slerp(other.turn, share),
            bends: self.bends.lerp(other.bends, share),
        }
    }
}

impl Held {
    /// How somebody holds themselves whose bones are there. Knees and elbows point to where the axis
    /// that they have lets them bend, also those of limbs that are straight.
    pub fn of(bones: &Bones, placed: &[Joint], level: f32) -> Self {
        let down = Vec3::Y * level;
        let end = |root: usize, end: usize, axis: Vec3| {
            let way = (placed[end].place - placed[root].place).normalize_or(Vec3::NEG_Y);
            let bends = way.cross(placed[root].turn * axis).normalize_or(Vec3::Z);
            End { at: placed[end].place - down, turn: placed[end].turn, bends }
        };
        Self {
            hips: placed[HIPS].place - down,
            pelvis: placed[HIPS].turn,
            chest: placed[SPINE2].turn,
            head: placed[HEAD].turn,
            feet: THIGH.map(|it| end(it, it + FOOT, Vec3::X)),
            hands: [0, 1].map(|side| end(SHOULDER[side] + ARM, SHOULDER[side] + HAND, bones.arms[side].hinge)),
            curl: 0.3,
        }
    }

    /// The chest goes along with the hips and the head with the chest: if each of them turned the
    /// short way by itself, they could go round each other.
    pub fn toward(&self, other: &Self, share: f32) -> Self {
        let pelvis = self.pelvis.slerp(other.pelvis, share);
        let on = |from: [Quat; 2], to: [Quat; 2]| (from[0].inverse() * from[1]).slerp(to[0].inverse() * to[1], share);
        let chest = pelvis * on([self.pelvis, self.chest], [other.pelvis, other.chest]);
        Self {
            hips: self.hips.lerp(other.hips, share),
            pelvis,
            chest,
            head: chest * on([self.chest, self.head], [other.chest, other.head]),
            feet: [0, 1].map(|it| self.feet[it].toward(&other.feet[it], share)),
            hands: [0, 1].map(|it| self.hands[it].toward(&other.hands[it], share)),
            curl: self.curl + (other.curl - self.curl) * share,
        }
    }

    /// The bones of hips, back, neck and head for that, with the ground at `level`. Arms and
    /// legs hang from them as they do at rest.
    pub fn trunk(&self, bones: &Bones, level: f32, placed: &mut Vec<Joint>) -> Posture {
        let mut posture = bones.relaxed();
        posture.hips = self.hips + Vec3::Y * level - bones.at[HIPS];
        let turns = &mut posture.turns;
        turns[HIPS] = self.pelvis;
        let spine = Quat::IDENTITY.slerp(self.pelvis.inverse() * self.chest, 1.0 / 3.0);
        let nape = self.chest.inverse() * self.head;
        let neck = Quat::IDENTITY.slerp(nape, 0.45);
        for (bone, turn) in [(SPINE, spine), (SPINE1, spine), (SPINE2, spine), (NECK, neck), (HEAD, neck.inverse() * nape)] {
            turns[bone] = bones.limits.held(bone, turn);
        }
        bones.placed(&posture, placed);
        posture
    }

    /// The bones for that, with the ground at `level`. Knees and elbows point where they are told to
    /// as far as their joints allow that.
    pub fn posture(&self, bones: &Bones, level: f32, placed: &mut Vec<Joint>) -> Posture {
        let mut posture = self.trunk(bones, level, placed);
        // The hips of somebody who squats tip back as far as their thighs ask for it, and the back
        // bends for that.
        for _ in 0..2 {
            let tips = |side: usize| {
                let (bone, turn) = self.leg(bones, side, level, placed, self.feet[side].bends)[0];
                bones.limits.tips(bone, turn)
            };
            let back = tips(0).max(tips(1));
            if back < 1e-3 {
                break;
            }
            posture = Self { pelvis: posture.turns[HIPS] * Quat::from_rotation_x(-back), ..*self }.trunk(bones, level, placed);
        }
        for side in 0..2 {
            self.reach(bones, side, level, placed, &mut posture.turns);
            let palm = vec3(0.0, 0.0, -SIDES[side]);
            posture.turns[SHOULDER[side] + FINGERS] = Quat::from_axis_angle(palm, 0.85 * self.curl);
            posture.turns[SHOULDER[side] + TIPS] = Quat::from_axis_angle(palm, self.curl);
        }
        bones.placed(&posture, placed);
        posture
    }

    /// Bends a leg and an arm of somebody whose trunk is held like `placed`.
    fn reach(&self, bones: &Bones, side: usize, level: f32, placed: &[Joint], turns: &mut [Quat]) {
        let foot = &self.feet[side];
        let leg = foot.at + Vec3::Y * level - placed[THIGH[side]].place;
        let knee = bones.limits.steered(foot.bends, leg, |points| self.leg(bones, side, level, placed, points));
        for (bone, turn) in self.leg(bones, side, level, placed, knee).into_iter().chain(self.grips(bones, side, level, placed)) {
            turns[bone] = bones.limits.held(bone, turn);
        }
    }

    /// The same for an arm alone.
    pub fn grips(&self, bones: &Bones, side: usize, level: f32, placed: &[Joint]) -> [(usize, Quat); 3] {
        let hand = &self.hands[side];
        let arm = hand.at + Vec3::Y * level - placed[SHOULDER[side] + ARM].place;
        let elbow = bones.limits.steered(hand.bends, arm, |points| self.arm(bones, side, level, placed, points));
        self.arm(bones, side, level, placed, elbow).map(|(bone, turn)| (bone, bones.limits.held(bone, turn)))
    }

    /// Where the left and the right foot are, and then both hands.
    fn ends(&self) -> [End; 4] {
        [self.feet[0], self.feet[1], self.hands[0], self.hands[1]]
    }

    /// How thigh, shin and foot are turned if the knee points there.
    fn leg(&self, bones: &Bones, side: usize, level: f32, placed: &[Joint], points: Vec3) -> [(usize, Quat); 3] {
        let [thigh, shin, ankle] = [0, SHIN, FOOT].map(|it| THIGH[side] + it);
        let foot = &self.feet[side];
        let ahead = points.normalize_or(Vec3::Z);
        let hip = placed[thigh].place;
        let rest = [bones.at[shin] - bones.at[thigh], bones.at[ankle] - bones.at[shin]];
        let turned = |at: Vec3| {
            let (knee, end) = bent(hip, at, [bones.measures.thigh, bones.measures.shin], ahead);
            [(rest[0], knee - hip), (rest[1], end - knee)].map(|(rest, now)| leg_turned(rest, now, end - hip, ahead))
        };
        let ball = (bones.at[ankle + 1] - bones.at[ankle]).with_y(-bones.measures.ankle);
        let (at, sole) = bones.limits.heel(ankle, (foot.at + Vec3::Y * level, foot.turn), ([ball; 2], 0.0), |at, sole| turned(at)[1].inverse() * sole);
        let [upper, lower] = turned(at);
        [(thigh, placed[HIPS].turn.inverse() * upper), (shin, upper.inverse() * lower), (ankle, lower.inverse() * sole)]
    }

    /// How upper arm, forearm and hand are turned if the elbow points there.
    fn arm(&self, bones: &Bones, side: usize, level: f32, placed: &[Joint], points: Vec3) -> [(usize, Quat); 3] {
        let first = SHOULDER[side];
        let [arm, fore, wrist] = [ARM, FOREARM, HAND].map(|it| bones.at[first + it]);
        let rest_lower = (wrist - fore).normalize();
        let hand = &self.hands[side];
        let out = points.normalize_or(Vec3::NEG_Z);
        let shoulder = placed[first + ARM].place;
        let (elbow, end) = bent(shoulder, hand.at + Vec3::Y * level, [arm.distance(fore), fore.distance(wrist)], out);
        let hanging = &bones.arms[side];
        let [turned, folded] = arm_turned([fore - arm, wrist - fore], (hanging.hinge, hanging.straight), [elbow - shoulder, end - elbow], out);
        // The forearm takes on most of how the hand is turned around it.
        let wants = (turned * folded).inverse() * hand.turn;
        let twist = 2.0 * wants.xyz().dot(rest_lower).atan2(wants.w);
        let twist = within(turn_between(0.0, twist), 1.7);
        let roll = Quat::from_axis_angle(rest_lower, 0.75 * twist);
        let fore_turn = folded * roll;
        // No wrist bends further than this.
        let left = (turned * fore_turn).inverse() * hand.turn;
        let (axis, angle) = left.normalize().to_axis_angle();
        let angle = turn_between(0.0, angle);
        [
            (first + ARM, placed[SPINE2].turn.inverse() * turned),
            (first + FOREARM, fore_turn),
            (first + HAND, Quat::from_axis_angle(axis, within(angle, 1.35))),
        ]
    }
}

/// A foot that stands flat or, with its toes on the ground, is raised by so many degrees.
pub(super) fn foot(bones: &Bones, side: usize, raised: f32) -> Quat {
    let level = Quat::from_rotation_y(SIDES[side] * 0.12);
    level * Quat::from_rotation_x(raised.to_radians()) * turned_out(bones, side).inverse()
}

/// A hand flat on the ground whose fingers point there.
fn flat(bones: &Bones, side: usize, points: Vec3) -> Quat {
    hand_to(bones, side, points.with_y(0.0).normalize_or(Vec3::Z), Vec3::NEG_Y)
}

/// A hand whose fingers point there, and whose palm faces that way.
pub(super) fn hand_to(bones: &Bones, side: usize, points: Vec3, faces: Vec3) -> Quat {
    let first = SHOULDER[side];
    let fingers = (bones.at[first + FINGERS] - bones.at[first + HAND]).normalize();
    // The palms of hanging hands face the thighs.
    let palm = vec3(-SIDES[side], 0.0, 0.0);
    let palm = (palm - fingers * palm.dot(fingers)).normalize();
    let faces = (faces - points * faces.dot(points)).normalize_or(Vec3::NEG_Y);
    let basis = |along: Vec3, palm: Vec3| Mat3::from_cols(along, palm, along.cross(palm));
    Quat::from_mat3(&(basis(points, faces) * basis(fingers, palm).transpose()))
}

/// Nods forwards by so many degrees.
pub(super) fn nod(degrees: f32) -> Quat {
    Quat::from_rotation_x(degrees.to_radians())
}

/// Where somebody comes to stand who lies there, and how they lie as seen from that place.
pub(super) struct Upwards {
    pub place: Vec2,
    pub heading: f32,
    pub level: f32,
    pub on_the_back: bool,
    pub lies: Vec<Joint>,
}

impl Upwards {
    /// For somebody of that size whose bones are at `lies` in a frame that stands at a place and
    /// faces a heading, with the ground at `level`. Whatever has one of the bodies of `but` is not in
    /// their way. None if there is no room for them.
    pub fn from(around: &Surroundings, lies: &[Joint], (old, faces): (Vec2, f32), level: f32, size: f32, but: &[RigidBodyHandle]) -> Option<Self> {
        let (on_the_back, facing) = Self::faces(lies, faces);
        let ahead = facing * size * if on_the_back { 0.47 } else { 0.16 };
        // On the same side of every wall.
        let low = vec3(old.x, level + 0.45, old.y);
        let clear = |to: &Vec2| {
            let far = to.length();
            let way = to.normalize_or(facing);
            fits(around, old + *to, level + 0.15, but) && goes(around, low, way, far, but) > far - 0.05
        };
        let aside = right_of(facing) * 0.45;
        let place = [ahead, Vec2::ZERO, 1.6 * ahead, aside, -aside, -ahead, 2.0 * aside, -2.0 * aside].into_iter().find(clear)? + old;
        Some(Self::at(around, lies, (old, faces), (place, facing), (level, on_the_back)))
    }

    /// The same for somebody on whom something is that does not go away: at the closest place around where they fit in,
    /// and to which no wall is in the way.
    pub fn out_from(around: &Surroundings, lies: &[Joint], (old, faces): (Vec2, f32), level: f32) -> Option<Self> {
        const WAYS: usize = 16;
        let (on_the_back, facing) = Self::faces(lies, faces);
        let low = vec3(old.x, level + 0.45, old.y);
        let clear = |place: &Vec2| {
            let even = surface(around, vec3(place.x, level + 0.8, place.y)).is_some_and(|it| (it - level).abs() < 0.4);
            even && fits(around, *place, level + 0.15, &[]) && clear_between(around, low, vec3(place.x, level + 0.45, place.y))
        };
        let around_there = OUT.iter().flat_map(|far| (0..WAYS).map(move |way| old + Vec2::from_angle(TAU * way as f32 / WAYS as f32) * *far));
        let place = std::iter::once(old).chain(around_there).find(clear)?;
        Some(Self::at(around, lies, (old, faces), (place, facing), (level, on_the_back)))
    }

    /// Whether they lie on their back, and which way they will face who lie like that in a frame that faces a heading.
    fn faces(lies: &[Joint], faces: f32) -> (bool, Vec2) {
        let turn = Quat::from_rotation_y(PI - faces);
        let (up, front) = (turn * lies[HIPS].turn * Vec3::Y, turn * lies[HIPS].turn * Vec3::Z);
        let on_the_back = front.y > -0.1;
        // Whoever sits up looks towards their feet, and whoever kneels to where their head was.
        let along = turn * (lies[HEAD].place - lies[HIPS].place);
        let along = vec2(along.x, along.z);
        let facing = if along.length() > 0.2 {
            along.normalize() * if on_the_back { -1.0 } else { 1.0 }
        } else if up.y > 0.0 {
            vec2(front.x, front.z).normalize_or(Vec2::Y)
        } else {
            vec2(-front.x, -front.z).normalize_or(Vec2::Y)
        };
        (on_the_back, facing)
    }

    /// They will stand at that place and face that way.
    fn at(around: &Surroundings, lies: &[Joint], (old, faces): (Vec2, f32), (place, facing): (Vec2, Vec2), (level, on_the_back): (f32, bool)) -> Self {
        let turn = Quat::from_rotation_y(PI - faces);
        let heading = heading_of(vec3(facing.x, 0.0, facing.y));
        let level = surface(around, vec3(place.x, level + 0.8, place.y)).unwrap_or(level);
        // The same bones as seen from where they will stand.
        let from = Joint { turn, place: vec3(old.x, 0.0, old.y) };
        let back = Quat::from_rotation_y(heading - PI);
        let into = Joint { turn: back, place: back * -vec3(place.x, 0.0, place.y) };
        let lies = lies.iter().map(|it| into.after(from.after(*it))).collect();
        Self { place, heading, level, on_the_back, lies }
    }
}

/// Whether somebody fits in at a place, and how far they get from one at the height of their hips, up to `reach`, if neither
/// litter nor whatever has one of these bodies is in their way.
fn fits(around: &Surroundings, place: Vec2, level: f32, but: &[RigidBodyHandle]) -> bool {
    let counts = |_: ColliderHandle, it: &Collider| !is_litter(it) && it.parent().is_none_or(|it| !but.contains(&it));
    let queries = around.world.query_pipeline_with_filter(QueryFilter::default().exclude_sensors().predicate(&counts));
    let middle = Pose::from_translation(to_physics(vec3(place.x, level + 1.0, place.y)));
    queries.intersect_shape(middle, &Capsule::new_y(0.45, 0.30)).next().is_none()
}

pub(super) fn goes(around: &Surroundings, from: Vec3, way: Vec2, reach: f32, but: &[RigidBodyHandle]) -> f32 {
    let counts = |handle: ColliderHandle, it: &Collider| no_door(handle, it) && !is_litter(it) && it.parent().is_none_or(|it| !but.contains(&it));
    let queries = around.world.query_pipeline_with_filter(QueryFilter::default().exclude_sensors().predicate(&counts));
    let options = ShapeCastOptions { max_time_of_impact: reach, stop_at_penetration: false, ..ShapeCastOptions::default() };
    let start = Pose::from_translation(to_physics(from));
    queries.cast_shape(&start, to_physics(vec3(way.x, 0.0, way.y)), &Ball::new(0.23), options).map_or(reach, |(_, hit)| hit.time_of_impact)
}

/// How somebody holds themselves, evened out twice, so that nothing begins or ends with a jerk.
#[derive(Clone, Copy, Debug)]
pub(super) struct Even([Held; 2]);

impl Even {
    pub fn new(held: Held) -> Self {
        Self([held; 2])
    }

    /// Goes on to that by `seconds`, and is half there twice after `lag` of them.
    pub fn go_on(&mut self, goal: &Held, lag: f32, seconds: f32) -> &Held {
        let share = smoothing(seconds, lag);
        self.0[0] = self.0[0].toward(goal, share);
        self.0[1] = self.0[1].toward(&self.0[0], share);
        &self.0[1]
    }
}

/// Somebody on their way up.
pub struct Rise {
    bones: Bones,
    /// What they pass through, and when, in seconds from the beginning.
    keys: Vec<(f32, Held)>,
    /// How they are bent as they lie there and at the first of those. Nothing of them holds on to the
    /// ground until then, so every joint goes there by itself.
    lies: [Posture; 2],
    time: f32,
    /// How they are bent, evened out twice joint by joint, so that nothing begins or ends with a jerk
    /// and no joint ever goes further than it can.
    shown: [Posture; 2],
    /// The same for where their feet and hands are, which stay there while they hold on to the ground.
    ends: [[End; 4]; 2],
    /// Where their elbows pointed last, and how much of that is there to keep an arm above the ground.
    elbows: [(Vec3, f32); 2],
}

impl Rise {
    /// From how somebody lies to how they stand, whose bones are there as seen from where they will
    /// stand, with the ground at `level`. `slow` stretches it.
    pub fn new(bones: &Bones, [lies, stands]: [&[Joint]; 2], level: f32, on_the_back: bool, slow: f32) -> Self {
        let stands = Held::of(bones, stands, level);
        let between = if on_the_back { from_the_back(bones, &stands) } else { from_the_front(bones, &stands) };
        let crawls = (lies[HIPS].place - between[0].1.hips).with_y(0.0).length() / CRAWLS;
        let mut posture = bones.bent(lies);
        posture.hips.y -= level;
        let lies = [posture, between[0].1.posture(bones, 0.0, &mut Vec::new())];
        // Whoever lies there twisted, or with an arm above their head, takes longer to begin, and so does
        // whoever has to get out from under something first.
        let far = lies[0].turns.iter().zip(&lies[1].turns).take(SWING).map(|(a, b)| a.angle_between(*b));
        let first = slow * between[0].0;
        let later = (far.fold(0.0, f32::max) / TURNS).max(crawls) - first;
        let later = later.max(0.0);
        let mut keys = vec![(0.0, stands)];
        keys.extend(between.into_iter().map(|(time, held)| (time * slow + later, held)));
        keys.push((keys[keys.len() - 1].0 + 0.42 * slow, stands));
        let mut placed = Vec::new();
        bones.placed(&lies[0], &mut placed);
        let ends = Held::of(bones, &placed, 0.0).ends();
        let elbows = [(ends[2].bends, 0.0), (ends[3].bends, 0.0)];
        Self { bones: bones.clone(), keys, time: 0.0, shown: [lies[0].clone(), lies[0].clone()], lies, ends: [ends; 2], elbows }
    }

    /// How they would be bent by now if nothing of them was slow, and where their feet and hands are.
    fn goal(&self, placed: &mut Vec<Joint>) -> (Posture, [End; 4]) {
        let next = self.keys.iter().position(|it| it.0 > self.time).unwrap_or(self.keys.len() - 1).max(1);
        let ((from, a), (to, b)) = (&self.keys[next - 1], &self.keys[next]);
        let share = ((self.time - from) / (to - from).max(1e-3)).clamp(0.0, 1.0);
        if next > 1 {
            let held = a.toward(b, share);
            return (held.posture(&self.bones, 0.0, placed), held.ends());
        }
        let posture = self.bones.between(&self.lies[0], &self.lies[1], share);
        self.bones.placed(&posture, placed);
        (posture, Held::of(&self.bones, placed, 0.0).ends())
    }

    /// Moves on by `seconds`, and tells how they are bent then, with the ground at `level`.
    pub fn update(&mut self, seconds: f32, level: f32, placed: &mut Vec<Joint>) -> Posture {
        const LAG: f32 = 0.075;
        /// Seconds in which hands and feet get hold of the ground, and in which arms get out of it.
        const GRASPS: f32 = 0.20;
        const BEGINS: f32 = 0.30;
        /// How much of that an arm gives up in a step at most, and how far its elbow swings around it, in radians.
        const LETS_GO: f32 = 0.10;
        const SWINGS: f32 = 0.12;
        self.time += seconds;
        let (goal, ends) = self.goal(placed);
        let share = smoothing(seconds, LAG);
        self.shown[0] = self.bones.between(&self.shown[0], &goal, share);
        self.shown[1] = self.bones.between(&self.shown[1], &self.shown[0], share);
        for (index, end) in ends.iter().enumerate() {
            self.ends[0][index] = self.ends[0][index].toward(end, share);
            self.ends[1][index] = self.ends[1][index].toward(&self.ends[0][index], share);
        }
        let mut posture = self.shown[1].clone();
        self.bones.placed(&posture, placed);
        // Nothing gets into the ground on the way. For their trunk and their legs all of them is higher
        // then, but an arm goes over the ground by itself.
        let deep = |bone: usize| if THIGH.contains(&(bone - SHIN)) { KNEE - placed[bone].place.y } else { LIMB - placed[bone].place.y };
        let up = (SPINE..=HEAD).chain(THIGH[0]..SWING).map(deep).fold(0.0, f32::max);
        posture.hips.y += up;
        placed.iter_mut().for_each(|it| it.place.y += up);
        let own = Held::of(&self.bones, placed, 0.0);
        // Whoever lies on a hand pulls it out first.
        let begins = (self.time / BEGINS).min(1.0);
        for (side, (last, share)) in self.elbows.iter_mut().enumerate() {
            let [shoulder, elbow, wrist] = [ARM, FOREARM, HAND].map(|it| SHOULDER[side] + it);
            let deep = LIMB - placed[elbow].place.y.min(placed[wrist].place.y);
            let wanted = begins * (deep / LIMB).clamp(0.0, 1.0);
            *share += (wanted - *share).clamp(-LETS_GO, LETS_GO);
            let mut hands = own.hands;
            let hand = &mut hands[side];
            if *share > 0.0 {
                hand.at.y = hand.at.y.max(LIMB);
                let long = [elbow, wrist].map(|it| self.bones.at[it].distance(self.bones.at[it - 1]));
                let goal = over(placed[shoulder].place, hand.at, long, hand.bends, *last);
                hand.bends = swung(hand.at - placed[shoulder].place, [*last, goal], SWINGS);
            }
            *last = hand.bends;
            for (bone, turn) in (Held { hands, ..own }).grips(&self.bones, side, 0.0, placed).into_iter().filter(|_| *share > 0.0) {
                posture.turns[bone] = self.bones.limits.between(bone, [posture.turns[bone], turn], *share);
            }
        }
        self.bones.placed(&posture, placed);
        let holds = ((self.time - self.keys[1].0) / GRASPS).clamp(0.0, 1.0);
        if holds > 0.0 {
            // Knees and elbows stay on the side on which they are.
            let own = Held::of(&self.bones, placed, 0.0);
            let there = |end: &End, index: usize| End { bends: end.bends, ..end.toward(&self.ends[1][index], holds) };
            let held = Held { feet: [0, 1].map(|it| there(&own.feet[it], it)), hands: [0, 1].map(|it| there(&own.hands[it], 2 + it)), ..own };
            (0..2).for_each(|side| held.reach(&self.bones, side, 0.0, placed, &mut posture.turns));
        }
        posture.hips.y += level;
        self.bones.placed(&posture, placed);
        posture
    }

    pub fn is_done(&self) -> bool {
        self.keys.last().is_none_or(|it| self.time > it.0 + 0.30)
    }

    /// Whether they are so far up that they could walk on from there.
    pub fn is_up(&self) -> bool {
        self.keys.last().is_none_or(|it| self.time > it.0)
    }
}

/// Where an elbow points that goes from the one side of an arm to the other, no further than `most` around
/// it at once. It swings over the arm, for below it is the ground.
fn swung(arm: Vec3, [from, to]: [Vec3; 2], most: f32) -> Vec3 {
    let way = arm.normalize_or(Vec3::NEG_Y);
    let up = Vec3::Y - way * way.y;
    if up.length() < 0.05 {
        return to;
    }
    let (up, aside) = (up.normalize(), way.cross(up).normalize());
    let [from, to] = [from, to].map(|it| it.dot(aside).atan2(it.dot(up)));
    let now = from + (to - from).clamp(-most, most);
    up * now.cos() + aside * now.sin()
}

/// Where an elbow points that would point there, so that it stays above the ground: around the arm, which
/// goes from the shoulder to the hand and whose parts are so long, on the side where it was `last`.
fn over(shoulder: Vec3, hand: Vec3, [upper, lower]: [f32; 2], points: Vec3, last: Vec3) -> Vec3 {
    let way = (hand - shoulder).normalize_or(Vec3::NEG_Y);
    let far = shoulder.distance(hand).clamp((upper - lower).abs() + 0.02, 0.9995 * (upper + lower));
    let along = (upper * upper - lower * lower + far * far) / (2.0 * far);
    let least = (LIMB - shoulder.y - way.y * along) / (upper * upper - along * along).max(1e-6).sqrt();
    let (points, up) = ((points - way * points.dot(way)).normalize_or(Vec3::Y), Vec3::Y - way * way.y);
    let rises = up.length();
    if points.y >= least || rises < 0.05 {
        return points;
    }
    let (up, around) = (up / rises, (least / rises).clamp(-1.0, 1.0).acos());
    let there = |around: f32| up * around.cos() + way.cross(up) * around.sin();
    let (one, other) = (there(around), there(-around));
    if one.dot(last) > other.dot(last) { one } else { other }
}

/// Knees up, up on the seat, over the feet, and up from there.
fn from_the_back(bones: &Bones, stands: &Held) -> Vec<(f32, Held)> {
    let size = bones.measures.scale;
    let at = |x: f32, y: f32, z: f32| vec3(x, y, z) * size;
    let feet = [0, 1].map(|side| {
        let own = stands.feet[side].at;
        End { at: own, turn: foot(bones, side, 0.0), bends: vec3(0.22 * SIDES[side], 0.55, 0.8) }
    });
    let hands = |x: f32, y: f32, z: f32, bends: Vec3, on_the_ground: bool| {
        [0, 1].map(|side| {
            let left = SIDES[side];
            let turn = if on_the_ground { flat(bones, side, vec3(0.5 * left, 0.0, 0.4)) } else { nod(-38.0) };
            End { at: at(x * left, y, z), turn, bends: vec3(bends.x * left, bends.y, bends.z) }
        })
    };
    let held = |hips: Vec3, [pelvis, chest, head]: [f32; 3], hands: [End; 2], curl: f32| Held {
        hips,
        pelvis: nod(pelvis),
        chest: nod(chest),
        head: nod(head),
        feet,
        hands,
        curl,
    };
    vec![
        (0.50, held(at(0.0, 0.125, -0.47), [-84.0, -70.0, -44.0], hands(0.31, 0.05, -0.50, vec3(1.0, -0.2, -0.3), true), 0.1)),
        (0.98, held(at(0.0, 0.130, -0.40), [-38.0, -4.0, 2.0], hands(0.31, 0.05, -0.60, vec3(0.3, 0.0, -1.0), true), 0.1)),
        (1.42, held(at(0.0, 0.340, -0.25), [24.0, 52.0, 20.0], hands(0.19, 0.42, 0.24, vec3(0.8, -0.3, -0.6), false), 0.4)),
        (1.80, held(at(0.0, 0.660, -0.13), [22.0, 40.0, 16.0], hands(0.19, 0.62, 0.16, vec3(0.8, 0.0, -0.8), false), 0.4)),
    ]
}

/// Up on the hands, onto all fours, one foot ahead, and up from there.
fn from_the_front(bones: &Bones, stands: &Held) -> Vec<(f32, Held)> {
    let size = bones.measures.scale;
    let ankle = bones.measures.ankle;
    let at = |x: f32, y: f32, z: f32| vec3(x, y, z) * size;
    let toes = |side: usize, z: f32, raised: f32| End {
        at: vec3(0.11 * SIDES[side] * size, ankle + 0.035 * size, z * size),
        turn: foot(bones, side, raised),
        bends: vec3(0.0, -0.75, 0.66),
    };
    let stood = |side: usize, bends: Vec3| End { at: stands.feet[side].at, turn: foot(bones, side, 0.0), bends };
    let ground = |x: f32, z: f32| {
        [0, 1].map(|side| {
            let left = SIDES[side];
            End { at: at(x * left, 0.05, z), turn: flat(bones, side, vec3(-0.15 * left, 0.0, 1.0)), bends: vec3(0.7 * left, 0.5, -0.6) }
        })
    };
    let free = |side: usize, x: f32, y: f32, z: f32| {
        let left = SIDES[side];
        End { at: at(x * left, y, z), turn: nod(-35.0), bends: vec3(0.7 * left, 0.0, -0.8) }
    };
    let held = |hips: Vec3, [pelvis, chest, head]: [f32; 3], feet: [End; 2], hands: [End; 2], curl: f32| Held {
        hips,
        pelvis: nod(pelvis),
        chest: nod(chest),
        head: nod(head),
        feet,
        hands,
        curl,
    };
    let ahead = vec3(0.12, 0.35, 0.9);
    vec![
        (0.45, held(at(0.0, 0.135, -0.16), [88.0, 74.0, 44.0], [toes(0, -1.00, 68.0), toes(1, -1.00, 68.0)], ground(0.27, 0.27), 0.05)),
        (0.95, held(at(0.0, 0.480, -0.36), [76.0, 68.0, 36.0], [toes(0, -0.80, 62.0), toes(1, -0.80, 62.0)], ground(0.20, 0.14), 0.05)),
        (
            1.45,
            held(
                at(0.02, 0.500, -0.20),
                [20.0, 36.0, 12.0],
                [stood(0, ahead), toes(1, -0.62, 58.0)],
                [free(0, 0.15, 0.56, 0.18), free(1, 0.19, 0.44, 0.04)],
                0.4,
            ),
        ),
        (
            1.88,
            held(
                at(0.01, 0.730, -0.05),
                [15.0, 27.0, 9.0],
                [stood(0, ahead), End { at: vec3(-0.11 * size, ankle + 0.09 * size, -0.20 * size), turn: foot(bones, 1, 26.0), bends: vec3(-0.12, 0.2, 0.95) }],
                [free(0, 0.17, 0.66, 0.14), free(1, 0.25, 0.58, 0.02)],
                0.4,
            ),
        ),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::STEP;

    /// Nothing of whoever begins to get up leaps from how they lie there.
    #[test]
    fn whoever_is_told_by_hands_and_feet_is_bent_as_before() {
        let path = studio_assets::library_folder().join(studio_assets::crowd::FILE);
        let Ok(wardrobe) = studio_assets::crowd::wardrobe(&path) else { return };
        let bones = Bones::new(&wardrobe.looks(1)[0]);
        let mut worst = (0.0_f32, String::new());
        for round in 0..400_u32 {
            let mut lies = bones.limits.some_posture(round, bones.relaxed());
            // The back bends evenly, knees and elbows do so around one axis, and nobody moves the
            // hands and the collar bones of whoever lies there.
            let (back, nape) = (lies.turns[SPINE], lies.turns[NECK]);
            lies.turns[SPINE..=SPINE2].fill(back);
            lies.turns[HEAD] = Quat::IDENTITY.slerp(nape, 0.55 / 0.45);
            for side in 0..2 {
                lies.turns[SHOULDER[side]] = Quat::IDENTITY;
                let (knee, fore) = (THIGH[side] + SHIN, SHOULDER[side] + FOREARM);
                let bends = |bone: usize| bones.limits.angles(bone, lies.turns[bone]).unwrap()[0].to_radians().max(0.02);
                let (shin, folds) = (bends(knee), bends(fore));
                let (hanging, along) = (bones.arms[side], (bones.at[fore + 1] - bones.at[fore]).normalize());
                let rolls = 1.5 * (round as f32 * 0.7 + side as f32).sin();
                lies.turns[knee] = Quat::from_rotation_x(shin);
                lies.turns[fore] = Quat::from_axis_angle(hanging.hinge, folds) * hanging.straight * Quat::from_axis_angle(along, rolls);
                lies.turns[SHOULDER[side] + HAND] = Quat::IDENTITY;
            }
            let (mut placed, mut again) = (Vec::new(), Vec::new());
            bones.placed(&lies, &mut placed);
            Held::of(&bones, &placed, 0.0).posture(&bones, 0.0, &mut again);
            for bone in (ARM..HAND).flat_map(|it| SHOULDER.map(|first| first + it)).chain([0, SHIN, FOOT].into_iter().flat_map(|it| THIGH.map(|first| first + it))) {
                let off = placed[bone].turn.angle_between(again[bone].turn).to_degrees();
                if off > worst.0 {
                    let angles = |turns: &[Quat]| bones.limits.angles(bone, turns[bone]);
                    worst = (off, format!("bone {bone} in round {round}, {:.0?}", angles(&lies.turns)));
                }
            }
        }
        // The hand takes a part of how the forearm is turned.
        assert!(worst.0 < 26.0, "{:.0} degrees: {}", worst.0, worst.1);
    }

    /// Whoever a car has knocked down may lie there with their legs and arms in any way that their
    /// joints allow.
    #[test]
    fn no_knee_leaps_however_somebody_lies() {
        let path = studio_assets::library_folder().join(studio_assets::crowd::FILE);
        let Ok(wardrobe) = studio_assets::crowd::wardrobe(&path) else { return };
        let bones = Bones::new(&wardrobe.looks(1)[0]);
        let mut placed = Vec::new();
        let mut stands = bones.relaxed();
        bones.placed(&stands, &mut placed);
        let stood = placed.clone();
        // Legs, hips and head, and the arms, which are quicker.
        let mut worst = [(0.0_f32, 0, 0, 0.0); 2];
        let mut deepest = (0.0_f32, 0, 0, 0.0);
        for round in 0..200_u32 {
            // The same numbers by chance every time.
            let chance = |index: u32| ((round * 31 + index) as f32 * 12.9898).sin() * 43758.547 % 1.0;
            let on_the_back = round % 2 == 0;
            stands = bones.relaxed();
            stands.hips = vec3(0.0, 0.14 - bones.at[HIPS].y, if on_the_back { -0.45 } else { -0.15 });
            stands.turns[HIPS] = Quat::from_rotation_x(if on_the_back { -1.5 } else { 1.5 });
            for side in 0..2 {
                let of = |index: u32| chance(index + 10 * side as u32);
                stands.turns[THIGH[side]] = Quat::from_rotation_y(2.8 * of(1)) * Quat::from_rotation_x(-0.9 + 0.8 * of(2));
                stands.turns[THIGH[side] + SHIN] = Quat::from_rotation_x(1.2 + 1.1 * of(3));
                stands.turns[SHOULDER[side] + ARM] = Quat::from_rotation_z(1.2 * of(4)) * Quat::from_rotation_x(1.5 * of(5));
                stands.turns[SHOULDER[side] + FOREARM] = Quat::from_rotation_y(-SIDES[side] * (1.1 + of(6)));
            }
            bones.limits.hold(&mut stands.turns);
            bones.placed(&stands, &mut placed);
            // They lie on the ground, not in it.
            stands.hips.y += (0.05 - placed[..SWING].iter().map(|it| it.place.y).fold(f32::MAX, f32::min)).max(0.0);
            bones.placed(&stands, &mut placed);
            let mut rise = Rise::new(&bones, [&placed, &stood], 0.0, on_the_back, 1.0);
            let mut last: Option<Vec<Joint>> = None;
            let mut time = 0.0;
            while !rise.is_done() {
                time += STEP;
                rise.update(STEP, 0.0, &mut placed);
                for (bone, (a, b)) in last.iter().flatten().zip(&placed).enumerate() {
                    let far = a.place.distance(b.place);
                    let worst = &mut worst[usize::from((SHOULDER[0]..THIGH[0]).contains(&bone))];
                    if far > worst.0 {
                        *worst = (far, bone, round, time);
                    }
                    if [THIGH[0] + SHIN, THIGH[1] + SHIN, SHOULDER[0] + FOREARM, SHOULDER[1] + FOREARM].contains(&bone) {
                        deepest = if b.place.y < deepest.0 { (b.place.y, bone, round, time) } else { deepest };
                    }
                }
                last = Some(placed.clone());
            }
        }
        for ((far, bone, round, time), most) in worst.into_iter().zip([0.12, 0.25]) {
            println!("bone {bone} goes {far:.3} m in one step, in round {round} after {time:.2} s");
            assert!(far < most, "bone {bone} leaps {far:.2} m in round {round} after {time:.2} s");
        }
        println!("the lowest knee or elbow, how low, bone, round and seconds: {deepest:.3?}");
        assert!(deepest.0 > -0.03, "a knee or an elbow is below the ground: {deepest:.2?}");
    }
}
