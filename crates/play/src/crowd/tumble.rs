//! The player off his feet. A hard crash throws him off a scooter, and from then on the physics
//! has him as it has anybody in the streets whom a car hits: he flies, slides, lies there for a
//! moment and gets up again. Everybody else who rides one falls in the same way, and is one of
//! those in the streets from then on.

use std::collections::{HashMap, VecDeque};
use std::f32::consts::PI;
use std::sync::Arc;

use glam::{Mat4, Quat, Vec2, Vec3, Vec4, vec2, vec3};
use rapier3d::prelude::*;
use studio_assets::cars::Class;
use studio_assets::people::{Joint, Posture as Pose, Rig};
use studio_core::right_of;

use super::bones::*;
use super::ragdoll::{Ragdoll, Thud};
use super::rise::{Rise, Upwards, goes};
use super::streets::{is_stirred, surface};
use crate::body::{Acted, Body};
use crate::car::Car;
use crate::crash::Motion;
use crate::door::ease;
use crate::land::Surroundings;
use crate::math::{from_physics, heading_of, to_physics};
use crate::person::{DEEP, HEIGHT};
use crate::rolling::Rolling;
use crate::{Controls, Play, STEP, water};

/// Whoever rides a scooter that changes its way by so many metres a second within so many
/// steps of the physics does not stay on it. A hard landing counts half.
const THROWS: f32 = 4.5;
const AT_ONCE: usize = 6;
/// The same for everybody else, who do not hold on as he does. A helmet leaves so much of what
/// that does to them.
const SLIPS: f32 = 2.0;
const HELMET: f32 = 0.7;
/// It lies on its side once its up points no higher than this.
const LIES: f32 = 0.55;
/// Whoever flies over the handlebars goes up by this part of the speed that the scooter has
/// lost, up to so many metres a second, and tips over so many radians a second for each of them.
const LIFTS: (f32, f32) = (0.17, 2.0);
const PITCHES: (f32, f32) = (0.30, 3.6);
/// He falls beside it, not on it: that is where so many metres a second take him.
const ASIDE: f32 = 1.5;
/// He lies still for so many seconds if the player wants to go on, and for so many otherwise. Where he cannot get up he
/// tries it again for so many more.
const RESTS: (f32, f32) = (0.04, 0.2);
const TRIES: f32 = 1.5;
/// He gets up quicker than others do, and so many times as quick if the player wants to go on. It takes him so many seconds
/// to stand as he always does.
const QUICK: f32 = 0.72;
const HURRIES: f32 = 1.3;
const STANDS: f32 = 0.3;
/// Whoever still holds the throttle as he flies does not mean that yet: it counts after so many seconds.
const MEANS: f32 = 0.3;
/// He does not have to lie quite still first: it is enough that he has been slow for so many seconds if the player wants to
/// go on, and for so many otherwise, no higher above the ground than this, in metres.
const CALMS: (f32, f32) = (0.08, 0.3);
const LOW: f32 = 0.45;
/// After so many seconds in deep water he is ashore again.
const FLOATS: f32 = 2.5;
/// Whoever has fallen off a surfboard swims after so many seconds.
const WASHED: f32 = 1.5;
/// Whoever has not come to rest after so many seconds gets up all the same, and after so many if the player does not want
/// to go on. If he does not get up any more, he lies still after the last of them.
const SLIDES: [f32; 3] = [2.5, 3.5, 7.0];
/// Whatever comes so close to him within so many seconds, in metres, and is faster than that, in metres a second, may roll
/// over him. Until then he stays limp. What is above him already has to be faster than the last of them for that.
const ROLLS_OVER: (f32, f32, f32, f32) = (0.85, 0.4, 0.3, 1.2);
/// After so many seconds he gets up in spite of that.
const ENOUGH: f32 = 4.0;
/// A scooter that nobody rides and that lies there he pushes away, if it goes no faster than this. Its up points no higher
/// then.
const LOOSE: f32 = 4.0;
const TILTS: f32 = 0.8;
/// How long that takes at least, in seconds, how fast it goes at most, and how fast it goes up at first if it lies on him,
/// in metres a second.
const PUSHES: f32 = 0.65;
const SHOVES: f32 = 2.6;
const HEAVES: f32 = 0.9;
/// So much room he has from the middle of where he stands, and so much is left beside all that he needs, in metres.
const ELBOWS: f32 = 0.36;
const SPARE: f32 = 0.22;
/// His fall is over once only this share of its speed is left. Deep water catches him from so far above it on, in metres.
const STOPS: f32 = 0.5;
const CATCHES: f32 = 1.5;

/// His own skeleton as the ragdoll knows those of the people in the streets: the same bones in
/// the same order, all of them turned like the world while he stands relaxed.
pub(crate) struct Twin {
    pub(super) bones: Bones,
    /// Which of his own bones each of them is.
    own: Vec<usize>,
    /// His own bones at rest: the one before, how each is turned against that, and how it is
    /// turned in his frame. The last one says which of the others moves it, if any does.
    rest: Vec<(Option<usize>, Quat, Quat, Option<usize>)>,
}

impl Twin {
    /// None for a rig whose bones have other names.
    pub fn of(rig: &Rig) -> Option<Self> {
        const SPINE: [&str; 6] = ["Hips", "Spine", "Spine1", "Spine2", "Neck", "Head"];
        const LIMB: [&str; 6] = ["Shoulder", "Arm", "ForeArm", "Hand", "HandMiddle1", "HandMiddle2"];
        const LEG: [&str; 4] = ["UpLeg", "Leg", "Foot", "ToeBase"];
        let sides = |parts: &[&str]| ["Left", "Right"].iter().flat_map(|side| parts.iter().map(move |it| format!("{side}{it}"))).collect::<Vec<_>>();
        let names: Vec<String> = SPINE.iter().map(|it| it.to_string()).chain(sides(&LIMB)).chain(sides(&LEG)).collect();
        let own: Vec<usize> = names.iter().map(|it| rig.bone(it)).collect::<Option<_>>()?;
        let parents = (0..own.len()).map(|bone| match bone {
            HIPS => None,
            _ if SHOULDER.contains(&bone) => Some(SPINE2),
            _ if THIGH.contains(&bone) => Some(HIPS),
            _ => Some(bone - 1),
        });
        let placed = rig.at_rest();
        let at: Vec<Vec3> = own.iter().map(|&it| placed[it].place).collect();
        let hands = at[SHOULDER[0] + HAND].x.abs();
        let bones = Bones::of(at, parents.collect(), HEIGHT, hands);
        // All fingers bend like the one in the middle.
        let finger = |name: &str| {
            let side = usize::from(name.contains("Right"));
            let ends = |knuckle: char| ["Index", "Ring", "Pinky"].iter().any(|it| name.ends_with(&format!("{it}{knuckle}")));
            if ends('1') { Some(SHOULDER[side] + FINGERS) } else { ends('2').then_some(SHOULDER[side] + TIPS) }
        };
        let rest = (rig.bones.iter().enumerate())
            .map(|(index, bone)| (bone.parent, bone.rest.turn, placed[index].turn, own.iter().position(|it| *it == index).or_else(|| finger(&bone.name))))
            .collect();
        Some(Self { bones, own, rest })
    }

    /// Where the bones are, if his own ones are there.
    pub(super) fn seen(&self, joints: &[Joint]) -> Vec<Joint> {
        let of = |&own: &usize| Joint { turn: (joints[own].turn * self.rest[own].2.inverse()).normalize(), place: joints[own].place };
        self.own.iter().map(of).collect()
    }

    /// How his own bones are bent, if the others are there.
    fn pose(&self, placed: &[Joint]) -> Pose {
        let mut turned: Vec<Quat> = Vec::with_capacity(self.rest.len());
        let mut turns = Vec::with_capacity(self.rest.len());
        for &(parent, own, rest, by) in &self.rest {
            let before = parent.map_or(Quat::IDENTITY, |it| turned[it]);
            let now = by.map_or(before * own, |it| placed[it].turn * rest);
            turns.push((before.inverse() * now).normalize());
            turned.push(now);
        }
        Pose { turns, hips: placed[HIPS].place }
    }
}

/// What throws people off scooters, and what becomes of the player then.
#[derive(Default)]
pub(crate) struct Thrown {
    twin: Option<Arc<Twin>>,
    /// How fast every scooter that somebody rides went before each of the last steps, by its
    /// number, the oldest first.
    went: HashMap<u32, VecDeque<Vec3>>,
    tumble: Option<Tumble>,
    /// He has been thrown off so often.
    pub times: u32,
}

