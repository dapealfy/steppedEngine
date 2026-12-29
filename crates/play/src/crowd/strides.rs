//! How the player walks, runs and stands, for everybody else. His moves were recorded with real
//! people, and here they are taken apart into strides that fit any body in the streets: how the hips
//! sway, how the back and the arms answer them, and when a foot lifts, rolls and comes down.
//!
//! A stride goes round once for two steps. It begins as the left heel touches the ground, the right
//! one does so half a round later, and all strides of a cycle lift their feet at the same moments, so
//! that one goes over into another one and a walk into a run.

use std::f32::consts::PI;

use glam::{Quat, Vec3, vec3};
use studio_assets::people::moves::{Kind, RATE, Take};
use studio_assets::people::{Joint, Posture as Pose, Rig};

use super::bones::*;
use super::gesture::Arm;
use super::tumble::Twin;
use crate::door::ease;

/// So many moments of a stride are kept, and so many a second of somebody who stands.
const MOMENTS: usize = 40;
const STANDS: f32 = 20.0;
/// Whoever stands goes from the end of a recording over to its beginning in so many seconds, and only
/// recordings that last longer than so many are good for that.
const OVER: f32 = 1.5;
const LONG: f32 = 4.0;
/// How the arms of somebody hang who stands relaxed, as they were modelled. His own are turned inwards,
/// like those of strong people, and others would hold their hands in front of them with that. And they
/// sway only so much as he does.
const HANGS: Arm = Arm { ahead: 0.03, out: 0.02, twist: 0.10, elbow: 0.31, roll: 0.35, wrist: 0.02, curl: 0.0 };
const SWAYS: f32 = 0.7;
/// Whoever is faster than this in a recording runs, in metres a second.
const RUNS: f32 = 2.6;
/// The bones from the hips up to the head.
const TRUNK: usize = 6;

/// One foot in a moment.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Sole {
    /// Radians, with the toes up.
    pub tilt: f32,
    /// How far the toes are bent up against it.
    pub toes: f32,
    /// How high the end of the sole is that it rolls over, in metres.
    pub high: f32,
    /// How far ahead of the body its ankle is as soon as it lies flat there, in metres. In the air it
    /// falls behind first, and reaches out further than where it comes down.
    pub ahead: f32,
}

impl Sole {
    /// The same with so much more or less of it.
    pub fn times(self, much: f32) -> Self {
        Self { tilt: self.tilt * much, toes: self.toes * much, high: self.high * much, ahead: self.ahead * much }
    }

    /// `share` of the way to another one.
    pub fn toward(self, other: &Self, share: f32) -> Self {
        let mix = |a: f32, b: f32| a + (b - a) * share;
        Self { tilt: mix(self.tilt, other.tilt), toes: mix(self.toes, other.toes), high: mix(self.high, other.high), ahead: mix(self.ahead, other.ahead) }
    }
}

/// Somebody in one moment.
#[derive(Clone, Copy, Debug)]
pub(super) struct Moment {
    /// How far the hips are from where they are while somebody stands upright: aside, up and ahead
    /// of the place that goes on evenly with them, in metres.
    pub hips: Vec3,
    /// How the hips, the back, the neck and the head are turned, each against the one before.
    pub trunk: [Quat; TRUNK],
    pub collars: [Quat; 2],
    pub arms: [Arm; 2],
    pub soles: [Sole; 2],
}

impl Moment {
    /// `share` of the way to another one.
    pub fn toward(&self, other: &Self, share: f32) -> Self {
        let between = |a: Quat, b: Quat| a.slerp(b, share);
        Self {
            hips: self.hips.lerp(other.hips, share),
            trunk: std::array::from_fn(|it| between(self.trunk[it], other.trunk[it])),
            collars: [0, 1].map(|it| between(self.collars[it], other.collars[it])),
            arms: [0, 1].map(|it| self.arms[it].toward(&other.arms[it], share)),
            soles: [0, 1].map(|it| self.soles[it].toward(&other.soles[it], share)),
        }
    }

