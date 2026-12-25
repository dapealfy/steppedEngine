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

use super::bones::*;
use super::ragdoll::{Ragdoll, Thud};
use super::rise::{Held, Rise, Upwards};
use super::streets::{is_stirred, surface};
use crate::body::{Acted, Body};
use crate::car::Car;
use crate::crash::Motion;
use crate::door::ease;
use crate::land::Surroundings;
use crate::math::{from_physics, heading_of, to_physics};
use crate::person::{DEEP, HEIGHT};
use crate::{Controls, Play, STEP};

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
/// He lies still for so many seconds if the player wants to go on, and for so many otherwise.
const RESTS: (f32, f32) = (0.12, 0.8);
/// He gets up quicker than others do, and it takes him so many seconds to stand as he always does.
const QUICK: f32 = 0.82;
const STANDS: f32 = 0.3;
/// After so many seconds in deep water he is ashore again.
const FLOATS: f32 = 2.5;
/// Whoever has not come to rest after so many seconds gets up all the same.
const SLIDES: f32 = 7.0;

/// His own skeleton as the ragdoll knows those of the people in the streets: the same bones in
/// the same order, all of them turned like the world while he stands relaxed.
pub(crate) struct Twin {
    bones: Bones,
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
    fn seen(&self, joints: &[Joint]) -> Vec<Joint> {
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
        Self { twin, place, heading, level, stage: Stage::Falls(Box::new(ragdoll)), clear: None, floats: 0.0 }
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

    /// After the physics has moved on.
    fn feel(&mut self, around: &mut Surroundings) -> Option<Thud> {
        let Stage::Falls(ragdoll) = &mut self.stage else { return None };
        let thud = ragdoll.feel(around);
        let hips = ragdoll.place(1.0);
        if self.clear.as_ref().is_some_and(|it| it.is_over(around, Some(ragdoll))) {
            self.clear = None;
        }
        self.place = vec2(hips.x, hips.z);
        self.level = surface(around, hips + Vec3::Y * 0.35).unwrap_or_else(|| around.land.ground(self.place));
        let deep = around.land.water_around(hips).is_some_and(|it| it - self.level > DEEP && hips.y < it + 0.3);
        self.floats = if deep { self.floats + STEP } else { 0.0 };
        thud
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
        let cars = if self.is_down() { self.rolling() } else { return };
        let Some(tumble) = &mut self.thrown.tumble else { return };
        if matches!(tumble.stage, Stage::Lies { .. }) && is_stirred(tumble.place, tumble.level, &cars) {
            tumble.stir(&mut self.around);
        }
        if let Stage::Falls(ragdoll) = &mut tumble.stage {
            ragdoll.pull(&mut self.around);
        }
    }

    /// After the physics has moved on: he is wherever his body is.
    pub(crate) fn tumble(&mut self) -> Option<Thud> {
        let tumble = self.thrown.tumble.as_mut().filter(|it| it.is_down())?;
        let thud = tumble.feel(&mut self.around);
        if let Stage::Falls(ragdoll) = &tumble.stage {
            let (hips, velocity) = (ragdoll.place(1.0), ragdoll.velocity());
            self.person.before = (self.person.feet, self.person.facing);
            self.person.feet = vec3(hips.x, tumble.level.max(hips.y - 1.0), hips.z);
            self.person.facing = tumble.heading;
            self.person.velocity = vec3(velocity.x, 0.0, velocity.y);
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
            let most = if Some(index) == own { THROWS } else { SLIPS };
            (lies || lost > most).then_some((index, Falls { old, new, lost, lies }))
        };
        let fall: Vec<(usize, Falls)> = self.cars.iter().enumerate().filter_map(falls).collect();
        for (index, it) in fall {
            if Some(index) != own {
                self.unseat(index, it);
            } else if self.autopilot.is_none() {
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
        let cars = self.rolling();
        let (Some(mut tumble), Some(mut body)) = (self.thrown.tumble.take(), self.body.take()) else { return };
        let eager = controls.go.length() > 0.2 || controls.jump;
        let mut stays = true;
        match &mut tumble.stage {
            Stage::Falls(ragdoll) => {
                let stirred = is_stirred(tumble.place, tumble.level, &cars);
                let slid = ragdoll.time() > SLIDES && ragdoll.speed() < 2.0;
                if tumble.floats > FLOATS {
                    stays = false;
                } else if (ragdoll.has_settled() || slid) && !stirred {
                    for it in tumble.come_to_rest() {
                        self.around.world.remove_body(it);
                    }
                }
            }
            Stage::Lies { long, .. } => {
                *long += seconds;
                let covered = cars.iter().any(|it| (it.level - tumble.level).abs() < 1.6 && it.out(tumble.place, 0.35).is_some());
                if *long > if eager { RESTS.0 } else { RESTS.1 } && !covered {
                    stays = tumble.rise(&self.around, &mut body, &mut self.person) || tumble.lies() < 4.0;
                }
                // Nobody waits forever for a car to go away.
                stays &= tumble.lies() < 9.0;
            }
            Stage::Rises { rise, posture } => {
                let mut placed = Vec::new();
                *posture = rise.update(seconds).posture(&tumble.twin.bones, tumble.level, &mut placed);
                if rise.is_done() {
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

    /// Begins to get up if there is room for that. From then on he is where he will stand.
    fn rise(&mut self, around: &Surroundings, body: &mut Body, person: &mut crate::person::Person) -> bool {
        let Stage::Lies { posture, .. } = &self.stage else { return false };
        let bones = &self.twin.bones;
        let mut lies = Vec::new();
        bones.placed(posture, &mut lies);
        let Some(up) = Upwards::from(around, &lies, (self.place, self.heading), self.level, bones.measures.scale) else { return false };
        (self.place, self.heading, self.level) = (up.place, up.heading, up.level);
        person.put(vec3(up.place.x, up.level, up.place.y), up.heading);
        body.appear(person);
        let stood = own(&self.twin.seen(&body.walks(body.frame(person.feet, person.facing))), up.place, up.heading);
        let rise = Rise::new(bones, Held::of(&up.lies, up.level), Held::of(&stood, up.level), up.on_the_back, QUICK);
        let mut placed = Vec::new();
        let posture = Held::of(&up.lies, up.level).posture(bones, up.level, &mut placed);
        self.stage = Stage::Rises { rise: Box::new(rise), posture };
        true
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
    use crate::{Land, Obstacle, STEP, Start};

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
        let make = all(&[Class::Scooter]).pop()?;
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
                (highest, lowest) = (highest.max(at.y), lowest.min(at.y));
                faults.unless(at.z > 68.2, || format!("{speed} km/h: he is behind the wall at {at:.1}"));
            } else if thrown.is_some() && up.is_none() {
                up = Some(time);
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
        faults.unless(up - thrown < 9.0, || format!("{speed} km/h: thrown at {thrown} s, he is up at {up} s"));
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