impl Thrown {
    /// His body as the physics has it.
    pub(super) fn limp(&self) -> Option<&Ragdoll> {
        if let Stage::Falls(ragdoll) = &self.tumble.as_ref()?.stage { Some(ragdoll) } else { None }
    }
}

/// The way of the player from a scooter back onto his feet.
struct Tumble {
    twin: Arc<Twin>,
    /// Where his own frame stands, at sea level, which way it faces, and how high the ground is.
    place: Vec2,
    heading: f32,
    level: f32,
    stage: Stage,
    /// The scooter that he was on. He does not touch it until he has got clear of it.
    clear: Option<Clear>,
    /// For how many seconds he has been in deep water.
    floats: f32,
    /// He has fallen off his surfboard, and swims after that.
    washed: bool,
    /// How fast he has fallen since something held him up, in metres a second.
    fell: f32,
    /// What he pushes away from himself as he gets up.
    pushes: Vec<Push>,
    /// For how many seconds he has been off his feet, and whether the player has wanted to go on since then.
    down: f32,
    eager: bool,
}

/// A scooter that lies there and that nobody rides, as seen from above: where its middle is, which way it points, and half of
/// how wide and how long it is.
#[derive(Clone, Copy, Debug)]
struct Fallen {
    body: RigidBodyHandle,
    place: Vec2,
    along: Vec2,
    half: Vec2,
    /// How high its lowest point is.
    low: f32,
}

impl Fallen {
    fn of(car: &Car) -> Option<Self> {
        let ((at, turn), kind) = (car.now, car.kind);
        if kind.class != Class::Scooter || car.ridden || (turn * Vec3::Y).y > TILTS {
            return None;
        }
        let (above, below) = (kind.roof().max(kind.body.y), kind.ride());
        let middle = at + turn * Vec3::Y * (0.5 * (above - below));
        let axes = [turn * Vec3::X * kind.body.x, turn * Vec3::Y * (0.5 * (above + below)), turn * Vec3::Z * kind.body.z];
        let reach = |way: Vec3| axes.iter().map(|it| it.dot(way).abs()).sum::<f32>();
        let ahead = turn * Vec3::Z;
        let along = vec2(ahead.x, ahead.z).normalize_or(Vec2::Y);
        let right = right_of(along);
        let half = vec2(reach(vec3(right.x, 0.0, right.y)), reach(vec3(along.x, 0.0, along.y)));
        Some(Self { body: car.body, place: vec2(middle.x, middle.z), along, half, low: middle.y - reach(Vec3::Y) })
    }

    /// Whether it lies on any of these places, each of them so wide.
    fn is_on(&self, spots: &[(Vec2, f32)]) -> bool {
        let right = right_of(self.along);
        let on = |(at, wide): &(Vec2, f32)| (*at - self.place).dot(right).abs() < self.half.x + wide && (*at - self.place).dot(self.along).abs() < self.half.y + wide;
        spots.iter().any(on)
    }

    /// The shortest way to push it off all of them, to one of its own sides, with nothing behind it that would stop it, and
    /// not over an edge if there is another one.
    fn off(&self, around: &Surroundings, spots: &[(Vec2, f32)], level: f32, loose: &[RigidBodyHandle]) -> Option<Vec2> {
        let right = right_of(self.along);
        let ways = [(self.along, self.half.y, self.half.x), (right, self.half.x, self.half.y)];
        let mut ways: Vec<(Vec2, f32, f32)> = (ways.into_iter())
            .flat_map(|(way, long, wide)| [(way, long, wide), (-way, long, wide)])
            .map(|(way, long, wide)| {
                let before = spots.iter().filter(|(at, room)| (*at - self.place).perp_dot(way).abs() < wide + room);
                let far = before.map(|(at, room)| (*at - self.place).dot(way) + long + room + SPARE).fold(0.0, f32::max);
                (way, far, long)
            })
            .collect();
        ways.sort_by(|a, b| a.1.total_cmp(&b.1));
        let from = vec3(self.place.x, level + 0.5, self.place.y);
        ways.retain(|&(way, far, long)| goes(around, from, way, far + long, loose) > far + long - 0.05);
        let even = |&&(way, far, _): &&(Vec2, f32, f32)| {
            let there = self.place + way * far;
            surface(around, vec3(there.x, level + 0.8, there.y)).is_some_and(|it| (it - level).abs() < 0.6)
        };
        ways.iter().find(even).or(ways.first()).map(|it| it.0 * it.1)
    }
}

/// He pushes something away: which body that is, how far altogether, and for how many seconds he has done it.
struct Push {
    body: RigidBodyHandle,
    by: Vec2,
    heaves: bool,
    time: f32,
    takes: f32,
}

impl Push {
    fn new(body: RigidBodyHandle, by: Vec2, heaves: bool) -> Self {
        Self { body, by, heaves, time: 0.0, takes: PUSHES.max(1.5 * by.length() / SHOVES) }
    }

    /// Right before a step of the physics. Returns whether it still goes on.
    fn goes_on(&mut self, around: &mut Surroundings) -> bool {
        let Some(body) = around.world.bodies.get_mut(self.body).filter(|_| self.time < self.takes) else { return false };
        let went = from_physics(body.linvel());
        // Something else has hit it, and that is stronger than he is.
        if went.with_y(0.0).length() > 2.0 * SHOVES {
            return false;
        }
        // It goes fast at first and gets slower, and has gone all of the way in the end.
        let goes = self.by * ((1.5 - self.time / self.takes) / self.takes);
        let falls = if self.heaves && self.time == 0.0 { HEAVES } else { went.y };
        body.set_linvel(to_physics(vec3(goes.x, falls, goes.y)), true);
        body.set_angvel(to_physics(from_physics(body.angvel()) * 0.9), true);
        self.time += STEP;
        true
    }
}

/// Whether something on wheels is about to roll over whoever lies there. Whatever only goes by is none of his business.
fn is_rolled_over(place: Vec2, level: f32, cars: &[Rolling]) -> bool {
    let (close, soon, comes, goes) = ROLLS_OVER;
    let near = |car: &&Rolling| (car.level - level).abs() < 1.6 && car.place.distance(place) < car.half.length() + close + soon * car.velocity.length();
    cars.iter().filter(near).any(|car| {
        let there = |step: i32| car.after(0.25 * soon * step as f32).out(place, close).is_some();
        let speed = car.velocity.length();
        if there(0) { speed > goes } else { speed > comes && (1..=4).any(there) }
    })
}

enum Stage {
    Falls(Box<Ragdoll>),
    /// For so many seconds so far.
    Lies { posture: Posture, long: f32 },
    Rises { rise: Box<Rise>, posture: Posture },
    /// The player has him back, and so much is left of how he held himself.
    Stands { pose: Pose, left: f32 },
}

/// What somebody rode on who is not clear of it yet, so that both would push each other away.
pub(super) struct Clear {
    body: RigidBodyHandle,
    half: Vec3,
}

impl Clear {
    /// Lets whoever sat on it get past what it is for those who are hit by it.
    pub fn of(around: &mut Surroundings, body: RigidBodyHandle, half: Vec3) -> Self {
        let it = Self { body, half };
        it.touches(around, false);
        it
    }

    fn touches(&self, around: &mut Surroundings, touches: bool) {
        let Some(body) = around.world.bodies.get(self.body) else { return };
        for handle in body.colliders().to_vec() {
            if let Some(it) = around.world.colliders.get_mut(handle)
                && it.collision_groups().memberships == Group::GROUP_5
            {
                it.set_enabled(touches);
            }
        }
    }

    /// Whether they are apart by now. From then on they touch each other again.
    pub fn is_over(&self, around: &mut Surroundings, ragdoll: Option<&Ragdoll>) -> bool {
        const APART: f32 = 0.15;
        let Some(body) = around.world.bodies.get(self.body) else { return true };
        let at = *body.position();
        let inside = |it: Vec3| (from_physics(at.inverse() * to_physics(it)).abs() - self.half).max_element() < APART;
        let over = ragdoll.is_none_or(|it| !it.places().any(inside));
        if over {
            self.touches(around, true);
        }
        over
    }
}