    /// Turns the neck and the head so that the face looks ahead, whatever the back below them does.
    fn look_ahead(&mut self) {
        for _ in 0..3 {
            let way = self.trunk.iter().fold(Quat::IDENTITY, |all, it| all * *it) * Vec3::Z;
            let back = Quat::from_rotation_y(-0.5 * way.x.atan2(way.z)) * Quat::from_rotation_x(0.5 * way.y.asin());
            (NECK..=HEAD).for_each(|bone| self.trunk[bone] = (self.trunk[bone] * back).normalize());
        }
    }

    /// Left and right swapped.
    fn mirrored(&self) -> Self {
        let other = |it: Quat| Quat::from_xyzw(it.x, -it.y, -it.z, it.w);
        let [left, right] = self.collars;
        Self {
            hips: self.hips * vec3(-1.0, 1.0, 1.0),
            trunk: self.trunk.map(other),
            collars: [other(right), other(left)],
            arms: [self.arms[1], self.arms[0]],
            soles: [self.soles[1], self.soles[0]],
        }
    }
}

/// Strides of the same kind, one after the other. After the last one comes the first one again.
#[derive(Clone, Debug)]
pub(super) struct Cycle {
    /// How fast they are, in metres a second, and how long each step is.
    pub speed: f32,
    pub step: f32,
    /// The share of a round that a foot is on the ground for.
    pub stance: f32,
    /// How far ahead of the body the left foot lands, and the right one, in steps.
    lands: [f32; 2],
    strides: usize,
    moments: Vec<Moment>,
    /// What all of them have in common.
    mean: Moment,
}

impl Cycle {
    fn of(rig: &Rig, twin: &Twin, take: usize) -> Option<Self> {
        let film = Film::new(rig, twin, take)?;
        let strides = film.strides();
        let count = strides.len();
        if count == 0 {
            return None;
        }
        let share = 1.0 / count as f32;
        let stance = strides.iter().map(|it| it.stance()).sum::<f32>() * share;
        let long: f32 = strides.iter().map(|it| it.next - it.lands[0]).sum::<f32>() / RATE;
        let far: f32 = strides.iter().map(|it| film.ahead(it.next) - film.ahead(it.lands[0])).sum();
        let speed = far / long;
        let step = 0.5 * far * share;
        let mut moments = Vec::with_capacity(count * MOMENTS);
        let mut lands = [0.0; 2];
        for stride in &strides {
            let level = Level::of(&film, stride, stance);
            lands = [0, 1].map(|side| lands[side] + level.lands[side] * share / step);
            moments.extend((0..MOMENTS).map(|it| it as f32 / MOMENTS as f32).map(|round| film.moment(stride.when(round, stance), Some((&level, round)))));
        }
        let mean = mean(&moments);
        Some(Self { speed, step, stance, lands, strides: count, moments, mean })
    }

    /// The moments before and after somebody has gone round so many times and a share of the next one, and
    /// how far it is from the one to the other. Who begins with the other foot is half a round ahead.
    fn about(&self, (rounds, share): (i32, f32), mirrored: bool) -> ([&Moment; 2], f32) {
        let (strides, count) = (self.strides as i32, self.moments.len());
        let share = share + if mirrored { 0.5 } else { 0.0 };
        let at = (rounds.rem_euclid(strides) as f32 + share).rem_euclid(strides as f32) * MOMENTS as f32;
        ([0, 1].map(|next| &self.moments[(at as usize + next) % count]), at.fract())
    }

    /// How somebody holds themselves who has gone round so many times and a share of the next one. `much` is
    /// how large all of it is, 1 for as large as it was recorded, and `arms` the same for the arms on top of
    /// that. The longer the steps, the lower the hips.
    pub fn at(&self, round: (i32, f32), mirrored: bool, [much, arms]: [f32; 2]) -> Moment {
        let ([from, to], share) = self.about(round, mirrored);
        let now = from.toward(to, share);
        let mut it = self.mean.toward(&now, much);
        it.hips.y = now.hips.y * much;
        it.arms = [0, 1].map(|side| self.mean.arms[side].toward(&now.arms[side], much * arms));
        if mirrored { it.mirrored() } else { it }
    }

    /// How far ahead of the body a foot lands, in steps.
    pub fn lands(&self, side: usize, mirrored: bool) -> f32 {
        self.lands[if mirrored { 1 - side } else { side }]
    }

    /// A foot that has come down so many times, and has gone on by so much of what it does on the ground, or
    /// in the air if it is `up`.
    pub fn sole(&self, side: usize, (steps, share): (i32, f32), up: bool, mirrored: bool) -> Sole {
        let own = if up { self.stance + share * (1.0 - self.stance) } else { share * self.stance };
        let ([from, to], share) = self.about((steps, own + 0.5 * side as f32), mirrored);
        let side = if mirrored { 1 - side } else { side };
        from.soles[side].toward(&to.soles[side], share)
    }
}

/// Somebody who stands there, for as long as that was recorded.
#[derive(Clone, Debug)]
pub(super) struct Standing {
    moments: Vec<Moment>,
}

impl Standing {
    fn of(rig: &Rig, twin: &Twin, take: usize) -> Option<Self> {
        let film = Film::new(rig, twin, take)?;
        let count = (film.count as f32 / RATE * STANDS) as usize;
        let mut moments: Vec<Moment> = (0..count).map(|it| film.moment(it as f32 * RATE / STANDS, None)).collect();
        moments.iter_mut().for_each(Moment::look_ahead);
        Some(Self { moments })
    }

    /// How they do it after some seconds, however long that is.
    pub fn at(&self, seconds: f32, mirrored: bool) -> Moment {
        let find = |seconds: f32| {
            let at = (seconds * STANDS).clamp(0.0, (self.moments.len() - 1) as f32);
            let next = (at as usize + 1).min(self.moments.len() - 1);
            self.moments[at as usize].toward(&self.moments[next], at.fract())
        };
        let round = self.moments.len() as f32 / STANDS - OVER;
        let time = seconds.rem_euclid(round);
        let share = (time / OVER).min(1.0);
        let it = if share < 1.0 { find(time + round).toward(&find(time), share * share * (3.0 - 2.0 * share)) } else { find(time) };
        if mirrored { it.mirrored() } else { it }
    }
}

/// All that everybody in the streets has learned from the player.
#[derive(Clone, Debug)]
pub struct Strides {
    pub(super) walk: Cycle,
    pub(super) run: Cycle,
    stands: Vec<Standing>,
    /// How high the hips of whoever did that are.
    pub(super) hip: f32,
}

/// Whoever has seen nobody walk sets one foot before the other, and holds still otherwise.
impl Default for Strides {
    fn default() -> Self {
        let mean = Moment { hips: Vec3::ZERO, trunk: [Quat::IDENTITY; TRUNK], collars: [Quat::IDENTITY; 2], arms: Default::default(), soles: Default::default() };
        let cycle = |speed: f32, step: f32, stance: f32| {
            let sole = |own: f32| {
                let share = ((own - stance) / (1.0 - stance)).max(0.0);
                let ahead = 2.0 * step * (0.4 * stance - own + ease(0.0, 1.0, share));
                Sole { high: 0.06 * (PI * share).sin(), ahead, ..Sole::default() }
            };
            let round = |it: usize| it as f32 / MOMENTS as f32;
            let moments = (0..MOMENTS).map(|it| Moment { soles: [sole(round(it)), sole((round(it) + 0.5).fract())], ..mean }).collect();
            Cycle { speed, step, stance, lands: [0.8 * stance; 2], strides: 1, moments, mean }
        };
        let stands = vec![Standing { moments: vec![mean; (LONG * STANDS) as usize] }];
        Self { walk: cycle(1.4, 0.75, 0.60), run: cycle(3.6, 1.25, 0.30), stands, hip: 0.93 }
    }
}