/// How whoever rides something is thrown off it that went at `old` and goes at `new` now, points
/// there, and falls to its left (1) or to its right (-1): how fast he goes, and how fast he turns.
pub(super) fn leaps(old: Vec3, new: Vec3, ahead: Vec3, falls: f32) -> (Vec3, Vec3) {
    let ahead = ahead.with_y(0.0).normalize_or(Vec3::Z);
    let left = Vec3::Y.cross(ahead);
    let lost = (old - new).dot(ahead);
    let up = (LIFTS.0 * lost.abs()).min(LIFTS.1);
    let tips = (PITCHES.0 * lost).clamp(-PITCHES.1, PITCHES.1);
    (old + Vec3::Y * up - left * ASIDE * falls, left * tips)
}

/// How a scooter lets go of whoever rides it: how fast it went and how fast it goes now, how much
/// of that counts, all in metres a second, and whether it lies on its side.
#[derive(Clone, Copy, Debug)]
struct Falls {
    old: Vec3,
    new: Vec3,
    lost: f32,
    lies: bool,
}

impl Falls {
    /// Lets it fall over as well. How fast whoever rode it flies, and how fast they turn.
    fn leaps(&self, car: &mut Car) -> (Vec3, Vec3) {
        let (ahead, falls) = (car.now.1 * Vec3::Z, car.topple());
        if self.lies { (self.new, Vec3::ZERO) } else { leaps(self.old, self.new, ahead, falls) }
    }
}

/// From a frame at sea level into the world.
fn frame(place: Vec2, heading: f32) -> Mat4 {
    Mat4::from_rotation_translation(Quat::from_rotation_y(PI - heading), vec3(place.x, 0.0, place.y))
}

/// Joints of the world as seen from a frame at sea level.
pub(super) fn own(joints: &[Joint], place: Vec2, heading: f32) -> Vec<Joint> {
    let back = Quat::from_rotation_y(heading - PI);
    let into = Joint { turn: back, place: back * -vec3(place.x, 0.0, place.y) };
    joints.iter().map(|it| into.after(*it)).collect()
}

impl Tumble {
    /// Goes limp with his own bones at `joints` in the world.
    fn new(around: &mut Surroundings, twin: Arc<Twin>, joints: &[Joint], heading: f32, (velocity, spin): (Vec3, Vec3)) -> Self {
        let hips = joints[twin.own[HIPS]].place;
        let place = vec2(hips.x, hips.z);
        let placed = own(&twin.seen(joints), place, heading);
        let ragdoll = Ragdoll::new(around, &twin.bones, &placed, (place, heading), vec2(velocity.x, velocity.z));
        ragdoll.toss(around, Vec3::Y * velocity.y, spin);
        let level = surface(around, hips + Vec3::Y * 0.35).unwrap_or(hips.y - 0.9);
        Self { twin, place, heading, level, stage: Stage::Falls(Box::new(ragdoll)), clear: None, floats: 0.0, washed: false, fell: 0.0, pushes: Vec::new(), down: 0.0, eager: false }
    }

    /// Where his hips are, `share` of the way from the last step of the physics to this one.
    fn hips(&self, share: f32) -> Vec3 {
        let at = match &self.stage {
            Stage::Falls(ragdoll) => return ragdoll.place(share),
            Stage::Lies { posture, .. } | Stage::Rises { posture, .. } => posture.hips + self.twin.bones.at[HIPS],
            Stage::Stands { pose, .. } => pose.hips + Vec3::Y * self.level,
        };
        frame(self.place, self.heading).transform_point3(at)
    }

    /// Whether he is not on his feet.
    fn is_down(&self) -> bool {
        !matches!(self.stage, Stage::Stands { .. })
    }

    /// After the physics has moved on. Tells as well how fast he fell, in metres a second, if something has just ended
    /// that.
    fn feel(&mut self, around: &mut Surroundings) -> (Option<Thud>, Option<f32>) {
        let Stage::Falls(ragdoll) = &mut self.stage else { return (None, None) };
        let thud = ragdoll.feel(around);
        let (hips, falls) = (ragdoll.place(1.0), ragdoll.falls());
        if self.clear.as_ref().is_some_and(|it| it.is_over(around, Some(ragdoll))) {
            self.clear = None;
        }
        self.place = vec2(hips.x, hips.z);
        self.level = surface(around, hips + Vec3::Y * 0.35).unwrap_or_else(|| around.land.ground(self.place));
        let deep = |above: f32| water::surface(&around.land, hips, around.time).is_some_and(|it| it - self.level > DEEP && hips.y < it + above);
        self.floats = if deep(0.3) { self.floats + STEP } else { 0.0 };
        if deep(CATCHES) {
            self.fell = 0.0;
            return (thud, None);
        }
        let fell = self.fell.max(falls);
        let over = falls < STOPS * fell;
        self.fell = if over { falls } else { fell };
        (thud, over.then_some(fell))
    }

    /// He lies still from now on. What has to leave the physics.
    fn come_to_rest(&mut self) -> Vec<RigidBodyHandle> {
        let Stage::Falls(ragdoll) = &self.stage else { return Vec::new() };
        let bodies = ragdoll.bodies().collect();
        let posture = ragdoll.posture(&self.twin.bones, (self.place, self.heading), 1.0);
        self.stage = Stage::Lies { posture, long: 0.0 };
        bodies
    }

    /// Something rolls towards him, so that he can be pushed again.
    fn stir(&mut self, around: &mut Surroundings) {
        let Stage::Lies { posture, .. } = &self.stage else { return };
        let mut placed = Vec::new();
        self.twin.bones.placed(posture, &mut placed);
        let mut ragdoll = Ragdoll::new(around, &self.twin.bones, &placed, (self.place, self.heading), Vec2::ZERO);
        ragdoll.slacken();
        self.stage = Stage::Falls(Box::new(ragdoll));
    }

    /// How he is drawn, whose own frame is `standing` while he is on his feet.
    fn drawn(&self, body: &Body, standing: Mat4, share: f32) -> (Mat4, Vec<[Vec4; 2]>) {
        let bones = &self.twin.bones;
        let falls;
        let posture = match &self.stage {
            Stage::Falls(ragdoll) => {
                falls = ragdoll.posture(bones, (self.place, self.heading), share);
                &falls
            }
            Stage::Lies { posture, .. } | Stage::Rises { posture, .. } => posture,
            Stage::Stands { pose, left } => {
                let Acted { now, bones } = body.acts(pose.clone(), standing, standing, ease(0.0, 1.0, *left));
                return (now, bones);
            }
        };
        let mut placed = Vec::new();
        bones.placed(posture, &mut placed);
        let Acted { now, bones } = body.acts(self.twin.pose(&placed), frame(self.place, self.heading), standing, 1.0);
        (now, bones)
    }
}

impl Play {
    /// Lets the physics have somebody with these bones if he is thrown off.
    pub(crate) fn can_fall(&mut self, rig: &Rig) {
        self.thrown.twin = Twin::of(rig).map(Arc::new);
    }

    /// Whether the player has been thrown off and is not on his feet again.
    pub fn is_down(&self) -> bool {
        self.thrown.tumble.as_ref().is_some_and(Tumble::is_down)
    }

    /// What he rides goes at another speed all of a sudden, and he with it. For trying things out.
    pub(crate) fn forget_speed(&mut self) {
        self.thrown.went.clear();
    }

    /// How often that has happened.
    pub fn throws(&self) -> u32 {
        self.thrown.times
    }

    /// Where the camera looks while he is down.
    pub(crate) fn falls_at(&self, share: f32) -> Option<Vec3> {
        self.thrown.tumble.as_ref().filter(|it| it.is_down()).map(|it| it.hips(share))
    }

    /// How he is drawn until he moves on by himself, whose own frame is `standing`.
    pub(crate) fn tumbles_as(&self, standing: Mat4, share: f32) -> Option<(Mat4, Vec<[Vec4; 2]>)> {
        Some(self.thrown.tumble.as_ref()?.drawn(self.body.as_ref()?, standing, share))
    }

    /// Right before the physics moves on.
    pub(crate) fn tense(&mut self) {
        if !self.is_down() {
            return;
        }
        let stirred = self.is_stirred();
        let Some(tumble) = &mut self.thrown.tumble else { return };
        tumble.pushes.retain_mut(|it| it.goes_on(&mut self.around));
        tumble.down += STEP;
        if stirred && matches!(tumble.stage, Stage::Lies { .. }) {
            tumble.stir(&mut self.around);
        }
        if let Stage::Falls(ragdoll) = &mut tumble.stage {
            ragdoll.pull(&mut self.around);
        }
    }

    /// Whether something on wheels is going to push him around as he lies there, so that the physics has to have him.
    fn is_stirred(&self) -> bool {
        let Some(tumble) = &self.thrown.tumble else { return false };
        let mut cars = self.rolling();
        if self.is_over() {
            return is_stirred(tumble.place, tumble.level, &cars);
        }
        // What he can push away by himself does not keep him down.
        let light: Vec<u32> = self.cars.iter().filter(|it| Fallen::of(it).is_some()).map(|it| it.key).collect();
        cars.retain(|it| !light.contains(&it.key) || it.velocity.length() > LOOSE);
        tumble.down < ENOUGH && is_rolled_over(tumble.place, tumble.level, &cars)
    }

    /// After the physics has moved on: he is wherever his body is.
    pub(crate) fn tumble(&mut self) -> Option<Thud> {
        let tumble = self.thrown.tumble.as_mut().filter(|it| it.is_down())?;
        let (thud, fell) = tumble.feel(&mut self.around);
        if let Stage::Falls(ragdoll) = &tumble.stage {
            let (hips, velocity) = (ragdoll.place(1.0), ragdoll.velocity());
            self.person.before = (self.person.feet, self.person.facing);
            self.person.feet = vec3(hips.x, tumble.level.max(hips.y - 1.0), hips.z);
            self.person.facing = tumble.heading;
            self.person.velocity = vec3(velocity.x, 0.0, velocity.y);
        }
        if let Some(speed) = fell {
            self.is_stopped(speed);
        }
        thud
    }

    /// Right before a step of the physics: how fast all scooters go that somebody rides, which
    /// move like `before`.
    pub(crate) fn remember(&mut self, before: &[Motion]) {
        let rides = |it: &Car| it.ridden && it.kind.class == Class::Scooter;
        self.thrown.went.retain(|key, _| self.cars.iter().any(|it| it.key == *key && rides(it)));
        for (car, moves) in self.cars.iter().zip(before).filter(|it| rides(it.0)) {
            let went = self.thrown.went.entry(car.key).or_default();
            went.push_back(moves.velocity);
            if went.len() > AT_ONCE {
                went.pop_front();
            }
        }
    }

    /// After a step of the physics as well: whoever rides a scooter does not stay on it if that
    /// is stopped all of a sudden, or lies on its side.
    pub(crate) fn throw_off(&mut self) {
        let crossing = self.boarding.as_ref().filter(|it| it.active());
        let phase = crossing.map_or(1.0, |it| it.phase(0.0));
        let own = match crossing {
            Some(it) => self.cars.iter().position(|car| car.key == it.key).filter(|_| phase > 0.45),
            None => self.driving,
        };
        let falls = |(index, car): (usize, &Car)| {
            let old = *self.thrown.went.get(&car.key)?.front()?;
            let new = from_physics(self.around.world.bodies.get(car.body)?.linvel());
            let lost = ((old - new) * vec3(1.0, 0.5, 1.0)).length();
            let lies = (car.now.1 * Vec3::Y).y < LIES;
            let most = if Some(index) == own || self.racing.has(car.key) { THROWS } else { SLIPS };
            (lies || lost > most).then_some((index, Falls { old, new, lost, lies }))
        };
        let fall: Vec<(usize, Falls)> = self.cars.iter().enumerate().filter_map(falls).collect();
        for (index, it) in fall {
            if Some(index) != own {
                self.unseat(index, it);
            } else if self.autopilot.is_none() {
                self.is_thrown_off(it.lost);
                self.fall_off(index, it, phase);
            }
        }
    }

    /// Somebody else does not ride the scooter with that index any longer.
    fn unseat(&mut self, index: usize, it: Falls) {
        let (Some(traffic), Some(streets)) = (&mut self.traffic, &mut self.streets) else { return };
        let car = &mut self.cars[index];
        if !traffic.has_driver(car) {
            return;
        }
        traffic.take_over(car.key);
        self.exits.retain(|it| it.key != car.key);
        let flies = it.leaps(car);
        if !streets.throw_out(&mut self.around, car.key, (car.body, car.kind.body), flies, HELMET * it.lost) {
            // Nobody was drawn there.
            streets.get_out(&mut self.around, (car.key, car.body), car.now.0, it.new, true);
        }
        streets.mind_crash(car.key, it.lost);
    }

    pub(super) fn floored(&mut self,push:Vec2) {
        let (Some(twin),Some(body))=(self.thrown.twin.clone(),&self.body) else {return};
        let frame=body.frame(self.person.feet,self.person.facing);
        let joints=body.joints_of(&(frame,body.bones.clone()));
        let velocity=vec3(push.x,0.6,push.y);
        self.thrown.tumble=Some(Tumble::new(&mut self.around,twin,&joints,self.person.facing,(velocity,Vec3::Y*0.5)));
        self.thrown.times+=1;
    }

    /// Something throws him off his feet at this speed, turning like that, or out of the car with
    /// that index, in which he sits.
    pub(crate) fn hurl(&mut self, out_of: Option<usize>, (velocity, spin): (Vec3, Vec3)) {
        if let Some(tumble) = self.thrown.tumble.as_mut().filter(|it| it.is_down()) {
            // He lies there already, or falls.
            tumble.stir(&mut self.around);
            if let Stage::Falls(ragdoll) = &tumble.stage {
                ragdoll.toss(&mut self.around, velocity, spin);
            }
            return;
        }
        let (Some(twin), Some(body)) = (self.thrown.twin.clone(), &self.body) else { return };
        let standing = body.frame(self.person.feet, self.person.facing);
        let car = out_of.map(|it| &self.cars[it]);
        // Whoever jumps out of it is halfway through its door already.
        let crossing = self.boarding.as_ref().filter(|it| it.leaps);
        let phase = crossing.map_or(1.0, |it| it.phase(0.0));
        let sat = car.and_then(|car| {
            let of = |(place, turn): (Vec3, Quat)| Mat4::from_rotation_translation(turn, place);
            match car.kind.class {
                Class::Scooter => body.rider(car, [of(car.drawn(0.0)), of(car.shown(0.0))], crossing, phase, standing),
                _ => body.driver(car, of(car.shown(0.0)), &self.wheel.riding, crossing.map(|it| (it, None)), phase, standing),
            }
        });
        let joints = body.joints_of(&sat.unwrap_or_else(|| (standing, body.bones.clone())));
        let facing = car.map_or(self.person.facing, Car::heading);
        let mut tumble = Tumble::new(&mut self.around, twin, &joints, facing, (velocity, spin));
        tumble.clear = out_of.map(|it| Clear::of(&mut self.around, self.cars[it].body, self.cars[it].kind.body));
        self.thrown.tumble = Some(tumble);
        self.thrown.times += 1;
        self.thrown.went.clear();
        (self.driving, self.boarding) = (None, None);
        (self.deck, self.climb, self.person.dry) = (None, None, false);
        let hips = joints.first().map_or(self.person.feet, |it| it.place);
        self.person.put(vec3(hips.x, hips.y - 0.9, hips.z), facing);
    }

    /// He falls off his surfboard, on which he was drawn like that, at this speed and turning like that. Returns
    /// whether he does.
    pub(crate) fn washes_off(&mut self, was: &Acted, velocity: Vec3, spin: Vec3) -> bool {
        let (Some(twin), Some(body)) = (self.thrown.twin.clone(), &self.body) else { return false };
        let joints = body.joints_of(&(was.now, was.bones.clone()));
        let facing = self.person.facing;
        let mut tumble = Tumble::new(&mut self.around, twin, &joints, facing, (velocity, spin));
        tumble.washed = true;
        self.thrown.tumble = Some(tumble);
        self.thrown.times += 1;
        self.thrown.went.clear();
        let hips = joints.first().map_or(self.person.feet, |it| it.place);
        self.person.put(vec3(hips.x, hips.y - 0.9, hips.z), facing);
        true
    }