impl Strides {
    /// From somebody who knows how to walk, to run and to stand. None if they don't.
    pub fn of(rig: &Rig) -> Option<Self> {
        let twin = Twin::of(rig)?;
        let takes = || rig.moves.takes.iter().enumerate();
        let cycles = takes().filter(|(_, it)| it.kind == Kind::Go && it.circle).filter_map(|(take, _)| Cycle::of(rig, &twin, take));
        let (walks, runs): (Vec<Cycle>, Vec<Cycle>) = cycles.partition(|it| it.speed < RUNS);
        // Those with the most strides, or everybody would do the same with every step.
        let longest = |all: Vec<Cycle>| all.into_iter().max_by_key(|it| it.strides);
        let lasts = |it: &Take| it.kind == Kind::Stand && it.moments.len() as f32 > LONG * RATE;
        let stands: Vec<Standing> = takes().filter(|(_, it)| lasts(it)).filter_map(|(take, _)| Standing::of(rig, &twin, take)).collect();
        let mut all = Self { walk: longest(walks)?, run: longest(runs)?, stands, hip: twin.bones.measures.hip };
        let still = mean(&all.stands.first()?.moments);
        all.relax(&still);
        Some(all)
    }

    /// How somebody stands who goes on for so many seconds with it. `chance` says which way of several.
    pub(super) fn stand(&self, chance: f32, seconds: f32, mirrored: bool) -> Moment {
        self.stands[(chance * self.stands.len() as f32) as usize % self.stands.len()].at(seconds, mirrored)
    }

    /// Fits all of it to others. Their shoulders are at rest as they were modelled, as his are while he
    /// stands. While they walk, their arms are counted from where his own hang closest to the body: there
    /// everybody's hang right beside their own hips, however broad those are.
    fn relax(&mut self, still: &Moment) {
        let mut outs: Vec<f32> = self.walk.moments.iter().flat_map(|it| it.arms.map(|arm| arm.out)).collect();
        outs.sort_by(f32::total_cmp);
        let close = outs[outs.len() / 10];
        let usual = still.collars.map(|it| it.inverse());
        let shoulders = |it: &mut Moment| it.collars = [0, 1].map(|side| usual[side] * it.collars[side]);
        for it in [&mut self.walk, &mut self.run].into_iter().flat_map(|it| it.moments.iter_mut().chain([&mut it.mean])) {
            shoulders(it);
            it.arms.iter_mut().for_each(|arm| arm.out -= close);
        }
        for stand in &mut self.stands {
            let mean = mean(&stand.moments);
            for it in &mut stand.moments {
                *it = mean.toward(it, SWAYS);
                shoulders(it);
                it.arms = [0, 1].map(|side| it.arms[side].plus(&mean.arms[side], -1.0).plus(&HANGS, 1.0));
            }
        }
    }
}

/// What several moments have in common.
fn mean(moments: &[Moment]) -> Moment {
    let mut mean = moments[0];
    for (index, it) in moments.iter().enumerate().skip(1) {
        mean = mean.toward(it, 1.0 / (index + 1) as f32);
    }
    mean
}

/// A take of the player, seen as somebody in the streets.
struct Film<'a> {
    rig: &'a Rig,
    twin: &'a Twin,
    take: usize,
    count: usize,
    circle: bool,
    /// How the bones of the twin are at rest.
    rest: Vec<Joint>,
    /// See [`hand`].
    hands: [[Vec3; 2]; 2],
}

/// When the feet of a stride come down and lift, in moments since the beginning of the take. The left
/// one does first.
struct Stride {
    lands: [f32; 2],
    lifts: [f32; 2],
    next: f32,
}

impl Stride {
    /// The share of it that a foot is on the ground for.
    fn stance(&self) -> f32 {
        let long = self.next - self.lands[0];
        let on = |side: usize| (self.lifts[side] - self.lands[side]).rem_euclid(long) / long;
        0.5 * (on(0) + on(1))
    }

    /// When somebody is so far round who is on the ground with each foot for that share of it.
    fn when(&self, round: f32, stance: f32) -> f32 {
        // The right foot lifts in the first half of a walk, and in the second one of a run.
        let long = self.next - self.lands[0];
        let right = self.lands[0] + (self.lifts[1] - self.lands[0]).rem_euclid(long);
        let mut knots = [(0.0, self.lands[0]), ((stance + 0.5).fract(), right), (0.5, self.lands[1]), (stance, self.lifts[0]), (1.0, self.next)];
        knots.sort_by(|a, b| a.0.total_cmp(&b.0));
        let next = knots.iter().position(|it| it.0 > round).unwrap_or(knots.len() - 1);
        let (a, b) = (knots[next - 1], knots[next]);
        a.1 + (b.1 - a.1) * ((round - a.0) / (b.0 - a.0).max(1e-4)).clamp(0.0, 1.0)
    }
}