    /// The player does not either, who has got so far with getting onto it.
    fn fall_off(&mut self, index: usize, it: Falls, phase: f32) {
        let crossing = self.boarding.as_ref().filter(|it| it.active());
        let car = &self.cars[index];
        let (Some(twin), Some(body)) = (self.thrown.twin.clone(), &self.body) else { return };
        // From how he sat there right before.
        let of = |(place, turn): (Vec3, Quat)| Mat4::from_rotation_translation(turn, place);
        let standing = body.frame(self.person.feet, self.person.facing);
        let Some(sits) = body.rider(car, [of(car.drawn(0.0)), of(car.shown(0.0))], crossing, phase, standing) else { return };
        let joints = body.joints_of(&sits);
        let ahead = car.now.1 * Vec3::Z;
        let (scooter, half, heading) = (car.body, car.kind.body, heading_of(ahead));
        let leaps = it.leaps(&mut self.cars[index]);
        let mut tumble = Tumble::new(&mut self.around, twin, &joints, heading, leaps);
        tumble.clear = Some(Clear::of(&mut self.around, scooter, half));
        self.thrown.tumble = Some(tumble);
        self.thrown.times += 1;
        self.thrown.went.clear();
        (self.driving, self.boarding) = (None, None);
        let hips = joints.first().map_or(self.person.feet, |it| it.place);
        self.person.put(vec3(hips.x, hips.y - 0.9, hips.z), heading);
    }

    /// Once a frame: he comes to rest, gets up and stands.
    pub(crate) fn get_back_up(&mut self, controls: &Controls, seconds: f32) {
        if self.thrown.tumble.is_none() {
            return;
        }
        let (over, stirred) = (self.is_over(), self.is_stirred());
        let (Some(mut tumble), Some(mut body)) = (self.thrown.tumble.take(), self.body.take()) else { return };
        // One key is enough for that, also if it was only pressed for a moment.
        tumble.eager |= tumble.down > MEANS && (controls.go.length() > 0.2 || controls.jump || controls.enter);
        let eager = tumble.eager;
        let mut stays = true;
        match &mut tumble.stage {
            Stage::Falls(ragdoll) => {
                let (slides, calms) = if eager { (SLIDES[0], CALMS.0) } else { (SLIDES[1], CALMS.1) };
                // Deep water does not count as the ground.
                let lands = !over && tumble.floats == 0.0;
                let slid = ragdoll.speed() < 2.0 && ragdoll.time() > if lands { slides } else { SLIDES[2] };
                let soon = lands && ragdoll.calm() > calms && ragdoll.place(1.0).y - tumble.level < LOW;
                if tumble.washed && tumble.floats > WASHED {
                    // He comes up, and swims from there.
                    let posture = ragdoll.posture(&tumble.twin.bones, (tumble.place, tumble.heading), 1.0);
                    let mut placed = Vec::new();
                    tumble.twin.bones.placed(&posture, &mut placed);
                    let at = vec3(tumble.place.x, tumble.level + 1.0, tumble.place.y);
                    let level = water::surface(&self.around.land, at, self.around.time).unwrap_or(tumble.level);
                    let feet = at.with_y((level - crate::person::FLOATS).max(tumble.level));
                    for it in ragdoll.bodies() {
                        self.around.world.remove_body(it);
                    }
                    self.person.put(feet, tumble.heading);
                    self.person.swims = true;
                    body.comes_off(&self.person);
                    let mut pose = tumble.twin.pose(&placed);
                    pose.hips.y -= feet.y;
                    tumble.stage = Stage::Stands { pose, left: 1.0 };
                } else if tumble.floats > FLOATS {
                    stays = false;
                } else if (ragdoll.has_settled() || slid || soon) && !stirred {
                    for it in tumble.come_to_rest() {
                        self.around.world.remove_body(it);
                    }
                }
            }
            // He does not get up any more.
            Stage::Lies { .. } if over => {}
            Stage::Lies { long, .. } => {
                *long += seconds;
                let waits = if eager { RESTS.0 } else { RESTS.1 };
                if *long > waits {
                    let near = |it: &Fallen| it.place.distance(tumble.place) < 4.0 && (it.low - tumble.level).abs() < 1.6;
                    let loose: Vec<Fallen> = self.cars.iter().filter_map(Fallen::of).filter(near).collect();
                    stays = tumble.rise(&self.around, &mut body, &mut self.person, &loose) || tumble.lies() < waits + TRIES;
                }
            }
            Stage::Rises { rise, posture } => {
                let mut placed = Vec::new();
                *posture = rise.update(seconds * if eager { HURRIES } else { 1.0 }, tumble.level, &mut placed);
                if rise.is_up() {
                    let mut pose = tumble.twin.pose(&placed);
                    pose.hips.y -= tumble.level;
                    tumble.stage = Stage::Stands { pose, left: 1.0 };
                }
            }
            Stage::Stands { left, .. } => {
                *left -= seconds / STANDS;
                stays = *left > 0.0;
            }
        }
        if !stays && tumble.is_down() {
            // There is no room to stand up, or no ground: he is where it was dry for the last time.
            self.person.put(self.dry + Vec3::Y * 0.05, tumble.heading);
            body.appear(&self.person);
        }
        self.body = Some(body);
        if stays {
            self.thrown.tumble = Some(tumble);
        } else {
            self.forget(tumble);
        }
    }

    /// He is wherever he is put from now on, as at the beginning of a scene.
    pub(crate) fn stand_up(&mut self) {
        if let Some(tumble) = self.thrown.tumble.take() {
            self.forget(tumble);
        }
    }

    fn forget(&mut self, tumble: Tumble) {
        if let Some(clear) = tumble.clear {
            clear.touches(&mut self.around, true);
        }
        if let Stage::Falls(ragdoll) = tumble.stage {
            for it in ragdoll.bodies() {
                self.around.world.remove_body(it);
            }
        }
    }
}

impl Tumble {
    /// For how many seconds he has lain there.
    fn lies(&self) -> f32 {
        if let Stage::Lies { long, .. } = self.stage { long } else { 0.0 }
    }

    /// Begins to get up if there is room for that, and pushes away what is light and in his way. From then on he is where he
    /// will stand.
    fn rise(&mut self, around: &Surroundings, body: &mut Body, person: &mut crate::person::Person, loose: &[Fallen]) -> bool {
        let Stage::Lies { posture, .. } = &self.stage else { return false };
        let bones = &self.twin.bones;
        let mut lies = Vec::new();
        bones.placed(posture, &mut lies);
        let spot = (self.place, self.heading);
        let bodies: Vec<RigidBodyHandle> = loose.iter().map(|it| it.body).collect();
        let near = Upwards::from(around, &lies, spot, self.level, bones.measures.scale, &bodies);
        let near = near.and_then(|up| Some((self.clears(around, &lies, &up, (loose, &bodies))?, up)));
        // If that is too heavy, or cannot go anywhere, he crawls out from there.
        let Some((pushes, up)) = near.or_else(|| Some((Vec::new(), Upwards::out_from(around, &lies, spot, self.level)?))) else { return false };
        self.pushes = pushes;
        (self.place, self.heading, self.level) = (up.place, up.heading, up.level);
        person.put(vec3(up.place.x, up.level, up.place.y), up.heading);
        body.appear(person);
        let stood = own(&self.twin.seen(&body.walks(body.frame(person.feet, person.facing))), up.place, up.heading);
        let rise = Rise::new(bones, [&up.lies, &stood], up.level, up.on_the_back, QUICK);
        let posture = bones.bent(&up.lies);
        self.stage = Stage::Rises { rise: Box::new(rise), posture };
        true
    }

    /// How he gets everything light away from himself and from where he will stand. None if something of it has nowhere to go.
    fn clears(&self, around: &Surroundings, lies: &[Joint], up: &Upwards, (loose, bodies): (&[Fallen], &[RigidBodyHandle])) -> Option<Vec<Push>> {
        let from = frame(self.place, self.heading);
        let spot = |(bone, wide): (usize, f32)| {
            let at = from.transform_point3(lies[bone].place);
            (vec2(at.x, at.z), wide)
        };
        let trunk = [HIPS, SPINE, SPINE1, SPINE2, NECK, HEAD].map(|it| (it, 0.17));
        let limbs = [0, 1].map(|side| [(SHOULDER[side] + ARM, 0.10), (THIGH[side] + SHIN, 0.10), (THIGH[side] + FOOT, 0.10)]);
        let spots: Vec<(Vec2, f32)> = trunk.into_iter().chain(limbs.into_iter().flatten()).map(spot).chain([(up.place, ELBOWS)]).collect();
        let push = |it: &Fallen| Some(Push::new(it.body, it.off(around, &spots, self.level, bodies)?, it.low > self.level + 0.10));
        loose.iter().filter(|it| it.is_on(&spots)).map(push).collect()
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use studio_assets::people::PersonPose;
    use studio_core::{HeightField, Network, Swell};
    use studio_town::Settled;

    use super::*;
    use crate::car::tests::{Faults, all};
    use crate::land::is_litter;
    use crate::{Land, Make, Obstacle, STEP, Start};

    fn rig() -> Option<Arc<Rig>> {
        let people = studio_assets::people::open(&studio_assets::library_folder().join("people.pack")).ok()?;
        Some(people.first()?.rig.clone())
    }

    /// Where his hips are as he is drawn.
    fn hips(it: &PersonPose) -> Vec3 {
        let [real, dual] = it.bones[0];
        let shift = 2.0 * (real.w * dual.truncate() - dual.w * real.truncate() + real.truncate().cross(dual.truncate()));
        it.now.transform_point3(Quat::from_vec4(real) * Vec3::Y * 0.94 + shift)
    }

    #[test]
    fn his_bones_are_found_again_among_those_of_the_crowd() {
        let Some(rig) = rig() else { return };
        let twin = Twin::of(&rig).expect("the bones of a person");
        let take = &rig.moves.takes[0];
        for moment in [0.0, 7.0, 0.5 * (take.moments.len() - 1) as f32] {
            let posture = rig.moves.at(0, moment);
            let joints = rig.standing(&posture);
            let mut placed = Vec::new();
            let seen = twin.seen(&joints);
            // As the ragdoll has them: every bone as long as it always is.
            let mut turns = twin.bones.relaxed();
            turns.hips = seen[HIPS].place - twin.bones.at[HIPS];
            for bone in 0..seen.len() {
                let parent = match bone {
                    HIPS => None,
                    _ if SHOULDER.contains(&bone) => Some(SPINE2),
                    _ if THIGH.contains(&bone) => Some(HIPS),
                    _ => Some(bone - 1),
                };
                turns.turns[bone] = parent.map_or(Quat::IDENTITY, |it| seen[it].turn).inverse() * seen[bone].turn;
            }
            twin.bones.placed(&turns, &mut placed);
            let again = rig.standing(&twin.pose(&placed));
            for &bone in &twin.own {
                let (away, turned) = (again[bone].place.distance(joints[bone].place), again[bone].turn.angle_between(joints[bone].turn));
                assert!(away < 0.012 && turned < 0.01, "{} is {away} m and {turned} away at {moment}", rig.bones[bone].name);
            }
        }
    }

    /// Somebody of the library on a scooter, with a wall 12 m ahead of him to the north.
    fn rides(speed: f32) -> Option<Play> {
        let make = all(&[Class::Scooter]).into_iter().next()?;
        let land = Land {
            heights: Arc::new(HeightField::level(512.0, 257)),
            roads: Arc::new(Network::default()),
            settled: Arc::new(Settled::default()),
            sea: None,
            pools: Vec::new(),
            swell: Swell::default(),
        };
        let mut play = Play::new(land, Start::Riding { eye: vec3(60.0, 1.7, 80.0), forward: Vec3::NEG_Z });
        play.bring(vec![make]);
        assert!(play.embody(0, rig()?));
        for _ in 0..5000 {
            play.update(STEP, &Controls::default());
            if !play.status().loading {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        (0..60).for_each(|_| play.update(STEP, &Controls::default()));
        let wall = Obstacle::Stone { middle: vec3(60.0, 1.5, 68.0), half: vec3(6.0, 1.5, 0.3), turn: Quat::IDENTITY };
        play.set_plants(play.status().place, &[wall]);
        let body = play.cars[0].body;
        play.around.world.bodies[body].set_linvel(to_physics(Vec3::NEG_Z * speed / 3.6), true);
        play.forget_speed();
        Some(play)
    }

    #[test]
    fn a_hard_crash_throws_him_off_the_scooter_and_he_gets_up_again() {
        std::thread::scope(|all| {
            for speed in [30.0, 45.0, 65.0] {
                all.spawn(move || crashes(speed));
            }
        });
    }

    fn crashes(speed: f32) {
        let mut faults = Faults::default();
        let Some(mut play) = rides(speed) else { return };
        let gas = Controls { go: vec2(0.0, 1.0), ..Controls::default() };
        let (mut last, mut eye): (Option<Vec3>, Vec3) = (None, play.view().eye);
        let (mut leap, mut camera, mut highest, mut lowest) = (0.0_f32, 0.0_f32, 0.0_f32, 9.0_f32);
        let (mut thrown, mut up) = (None, None);
        for step in 0..840 {
            let time = step as f32 * STEP;
            // He holds the throttle until the crash, and then waits.
            play.update(STEP, &if thrown.is_none() { gas } else { Controls::default() });
            let shown = play.shown();
            assert_eq!(shown.people.len(), 1, "at {time:.2} s");
            assert!(shown.people[0].bones.iter().flatten().all(|it| it.is_finite()), "at {time:.2} s");
            let at = hips(&shown.people[0]);
            if play.is_down() {
                thrown = thrown.or(Some(time));
                faults.unless(at.z > 68.2, || format!("{speed} km/h: he is behind the wall at {at:.1}"));
            } else if thrown.is_some() && up.is_none() {
                up = Some(time);
            }
            if thrown.is_some() {
                (highest, lowest) = (highest.max(at.y), lowest.min(at.y));
            }
            // As fast as he flies, and a little more.
            let fast = speed / 3.6 * STEP;
            leap = leap.max(last.map_or(0.0, |it| it.distance(at)) - fast);
            camera = camera.max(play.view().eye.distance(eye) - fast);
            (last, eye) = (Some(at), play.view().eye);
            if up.is_some_and(|it| time > it + 0.5) {
                break;
            }
        }
        let (thrown, up) = (thrown.unwrap_or(f32::NAN), up.unwrap_or(f32::NAN));
        println!("{speed} km/h: thrown after {thrown:.2} s, up again after {:.2} s, hips from {lowest:.2} to {highest:.2} m, leaps {leap:.3} m, camera {camera:.3} m", up - thrown);
        faults.unless(up - thrown < 3.9, || format!("{speed} km/h: thrown at {thrown} s, he is up at {up} s"));
        faults.unless(highest > 0.9 && lowest < 0.32, || format!("{speed} km/h: his hips go from {lowest} to {highest} m"));
        faults.unless(leap < 0.09, || format!("{speed} km/h: he leaps by {leap} m in a frame"));
        faults.unless(camera < 0.12, || format!("{speed} km/h: the camera leaps by {camera} m in a frame"));
        let scooter = (play.cars[0].now.1 * Vec3::Y).y;
        faults.unless(scooter < 0.6, || format!("{speed} km/h: the scooter still stands, {scooter}"));
        // He walks away, on at least two sides, for the scooter and the wall may be on the
        // others, and rides on.
        let from = play.person.feet;
        let mut walked = [Vec2::X, Vec2::NEG_X, Vec2::Y, Vec2::NEG_Y].map(|go| {
            play.person.put(from, 0.0);
            (0..90).for_each(|_| play.update(STEP, &Controls { go, ..Controls::default() }));
            play.feet().distance(from)
        });
        println!("{speed} km/h: he walks {walked:.2?} m to the four sides");
        walked.sort_by(f32::total_cmp);
        faults.unless(walked[2] > 0.8, || format!("{speed} km/h: he only walks {walked:?} m in a second and a half"));
        let beside = play.cars[0].now.0.with_y(0.02) + Vec3::Z * 1.6;
        play.person.put(beside, 0.0);
        for step in 0..600 {
            play.update(STEP, &Controls { enter: step == 0, ..Controls::default() });
            if play.status().driving {
                break;
            }
        }
        let (rides, stands) = (play.status().driving, (play.cars[0].now.1 * Vec3::Y).y);
        faults.unless(rides && stands > 0.95, || format!("{speed} km/h: rides again {rides}, {stands} upright, {:.1} from {:.1}", play.feet(), play.cars[0].now.0));
    }

    /// How far he gets in a second and a half to each of the four sides of where he stands, the shortest way first.
    fn walks(play: &mut Play) -> [f32; 4] {
        let from = (play.person.feet, play.person.facing);
        let mut far = [Vec2::X, Vec2::NEG_X, Vec2::Y, Vec2::NEG_Y].map(|go| {
            play.person.put(from.0, from.1);
            (0..90).for_each(|_| play.update(STEP, &Controls { go, ..Controls::default() }));
            play.feet().distance(from.0)
        });
        far.sort_by(f32::total_cmp);
        far
    }

    /// How far the scooter lies from the middle of where he stands.
    fn apart(play: &Play) -> f32 {
        let (Some(it), at) = (Fallen::of(&play.cars[0]), play.feet()) else { return f32::INFINITY };
        let from = vec2(at.x, at.z) - it.place;
        (vec2(from.dot(right_of(it.along)).abs(), from.dot(it.along).abs()) - it.half).max(Vec2::ZERO).length()
    }

    /// Something is on top of him as he lies there: after how many seconds he is up, how far he leaps in a frame at most, how
    /// far from there he comes to stand, after how many seconds from the moment he begins to get up his trunk is clear of
    /// the scooter, and how fast that goes at most.
    fn gets_free(play: &mut Play, keys: &Controls, puts: impl Fn(&mut Play, Vec3)) -> [f32; 5] {
        let gas = Controls { go: vec2(0.0, 1.0), ..Controls::default() };
        (0..240).any(|_| {
            play.update(STEP, &gas);
            play.is_down()
        });
        assert!(play.is_down(), "he is not thrown off");
        // He has come down by then, and slides at most.
        (0..54).for_each(|_| play.update(STEP, &Controls::default()));
        let mut last = hips(&play.shown().people[0]);
        let lay = last;
        puts(play, last);
        let (mut leap, mut up, mut rises, mut inside, mut fast) = (0.0_f32, None, 0, 0, 0.0_f32);
        for step in 1..=900 {
            play.update(STEP, keys);
            let at = hips(&play.shown().people[0]);
            leap = leap.max(last.distance(at));
            last = at;
            if let Some(Tumble { stage: Stage::Rises { posture, .. }, twin, place, heading, .. }) = &play.thrown.tumble {
                rises += 1;
                fast = fast.max(from_physics(play.around.world.bodies[play.cars[0].body].linvel()).with_y(0.0).length());
                let (mut placed, (middle, turn), half) = (Vec::new(), play.cars[0].now, play.cars[0].kind.body);
                twin.bones.placed(posture, &mut placed);
                let into = |bone: usize| (turn.inverse() * (frame(*place, *heading).transform_point3(placed[bone].place) - middle)).abs();
                if [HIPS, SPINE, SPINE1, SPINE2, NECK, HEAD].into_iter().any(|bone| (into(bone) - half).max_element() < 0.0) {
                    inside = rises;
                }
            }
            if !play.is_down() {
                up = Some(step as f32 * STEP);
                break;
            }
        }
        let stands = play.feet();
        [up.unwrap_or(f32::INFINITY), leap, vec2(stands.x - lay.x, stands.z - lay.z).length(), inside as f32 * STEP, fast]
    }

    /// The scooter lies there, turned like that around up, on its left side or on its right one.
    fn lay_down(play: &mut Play, at: Vec3, turned: f32, left: bool) {
        let turn = Quat::from_rotation_y(turned) * Quat::from_rotation_z(if left { 0.5 * PI } else { -0.5 * PI });
        let body = &mut play.around.world.bodies[play.cars[0].body];
        body.set_position(crate::math::pose(at, turn), true);
        body.set_linvel(to_physics(Vec3::ZERO), true);
        body.set_angvel(to_physics(Vec3::ZERO), true);
    }

    #[test]
    fn a_scooter_on_top_of_him_does_not_keep_him_down() {
        let away = Controls { go: vec2(0.0, -1.0), ..Controls::default() };
        let mut cases = Vec::new();
        for (turned, left) in [(0.0, true), (0.8, false), (1.57, true), (2.4, false)] {
            for aside in [Vec3::ZERO, vec3(0.35, 0.0, 0.0), vec3(0.0, 0.0, 0.6)] {
                cases.push((turned, left, aside));
            }
        }
        let mut faults = Faults::default();
        for some in cases.chunks(6) {
            let told: Vec<_> = std::thread::scope(|all| {
                let runs: Vec<_> = some.iter().map(|&(turned, left, aside)| {
                    let away = &away;
                    all.spawn(move || {
                        let mut play = rides(45.0)?;
                        let keys = if turned == 0.8 { &Controls::default() } else { away };
                        let free = gets_free(&mut play, keys, |play, at| lay_down(play, at + aside + Vec3::Y * 0.45, turned, left));
                        let apart = apart(&play);
                        Some((free, apart, walks(&mut play)))
                    })
                }).collect();
                runs.into_iter().map(|it| it.join().expect("a run")).collect()
            });
            for (case, it) in some.iter().zip(told) {
                let Some(([up, leap, gone, inside, fast], apart, walks)) = it else { return };
                println!("{case:?}: up after {up:.2} s, leaps {leap:.3} m, {gone:.2} m from where he lay, below it for {inside:.2} s as he gets up, it goes {fast:.1} m/s and lies {apart:.2} m from him, and he walks {walks:.2?} m");
                faults.unless(up < 3.0, || format!("{case:?}: he is up after {up} s"));
                faults.unless(leap < 0.09, || format!("{case:?}: he leaps by {leap} m in a frame"));
                faults.unless(gone < 1.7, || format!("{case:?}: he stands {gone} m from where he lay"));
                faults.unless(inside < 0.7, || format!("{case:?}: the scooter is still on him after {inside} s"));
                faults.unless(apart > 0.45 && fast < 2.8, || format!("{case:?}: the scooter lies {apart} m from him and went {fast} m/s"));
                // To one side there is the wall, and to another one the scooter.
                faults.unless(walks[2] > 0.7 && walks[3] > 1.4, || format!("{case:?}: he only gets {walks:?} m far"));
            }
        }
    }

    /// As he always walks, where nothing is around him: to compare the others with.
    #[test]
    fn he_walks_to_all_sides() {
        let Some(mut play) = rides(0.0) else { return };
        play.driving = None;
        play.person.put(vec3(40.0, 0.0, 100.0), 0.0);
        let walks = walks(&mut play);
        println!("in the open he walks {walks:.2?} m");
        assert!(walks[0] > 0.8, "{walks:?}");
    }

    /// Whatever has come off lies in his way, one part after the other: he walks on as if nothing was there, and kicks it
    /// aside.
    #[test]
    fn what_lies_around_does_not_stop_him() {
        let mut faults = Faults::default();
        let mut car = Vec::new();
        for own in [true, false] {
            let Some(mut play) = rides(0.0) else { return };
            play.driving = None;
            if !own {
                play.makes.push(Make::stand_in());
                play.put(1, vec3(20.0, 0.0, 20.0), 0.0, [90; 3]);
            }
            let car_of = play.cars.len() - 1;
            car.push(play.cars[car_of].damage.parts.len());
            for part in 0..play.cars[car_of].damage.parts.len() {
                let (from, ahead) = (vec3(40.0, 0.0, 100.0), Controls { go: vec2(0.0, 1.0), ..Controls::default() });
                play.litter.fling(&mut play.around, &play.cars[car_of], part, (Vec3::ZERO, Vec3::ZERO));
                let lies = play.around.world.colliders.iter().find(|it| is_litter(it.1)).and_then(|it| it.1.parent()).expect("a part");
                let role = play.cars[car_of].damage.parts[part].role;
                // It has come to rest 0.9 m ahead of him.
                play.person.put(from + Vec3::Z * 6.0, 0.0);
                play.around.world.bodies[lies].set_position(crate::math::pose(from + vec3(0.05, 0.5, -0.9), Quat::IDENTITY), true);
                (0..90).for_each(|_| play.update(STEP, &Controls::default()));
                let lay = from_physics(play.around.world.bodies[lies].translation());
                play.person.put(from, 0.0);
                let (mut fast, mut high) = (0.0_f32, 0.0_f32);
                for _ in 0..90 {
                    play.update(STEP, &ahead);
                    let body = &play.around.world.bodies[lies];
                    (fast, high) = (fast.max(from_physics(body.linvel()).length()), high.max(body.translation().y - lay.y));
                }
                let (walked, gone) = (play.feet().distance(from), from_physics(play.around.world.bodies[lies].translation()).distance(lay));
                println!("{role:?}: he walks {walked:.2} m, it goes {gone:.2} m, {fast:.1} m/s at most and {high:.2} m up");
                faults.unless(walked > 1.7, || format!("{role:?} stops him after {walked} m"));
                faults.unless(gone > 0.05 && fast < 4.5 && high < 0.7, || format!("{role:?} goes {gone} m, {fast} m/s at most and {high} m up"));
                play.around.world.remove_body(lies);
            }
        }
        println!("{car:?} parts of a scooter and of a car");
    }

    /// Whoever keeps a key pressed does not want to watch him lie there.
    #[test]
    fn whoever_wants_to_go_on_has_him_back_soon() {
        let mut faults = Faults::default();
        for speed in [25.0, 35.0, 45.0, 55.0, 65.0, 80.0] {
            let Some(mut play) = rides(speed) else { return };
            let (gas, away) = (Controls { go: vec2(0.0, 1.0), ..Controls::default() }, Controls { go: vec2(0.0, -1.0), ..Controls::default() });
            let (mut last, mut leap, mut down) = (hips(&play.shown().people[0]), 0.0_f32, 0);
            for _ in 0..900 {
                let falls = play.is_down();
                play.update(STEP, if falls { &away } else { &gas });
                let at = hips(&play.shown().people[0]);
                leap = leap.max(last.distance(at) - speed / 3.6 * STEP);
                last = at;
                down += usize::from(play.is_down());
                if falls && !play.is_down() {
                    break;
                }
            }
            let long = down as f32 * STEP;
            let walks = walks(&mut play);
            println!("{speed} km/h: down for {long:.2} s, leaps {leap:.3} m, and walks {walks:.2?} m after that");
            faults.unless((1.0..3.0).contains(&long), || format!("{speed} km/h: he is down for {long} s"));
            faults.unless(leap < 0.09, || format!("{speed} km/h: he leaps by {leap} m in a frame"));
            faults.unless(walks[2] > 0.7 && walks[3] > 1.0, || format!("{speed} km/h: he only gets {walks:?} m far"));
        }
    }

    /// All kinds of crashes: into a wall at an angle, a car, a pole and a low wall. The player has him back soon after each of
    /// them, and sooner if he wants to go on.
    #[test]
    fn no_crash_keeps_him_down_for_long() {
        let into = |case: usize| {
            let (speed, turned, aside) = (25.0 + (case * 37 % 60) as f32, ((case * 23 % 90) as f32 - 45.0).to_radians(), (case * 17 % 10) as f32 * 0.12 - 0.54);
            let mut play = rides(speed)?;
            let at = vec3(60.0 + aside, 0.0, 68.0);
            let turn = Quat::from_rotation_y(turned);
            let what = ["wall", "car", "pole", "low wall"][case / 2 % 4];
            let stands = match what {
                "wall" => vec![Obstacle::Stone { middle: at.with_y(1.5), half: vec3(6.0, 1.5, 0.3), turn }],
                "pole" => vec![Obstacle::Trunk { foot: at, up: Vec3::Y, radius: 0.13, height: 5.0, palm: false, small: None }],
                "low wall" => vec![Obstacle::Stone { middle: at.with_y(0.3), half: vec3(6.0, 0.3, 0.2), turn }],
                _ => Vec::new(),
            };
            play.set_plants(play.status().place, &stands);
            if what == "car" {
                play.makes.push(Make::stand_in());
                play.put(1, at, PI * 0.5 + turned, [90; 3]);
            }
            let pressed = case.is_multiple_of(2);
            let keys = Controls { go: if pressed { vec2(0.0, 1.0) } else { Vec2::ZERO }, ..Controls::default() };
            let gas = Controls { go: vec2(0.0, 1.0), ..Controls::default() };
            let thrown = (0..240).any(|_| {
                play.update(STEP, &gas);
                play.is_down()
            });
            let (mut down, mut last, mut leap) = (0.0, hips(&play.shown().people[0]), 0.0_f32);
            // How long he flies and slides, lies there and gets up.
            let mut parts = [0.0_f32; 3];
            while thrown && play.is_down() && down < 15.0 {
                play.update(STEP, &keys);
                let at = hips(&play.shown().people[0]);
                (leap, last, down) = (leap.max(last.distance(at) - speed / 3.6 * STEP), at, down + STEP);
                match play.thrown.tumble.as_ref().map(|it| &it.stage) {
                    Some(Stage::Falls(_)) => parts[0] += STEP,
                    Some(Stage::Lies { .. }) => parts[1] += STEP,
                    _ => parts[2] += STEP,
                }
            }
            let walks = if thrown { walks(&mut play) } else { [9.0; 4] };
            Some((format!("{case}: {speed} km/h into a {what} at {:.0} degrees, keys {pressed}, {parts:.2?}", turned.to_degrees()), down, leap, walks))
        };
        let cases: Vec<usize> = (0..64).collect();
        let mut told: Vec<_> = Vec::new();
        for some in cases.chunks(8) {
            let runs = std::thread::scope(|all| some.iter().map(|&case| all.spawn(move || into(case))).collect::<Vec<_>>().into_iter().map(|it| it.join().expect("a run")).collect::<Vec<_>>());
            for it in runs {
                let Some(it) = it else { return };
                told.push(it);
            }
        }
        told.sort_by(|a, b| b.1.total_cmp(&a.1));
        let mut faults = Faults::default();
        for (what, down, leap, walks) in &told {
            println!("{what}: down for {down:.2} s, leaps {leap:.3} m, walks {walks:.2?} m");
            faults.unless(*down < if what.contains("keys true") { 4.2 } else { 5.0 }, || format!("{what}: he is down for {down} s"));
            faults.unless(*leap < 0.12, || format!("{what}: he leaps by {leap} m"));
            faults.unless(walks[2] > 0.6, || format!("{what}: he only gets {walks:?} m far"));
        }
        let thrown = told.iter().filter(|it| it.1 > 0.0).count();
        println!("he fell off {thrown} times out of {}", told.len());
        assert!(thrown > 32, "he hardly ever falls off");
    }

    /// Between two walls the scooter only goes to two sides, and below a car he has to crawl out.
    #[test]
    fn he_gets_out_of_narrow_places_and_from_below_a_car() {
        let away = Controls { go: vec2(0.0, -1.0), ..Controls::default() };
        let mut faults = Faults::default();
        for turned in [0.0, 0.6, 1.57] {
            let Some(mut play) = rides(45.0) else { return };
            let [up, leap, gone, inside, fast] = gets_free(&mut play, &away, |play, at| {
                let wall = |x: f32| Obstacle::Stone { middle: vec3(at.x + x, 1.5, at.z), half: vec3(0.2, 1.5, 5.0), turn: Quat::IDENTITY };
                play.set_plants(play.status().place, &[wall(-1.35), wall(1.35)]);
                lay_down(play, at + Vec3::Y * 0.45, turned, true);
            });
            println!("between walls, {turned}: up after {up:.2} s, leaps {leap:.3} m, {gone:.2} m from where he lay, below it for {inside:.2} s, it goes {fast:.1} m/s and lies {:.2} m from him", apart(&play));
            faults.unless(up < 3.0 && leap < 0.09, || format!("between walls, {turned}: he is up after {up} s and leaps {leap} m"));
        }
        for turned in [0.0, 0.8, 1.57] {
            let Some(mut play) = rides(45.0) else { return };
            play.makes.push(Make::stand_in());
            let [up, leap, gone, ..] = gets_free(&mut play, &away, |play, at| {
                play.put(1, at.with_y(0.0), turned, [90; 3]);
            });
            let walks = walks(&mut play);
            println!("below a car, {turned}: up after {up:.2} s, leaps {leap:.3} m, {gone:.2} m from where he lay, and walks {walks:.2?} m");
            faults.unless(up < 3.6 && walks[2] > 0.6, || format!("below a car, {turned}: he is up after {up} s and gets {walks:?} m far"));
        }
    }

    #[test]
    fn nobody_falls_off_for_a_bump() {
        let Some(mut play) = rides(12.0) else { return };
        let mut slowest = f32::MAX;
        for _ in 0..360 {
            play.update(STEP, &Controls::default());
            slowest = slowest.min(play.status().speed);
        }
        assert!(play.status().driving && play.throws() == 0, "thrown {} times", play.throws());
        assert!(slowest < 1.0, "he never touched the wall: {slowest} km/h");
    }
}