/// The place on the ground that goes on evenly with somebody through a stride.
struct Level {
    /// How far ahead it is as the stride begins, and how far it gets with it.
    from: f32,
    far: f32,
    /// How far to the left the middle between both feet is.
    aside: f32,
    /// How far ahead of it each foot lands, in metres.
    lands: [f32; 2],
}

impl Level {
    fn of(film: &Film, stride: &Stride, stance: f32) -> Self {
        let from = film.ahead(stride.lands[0]);
        let far = film.ahead(stride.next) - from;
        // The hips are sometimes ahead of what goes on evenly and sometimes behind it.
        let off = |round: f32| film.ahead(stride.when(round, stance)) - from - far * round;
        let from = from + (0..MOMENTS).map(|it| off(it as f32 / MOMENTS as f32)).sum::<f32>() / MOMENTS as f32;
        let flat = [0, 1].map(|side| {
            // Flat on the ground, a third of the way through its time there.
            let on = (stride.lifts[side] - stride.lands[side]).rem_euclid(stride.next - stride.lands[0]);
            film.flat(side, stride.lands[side] + 0.35 * on)
        });
        Self { from, far, aside: 0.5 * (flat[0].x + flat[1].x), lands: [flat[0].z - from, flat[1].z - from - 0.5 * far] }
    }

    fn ahead(&self, round: f32) -> f32 {
        self.from + self.far * round
    }
}

impl<'a> Film<'a> {
    fn new(rig: &'a Rig, twin: &'a Twin, take: usize) -> Option<Self> {
        let it = &rig.moves.takes[take];
        let at_rest = rig.at_rest();
        let hands = [hand(rig, &at_rest, 0)?, hand(rig, &at_rest, 1)?];
        Some(Self { rig, twin, take, count: it.moments.len(), circle: it.circle, rest: twin.seen(&at_rest), hands })
    }

    /// The time within the take, and how far ahead the rounds before it have led.
    fn within(&self, at: f32) -> (f32, f32) {
        let last = (self.count - 1) as f32;
        if !self.circle {
            return (at.clamp(0.0, last), 0.0);
        }
        let way = |at: f32| self.rig.moves.way(self.take, at).0.z;
        (at.rem_euclid(last), at.div_euclid(last) * (way(last) - way(0.0)))
    }

    /// Where all bones are at a time: in the world of a circle, in which he goes along z, and in his own frame
    /// if he stands.
    fn joints(&self, at: f32) -> Vec<Joint> {
        let (time, led) = self.within(at);
        let pose: Pose = self.rig.moves.at(self.take, time);
        let (place, turn) = self.rig.moves.way(self.take, time);
        let goes = Joint { turn: Quat::from_rotation_y(turn), place: place.with_y(0.0) + Vec3::Z * led };
        let there = if self.circle { goes } else { Joint::IDENTITY };
        self.twin.seen(&self.rig.standing(&pose)).into_iter().map(|it| there.after(it)).collect()
    }

    /// How far ahead the hips are.
    fn ahead(&self, at: f32) -> f32 {
        self.joints(at)[HIPS].place.z
    }

    fn is_down(&self, at: usize, side: usize) -> bool {
        let first = self.rig.moves.takes[self.take].moments.start;
        self.rig.moves.down[first + if self.circle { at % (self.count - 1) } else { at.min(self.count - 1) }][side] != 0
    }

    /// Every stride of a circle, from one landing of the left foot to the next.
    fn strides(&self) -> Vec<Stride> {
        let round = self.count - 1;
        let turns = |side: usize, lands: bool| {
            let changes = move |it: &usize| self.is_down(*it, side) == lands && self.is_down(it + round - 1, side) != lands;
            (0..2 * round + 1).filter(changes).map(|it| it as f32).collect::<Vec<f32>>()
        };
        let (left, right) = (turns(0, true), turns(1, true));
        let lifts = [turns(0, false), turns(1, false)];
        let after = |all: &[f32], at: f32| all.iter().copied().find(|it| *it > at);
        let stride = |pair: &[f32]| {
            let (from, next) = (pair[0], pair[1]);
            let lands = after(&right, from).filter(|it| *it < next)?;
            // Of a walk the right foot is still down as the left one lands.
            let lifts = [after(&lifts[0], from)?, after(&lifts[1], from)?];
            Some(Stride { lands: [from, lands], lifts, next })
        };
        left.windows(2).filter(|it| it[0] < round as f32).filter_map(stride).collect()
    }

    /// How a sole is turned, and where the ankle would be if the foot lay flat there: it rolls over the heel
    /// with the toes up, and over the ball with the heel up. How high that end of it is comes with it.
    fn sole(&self, side: usize, joints: &[Joint]) -> (f32, Vec3) {
        let foot = joints[THIGH[side] + FOOT];
        let level = foot.turn * self.rest[THIGH[side] + FOOT].turn.inverse() * Vec3::Z;
        // A heel comes up behind somebody until the sole looks back and up.
        let tilt = level.y.atan2(level.z);
        (tilt, foot.place - self.twin.bones.measures.rolled(tilt))
    }

    /// Where the ankle would be if the foot lay flat on the ground there.
    fn flat(&self, side: usize, at: f32) -> Vec3 {
        self.sole(side, &self.joints(at)).1
    }

    /// How he holds himself, so far round on the way through a stride or while he stands.
    fn moment(&self, at: f32, goes: Option<(&Level, f32)>) -> Moment {
        let joints = self.joints(at);
        let bones = &self.twin.bones;
        let soles = [0, 1].map(|side| self.sole(side, &joints));
        // Whoever stands upright has the hips that far ahead of the ankles.
        let ankles = 0.5 * (bones.at[THIGH[0] + FOOT] + bones.at[THIGH[1] + FOOT]);
        let place = match goes {
            Some((level, round)) => vec3(level.aside, 0.0, level.ahead(round)),
            None => (0.5 * (soles[0].1 + soles[1].1) + bones.at[HIPS] - ankles).with_y(0.0),
        };
        let turned = |bone: usize, before: usize| (joints[before].turn.inverse() * joints[bone].turn).normalize();
        Moment {
            hips: joints[HIPS].place - place - Vec3::Y * bones.at[HIPS].y,
            trunk: std::array::from_fn(|bone| if bone == HIPS { joints[HIPS].turn.normalize() } else { turned(bone, bone - 1) }),
            collars: SHOULDER.map(|bone| turned(bone, SPINE2)),
            arms: [0, 1].map(|side| self.arm(side, &joints)),
            soles: [0, 1].map(|side| {
                let (tilt, flat) = soles[side];
                let bent = turned(THIGH[side] + TOES, THIGH[side] + FOOT) * Vec3::Z;
                Sole { tilt, toes: bent.y.atan2(bent.z), high: flat.y.max(0.0), ahead: flat.z - place.z }
            }),
        }
    }

    /// How an arm is held against its collar bone.
    fn arm(&self, side: usize, joints: &[Joint]) -> Arm {
        let first = SHOULDER[side];
        let into = joints[first].turn.inverse();
        let [arm, fore, hand] = [ARM, FOREARM, HAND].map(|it| joints[first + it]);
        let [fingers, palm] = self.hands[side].map(|it| into * hand.turn * it);
        Arm::seen(side, [into * (fore.place - arm.place), into * (hand.place - fore.place), fingers], palm)
    }
}

/// Which way the fingers of a hand go at rest, and which way its palm looks.
fn hand(rig: &Rig, rest: &[Joint], side: usize) -> Option<[Vec3; 2]> {
    let name = ["Left", "Right"][side];
    let at = |part: &str| Some(rest[rig.bone(&format!("{name}Hand{part}"))?].place);
    let fingers = (at("Middle1")? - at("")?).normalize_or(Vec3::NEG_Y);
    // The thumb is ahead while a hand hangs, and its palm looks at the thigh.
    let palm = fingers.cross(at("Index1")? - at("Pinky1")?).normalize_or(Vec3::NEG_X) * SIDES[side];
    Some([fingers, palm])
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;
    use crate::crowd::gait::tests::goes;

    /// How the player moves, if the library is there.
    fn player() -> Option<Arc<Rig>> {
        let people = studio_assets::people::open(&studio_assets::library_folder().join("people.pack")).ok()?;
        people.into_iter().next().map(|it| it.rig)
    }

    #[test]
    fn he_walks_runs_and_stands() {
        let Some(rig) = player() else { return };
        let all = Strides::of(&rig).expect("he can walk");
        let (walk, run) = (&all.walk, &all.run);
        assert!((1.2..1.8).contains(&walk.speed) && (0.55..0.65).contains(&walk.stance), "{} m/s, {}", walk.speed, walk.stance);
        assert!((3.5..6.0).contains(&run.speed) && (0.15..0.35).contains(&run.stance), "{} m/s, {}", run.speed, run.stance);
        assert!(walk.strides > 1 && !all.stands.is_empty());
        for cycle in [walk, run] {
            for (side, share) in [(0, 0.2), (0, 0.4), (1, 0.2), (1, 0.4)] {
                let it = cycle.sole(side, (0, share), false, false);
                assert!(it.high < 0.01 && it.tilt.abs() < 0.2, "at {} m/s he stands on {it:?}", cycle.speed);
            }
        }
    }

    #[test]
    fn he_would_walk_and_run_the_same_in_the_streets() {
        let Some(rig) = player() else { return };
        let twin = Twin::of(&rig).expect("he has all the bones");
        let strides = Arc::new(Strides::of(&rig).expect("he can walk"));
        let bones = twin.bones.clone().taught(strides.clone());
        let leg = |joints: &[Joint]| joints[THIGH[0] + FOOT].place - joints[THIGH[0]].place;
        for (cycle, most) in [(&strides.walk, 0.03), (&strides.run, 0.05)] {
            let films = (0..rig.moves.takes.len()).filter_map(|take| Film::new(&rig, &twin, take)).filter(|it| it.circle);
            let strides = films.map(|it| (it.strides(), it)).filter(|(all, _)| all.len() == cycle.strides);
            let near = |(all, film): &(Vec<Stride>, Film)| {
                let (far, long) = all.iter().fold((0.0, 0.0), |(far, long), it| (far + film.ahead(it.next) - film.ahead(it.lands[0]), long + it.next - it.lands[0]));
                (far / long * RATE - cycle.speed).abs() < 1e-3
            };
            let (all, film) = strides.into_iter().find(near).expect("that is where it comes from");
            // On average over all strides, in twenty parts of a round.
            let mut sums = [(Vec3::ZERO, 0.0_f32); 20];
            goes(&bones, cycle.speed, 20.0, |gait, _, placed, time| {
                if time > 1.0 {
                    let sum = &mut sums[(gait.round * 20.0) as usize % 20];
                    *sum = (sum.0 + leg(placed), sum.1 + 1.0);
                }
            });
            for (part, (sum, count)) in sums.into_iter().enumerate() {
                let at = |it: &Stride| leg(&film.joints(it.when((part as f32 + 0.5) / 20.0, cycle.stance)));
                let his = all.iter().map(at).sum::<Vec3>() / all.len() as f32;
                let off = (sum / count - his).with_x(0.0).length();
                assert!(off < most, "his ankle is {off:.3} m from where it was recorded at {part}/20 of {:.1} m/s", cycle.speed);
            }
        }
    }

    #[test]
    fn the_other_way_around_twice_is_the_same_again() {
        let Some(rig) = player() else { return };
        let all = Strides::of(&rig).expect("he can walk");
        let one = all.walk.at((0, 0.3), false, [1.0; 2]);
        let two = one.mirrored().mirrored();
        assert!(one.hips.distance(two.hips) < 1e-5 && one.trunk.iter().zip(&two.trunk).all(|(a, b)| a.angle_between(*b) < 1e-3));
        // Who begins with the other foot does half a round later what others do.
        assert_eq!(all.walk.sole(0, (0, 0.5), true, true), all.walk.sole(1, (0, 0.5), true, false));
    }
}
