//! How people in the street walk, run and stand. How they hold themselves was recorded with the
//! player, see [`Strides`](super::strides::Strides). Where their feet go is found out with every step:
//! they stay where they touch the ground until it is time to lift them, and come down where the
//! body will need them. So nobody slides, whatever their speed and however they turn.
//!
//! The gait goes round once for every two steps. It begins as the left heel touches
//! the ground; the right one does so half a round later.

use std::f32::consts::{PI, TAU};

use glam::{Mat3, Quat, Vec2, Vec3, vec2, vec3};
use studio_assets::people::Joint;

use super::bones::*;
use super::gesture::{Arm, Gesture};
use super::rise::{End, Held};
use super::strides::{Cycle, Moment};
use crate::door::ease;
use crate::limits::leg_turned;
use crate::math::{smoothing, turn_between, way_of};

/// People begin to run at about this many metres a second, and do nothing else a little
/// above that.
const TROT: f32 = 2.05;
const RUN: f32 = 2.9;
/// The furthest that hips sink for both feet to reach the ground, in metres. A foot that
/// is further away has to make a step.
const DEEPEST: f32 = 0.075;
/// Radians that a heel on the ground comes up further than it was recorded, for a leg that would be too
/// short otherwise.
const RISES: f32 = 0.45;
/// Degrees that the back of whoever was recorded leans forwards as they walk, compared to somebody
/// who does that upright.
const LEANS: f32 = 2.5;

/// What makes the walk of one person differ from that of another.
#[derive(Clone, Copy, Debug)]
pub struct Manner {
    /// How fast they like to walk, in metres a second.
    pub pace: f32,
    /// How long their steps are for their speed. 1 is average, like all of the following.
    pub steps: f32,
    pub arms: f32,
    pub hips: f32,
    /// Degrees that they lean forwards, and that their back is bent.
    pub lean: f32,
    pub slouch: f32,
    /// How far apart their feet are, in metres, and how far they point outwards.
    pub width: f32,
    pub toes: f32,
    /// Where in their own slow movements they are, so that no two are alike.
    pub seed: f32,
}

impl Manner {
    /// Half of them do with the left side what the others do with the right one.
    fn is_mirrored(&self) -> bool {
        (self.seed * 53.0).fract() < 0.5
    }
}

impl Default for Manner {
    fn default() -> Self {
        Self { pace: 1.3, steps: 1.0, arms: 1.0, hips: 1.0, lean: 2.5, slouch: 0.0, width: 0.045, toes: 6.0, seed: 0.0 }
    }
}

/// Where somebody goes, as whoever steers them wants it.
#[derive(Clone, Copy, Debug, Default)]
pub struct Steering {
    /// Where the body is, east and south, how fast it goes and where it faces.
    pub place: Vec2,
    pub speed: f32,
    pub heading: f32,
    /// How fast it turns, in radians a second.
    pub turning: f32,
    /// How fast it goes otherwise: aside, or backwards, or because somebody pushes it.
    pub drift: Vec2,
    /// Where they look: radians to the left of where they face, and up.
    pub gaze: Vec2,
}

impl Steering {
    /// How the body moves all in all, in metres a second.
    pub fn velocity(&self) -> Vec2 {
        let way = way_of(self.heading);
        vec2(way.x, way.z) * self.speed + self.drift
    }
}

/// One foot. `place` is the ground below the ankle while the foot is flat on it.
#[derive(Clone, Copy, Debug, Default)]
struct Foot {
    place: Vec3,
    heading: f32,
    /// While it is in the air: where it left the ground, and where the body was then.
    from: Vec3,
    from_heading: f32,
    left: Vec2,
    lifted: bool,
    /// The share of a step that is only there to stand better.
    shuffle: f32,
    /// Radians, with the toes up, and how far those are bent up themselves.
    tilt: f32,
    toes: f32,
    /// How high the ball of the foot is.
    high: f32,
    /// 1 while they push themselves off with it and it leaves the ground, and 0 when it carries them.
    pushes: f32,
    /// How much further its heel is up than it was recorded, in radians, because the leg would be too short.
    rises: f32,
}

#[derive(Clone, Debug)]
pub struct Gait {
    pub manner: Manner,
    feet: [Foot; 2],
    /// How far round they are, from 0 to 1, and how often they have been.
    pub round: f32,
    rounds: i32,
    /// 1 while they walk, 0 while they stand, and in between shortly.
    walks: f32,
    walking: bool,
    /// The same for running, against walking.
    runs: f32,
    /// How high the ground below them is, evened out.
    ground: f32,
    /// How far the hips had to sink for both feet to reach the ground.
    sunk: f32,
    gaze: Vec2,
    /// Seconds since they came here.
    time: f32,
    pub posture: Posture,
}

impl Gait {
    pub fn new(bones: &Bones, manner: Manner, steering: &Steering, ground: impl Fn(Vec2) -> f32) -> Self {
        let mut gait = Self {
            manner,
            feet: Default::default(),
            round: manner.seed.fract(),
            rounds: (manner.seed * 311.0) as i32,
            walks: f32::from(steering.speed > 0.2),
            walking: steering.speed > 0.2,
            runs: running(steering.speed),
            ground: ground(steering.place),
            sunk: 0.0,
            gaze: Vec2::ZERO,
            time: manner.seed * 370.0,
            posture: bones.relaxed(),
        };
        let step = gait.step(steering.speed, bones);
        let stance = gait.stance(bones, step);
        for side in 0..2 {
            let own = (gait.round + 0.5 * side as f32).fract();
            // As if they had been walking all along.
            let ahead = if gait.walking { gait.lands(bones, step, side) - 2.0 * step * own.min(stance) } else { 0.0 };
            let (place, heading) = gait.home(bones, side, steering, ahead);
            let place = vec3(place.x, ground(place), place.y);
            gait.feet[side] = Foot { place, heading, from: place, from_heading: heading, left: steering.place, ..Foot::default() };
            gait.feet[side].lifted = gait.walking && own > stance;
        }
        gait
    }

    /// What lies between walking and running as they go right now.
    fn between(&self, walk: f32, run: f32) -> f32 {
        walk + (run - walk) * self.runs
    }

    /// The share of a round that a foot is on the ground for right now, with steps of that length. It lifts
    /// the earlier the longer they are for somebody's legs: those reach no further.
    fn stance(&self, bones: &Bones, step: f32) -> f32 {
        let of = |cycle: &Cycle| cycle.stance / (step / (cycle.step * size(bones))).max(1.0);
        self.between(of(&bones.strides.walk), of(&bones.strides.run))
    }

    /// How far ahead of the body a foot comes down.
    fn lands(&self, bones: &Bones, step: f32, side: usize) -> f32 {
        let [walk, run] = [&bones.strides.walk, &bones.strides.run].map(|it| it.lands(side, self.manner.is_mirrored()));
        self.between(walk, run) * step + bones.at[HIPS].z
    }

    /// How long a step is at a speed. People take longer and quicker steps alike, and
    /// whoever runs takes mostly longer ones. Short legs take shorter and quicker ones.
    fn step(&self, speed: f32, bones: &Bones) -> f32 {
        let speed = speed.max(0.0);
        let (walk, run) = (&bones.strides.walk, &bones.strides.run);
        let runs = speed / (run.speed / run.step + 0.1 * (speed - run.speed));
        (self.between(walk.step * (speed / walk.speed).sqrt(), runs) * self.manner.steps * size(bones).powf(0.75)).max(0.22)
    }

    /// Where the ankle belongs, so far ahead of the body.
    fn home(&self, bones: &Bones, side: usize, steering: &Steering, ahead: f32) -> (Vec2, f32) {
        let left = SIDES[side];
        let (width, toes) = if self.walking {
            // Whoever runs sets one foot almost in front of the other.
            (self.manner.width * (1.0 - 0.45 * self.runs), self.manner.toes * (1.0 - 0.5 * self.runs))
        } else {
            (bones.measures.half * (0.95 + 0.25 * (self.manner.seed * 5.3).fract()), self.manner.toes + 6.0)
        };
        let way = way_of(steering.heading);
        // The body's left.
        let aside = vec2(way.z, -way.x);
        let goes = steering.velocity().normalize_or(vec2(way.x, way.z));
        (steering.place + goes * ahead + aside * left * width, steering.heading - left * toes.to_radians())
    }

    /// Moves on by `seconds`, and poses the bones. `ground` tells how high the ground is.
    pub fn update(
        &mut self,
        bones: &Bones,
        steering: &Steering,
        gesture: &Gesture,
        ground: impl Fn(Vec2) -> f32,
        seconds: f32,
        placed: &mut Vec<Joint>,
    ) {
        self.time += seconds;
        let speed = steering.velocity().length();
        // Whoever starts to run does so with the first step.
        self.runs += (running(speed) - self.runs) * smoothing(seconds, if self.walks < 0.5 { 0.03 } else { 0.10 });
        let step = self.step(speed, bones);
        let walking = speed > 0.12;
        if walking && !self.walking {
            // The foot that is further behind goes first.
            let way = steering.velocity();
            let ahead = |foot: &Foot| (vec2(foot.place.x, foot.place.z) - steering.place).dot(way);
            let first = usize::from(ahead(&self.feet[1]) < ahead(&self.feet[0]));
            self.round = (self.stance(bones, step) - 0.5 * first as f32).rem_euclid(1.0);
            self.feet.iter_mut().for_each(|it| it.shuffle = 0.0);
            self.walking = true;
        }
        if self.walking {
            // Even whoever stops finishes the step they have begun.
            let mut rate = (speed / (2.0 * step)).max(if walking { 0.45 } else { 0.95 });
            // A foot that the body has left behind comes along at once.
            let far = self.feet.iter().filter(|it| !it.lifted).map(|it| vec2(it.place.x, it.place.z).distance(steering.place));
            let far = far.fold(0.0, f32::max) / (0.62 * step + 0.12);
            rate *= far.clamp(1.0, 2.2);
            let round = self.round + rate * seconds;
            (self.round, self.rounds) = (round.fract(), self.rounds.wrapping_add(round as i32));
            self.walk(bones, steering, step, rate, &ground);
            if !walking && self.feet.iter().all(|it| !it.lifted) {
                self.walking = false;
            }
        } else {
            self.shuffle(bones, steering, &ground, seconds);
        }
        self.walks += (f32::from(walking) - self.walks) * smoothing(seconds, 0.22);
        // The body stands as high as the lower foot lets it, and follows gently.
        let low = self.feet[0].place.y.min(self.feet[1].place.y);
        let mean = 0.5 * (self.feet[0].place.y + self.feet[1].place.y);
        let below = low.max(mean - 0.12);
        self.ground += (below - self.ground).clamp(-0.6, 0.6) * smoothing(seconds, 0.12);
        self.gaze += (steering.gaze - self.gaze) * smoothing(seconds, 0.25);
        self.pose(bones, step, gesture, placed);
        self.stand(bones, steering, seconds, placed);
    }

    /// Feet go round while their owner walks.
    fn walk(&mut self, bones: &Bones, steering: &Steering, step: f32, rate: f32, ground: &impl Fn(Vec2) -> f32) {
        let strides = &bones.strides;
        let (stance, mirrored) = (self.stance(bones, step), self.manner.is_mirrored());
        let velocity = steering.velocity();
        let goes = velocity.length() > 0.12;
        for side in 0..2 {
            let own = (self.round + 0.5 * side as f32).fract();
            let up = own > stance;
            // How often it has come down, and how much of its time there or in the air is over.
            let steps = self.rounds - i32::from(side == 1 && self.round < 0.5);
            let share = if up { (own - stance) / (1.0 - stance) } else { own / stance };
            let sole = |share: f32| {
                let of = |cycle: &Cycle| cycle.sole(side, (steps, share), up, mirrored).times(much(bones, cycle, step));
                of(&strides.walk).toward(&of(&strides.run), self.runs)
            };
            let seen = sole(share);
            let mut foot = self.feet[side];
            if up && !foot.lifted {
                foot.lifted = true;
                (foot.from, foot.from_heading) = (foot.place, foot.heading);
                foot.left = steering.place - velocity * (own - stance) / rate;
            }
            if up {
                // It goes along with the body, and comes down where that needs it.
                let left = (1.0 - own) / rate;
                let there = Steering { heading: steering.heading + steering.turning * left, ..*steering };
                let (to, heading) = self.home(bones, side, &there, if goes { self.lands(bones, step, side) } else { 0.0 });
                let from = vec2(foot.from.x, foot.from.z) + steering.place - foot.left;
                let moved = ease(0.0, 1.0, share);
                // How far it is from the way between both, like the foot of whoever was recorded.
                let [first, last] = [0.0, 1.0].map(|it| sole(it).ahead);
                let off = (seen.ahead - first - (last - first) * moved) * size(bones);
                let at = from.lerp(to, moved) + velocity.normalize_or_zero() * off;
                foot.place = vec3(at.x, foot.from.y + (ground(to) - foot.from.y) * (moved * 1.4).min(1.0), at.y);
                foot.heading = foot.from_heading + turn_between(foot.from_heading, heading) * moved;
            } else {
                foot.lifted = false;
            }
            foot.high = seen.high * size(bones);
            foot.pushes = if up { 1.0 - ease(0.6, 0.95, share) } else { ease(0.55, 1.0, share) };
            (foot.tilt, foot.toes) = (seen.tilt, seen.toes);
            self.feet[side] = foot;
        }
    }

    /// Whoever stands sets their feet right, one after the other.
    fn shuffle(&mut self, bones: &Bones, steering: &Steering, ground: &impl Fn(Vec2) -> f32, seconds: f32) {
        for side in 0..2 {
            let (to, heading) = self.home(bones, side, steering, 0.0);
            let other_stands = self.feet[1 - side].shuffle == 0.0;
            let foot = &mut self.feet[side];
            let away = vec2(foot.place.x, foot.place.z).distance(to);
            if foot.shuffle == 0.0 && other_stands && (away > 0.07 || turn_between(foot.heading, heading).abs() > 0.4) {
                foot.shuffle = 1e-3;
                (foot.from, foot.from_heading) = (foot.place, foot.heading);
            }
            if foot.shuffle > 0.0 {
                // Quicker for whoever would fall over otherwise.
                foot.shuffle = (foot.shuffle + seconds / (0.46 - 0.24 * (away / 0.35).min(1.0))).min(1.0);
                let share = foot.shuffle;
                let moved = share * share * (3.0 - 2.0 * share);
                let at = vec2(foot.from.x, foot.from.z).lerp(to, moved);
                foot.place = vec3(at.x, foot.from.y + (ground(to) - foot.from.y) * moved, at.y);
                foot.heading = foot.from_heading + turn_between(foot.from_heading, heading) * moved;
                foot.high = 0.035 * (PI * share).sin();
                foot.tilt = -0.42 * (PI * share).sin() * (1.0 - share);
                foot.toes = -foot.tilt;
                if share >= 1.0 {
                    foot.shuffle = 0.0;
                }
            } else {
                let settled = smoothing(seconds, 0.08);
                foot.high -= foot.high * settled;
                foot.tilt -= foot.tilt * settled;
                foot.toes -= foot.toes * settled;
            }
        }
    }

    /// How the player would hold himself in their place, who takes steps of that length.
    fn learned(&self, bones: &Bones, step: f32) -> Moment {
        let strides = &bones.strides;
        let (round, mirrored, arms) = ((self.rounds, self.round), self.manner.is_mirrored(), self.manner.arms);
        let of = |cycle: &Cycle, arms: f32| cycle.at(round, mirrored, [much(bones, cycle, step), arms]);
        let stands = strides.stand((self.manner.seed * 29.0).fract(), self.time, mirrored);
        if self.walks < 1e-3 {
            return stands;
        }
        let mut goes = of(&strides.walk, arms);
        if self.runs > 1e-3 {
            goes = goes.toward(&of(&strides.run, arms.clamp(0.8, 1.15)), self.runs);
        }
        // Whoever strolls holds themselves almost like somebody who stands.
        stands.toward(&goes, self.walks * much(bones, &strides.walk, step).min(1.0).sqrt())
    }

    /// Turns all bones but those of the legs.
    fn pose(&mut self, bones: &Bones, step: f32, gesture: &Gesture, placed: &mut Vec<Joint>) {
        let (manner, walks, runs) = (self.manner, self.walks, self.runs * self.walks);
        let it = self.learned(bones, step);
        let degrees = |x: f32, y: f32, z: f32| {
            Quat::from_rotation_y(y.to_radians()) * Quat::from_rotation_x(x.to_radians()) * Quat::from_rotation_z(z.to_radians())
        };
        let slow = |speed: f32, seed: f32| (self.time * speed + manner.seed * seed).sin();

        // Some sway their hips more than he does. What is above them does not go along.
        let sways = 0.55 + 0.45 * manner.hips;
        let sway = vec3(1.0, sways, sways);
        let pelvis = Quat::from_scaled_axis(it.trunk[HIPS].to_scaled_axis() * sway);
        self.posture.hips = it.hips * vec3(sways, 1.0, 1.0) * size(bones) + Vec3::Y * (self.ground - self.sunk - gesture.knees);

        let turn = gesture.turn.to_degrees();
        let bend = (manner.lean - LEANS) * walks + manner.slouch + gesture.bend.to_degrees();
        let turns = &mut self.posture.turns;
        turns[HIPS] = pelvis;
        turns[SPINE] = pelvis.inverse() * it.trunk[HIPS] * it.trunk[SPINE] * degrees(0.40 * bend, 0.30 * turn, 0.0);
        turns[SPINE1] = it.trunk[SPINE1] * degrees(0.35 * bend, 0.35 * turn, 0.0);
        turns[SPINE2] = it.trunk[SPINE2] * degrees(0.25 * bend, 0.35 * turn, 0.0);
        // The head looks where it wants to.
        let gaze = self.gaze + gesture.gaze + vec2(0.02 * slow(0.71, 5.0), 0.015 * slow(0.53, 7.0));
        let aside = gaze.x.clamp(-1.25, 1.25).to_degrees() - turn;
        let nod = -gaze.y.clamp(-0.9, 0.7).to_degrees() - 0.55 * bend;
        let tilt = gesture.tilt.to_degrees();
        turns[NECK] = it.trunk[NECK] * degrees(0.45 * nod, 0.40 * aside, -0.4 * tilt);
        turns[HEAD] = it.trunk[HEAD] * degrees(0.55 * nod, 0.60 * aside, -0.6 * tilt);

        for side in 0..2 {
            let (seen, hanging) = (it.arms[side], bones.arms[side]);
            // Hands hang loosely, and whoever runs makes fists.
            let curl = 0.16 + 0.10 * walks + 0.54 * runs + 0.05 * slow(0.29, 6.0 + side as f32);
            let hang = Arm { ahead: seen.ahead - hanging.ahead, elbow: seen.elbow - hanging.bends, curl, ..seen };
            let (own, share) = gesture.arms[side];
            hang.toward(&own, share).pose(bones, side, turns);
            if side == 1 {
                turns[SHOULDER[side] + HAND] *= Quat::from_rotation_x(gesture.tips);
            }
            // Shoulders go along with an arm that is raised.
            let lift = share * (0.05 * (own.out + 0.2).max(0.0) + 0.10 * (own.ahead - 0.9).max(0.0));
            turns[SHOULDER[side]] = it.collars[side].slerp(Quat::IDENTITY, share) * Quat::from_rotation_z(SIDES[side] * lift);
        }
        turns[SWING..].fill(Quat::IDENTITY);
        bones.limits.hold(turns);
        bones.placed(&self.posture, placed);
        if gesture.aims > 0.0 {
            // Nobody holds it quite still.
            let shakes = vec2(0.004 * (TAU * self.round).cos() + 0.005 * slow(1.7, 1.0), 0.006 * slow(1.3, 3.0) + 0.003 * slow(1.45, 1.0));
            self.aim(bones, gesture.aims, gaze + shakes, placed);
        }
    }

    /// Lays both hands around a pistol in front of the eyes, however long somebody's arms are, and points it
    /// where they look.
    fn aim(&mut self, bones: &Bones, much: f32, gaze: Vec2, placed: &mut [Joint]) {
        let size = bones.measures.scale;
        let look = Quat::from_rotation_y(gaze.x) * Quat::from_rotation_x(-gaze.y);
        let shoulders = SHOULDER.map(|it| placed[it + ARM].place);
        // The sights are that much above the fist, and as high as the eyes.
        let eyes = placed[HEAD].place + placed[HEAD].turn * vec3(0.0, 0.095, 0.0) * size;
        let middle = (0.5 * (shoulders[0] + shoulders[1])).with_y(eyes.y) - look * vec3(0.010, 0.080, 0.0) * size;
        // Thumbs are up and palms look at each other. The left hand lies around the fingers of the right one.
        let palm = |side: usize| Quat::from_mat3(&Mat3::from_cols(Vec3::Z * SIDES[side], Vec3::Y, Vec3::NEG_X * SIDES[side]));
        let right = bones.hand_of(1, Joint { turn: look * palm(1), place: middle });
        // As far ahead as the right arm reaches with a little bend in it: with more of one its wrist would
        // have to bend further down than it can, and the muzzle would point above what they look at.
        let (way, off) = (look * Vec3::Z, right.place - shoulders[1]);
        let long = 0.985 * (bones.at[SHOULDER[1] + ARM].distance(bones.at[SHOULDER[1] + FOREARM]) + bones.at[SHOULDER[1] + FOREARM].distance(bones.at[SHOULDER[1] + HAND]));
        let ahead = way * ((off.dot(way).powi(2) - off.length_squared() + long * long).max(0.0).sqrt() - off.dot(way));
        let around = look * Quat::from_rotation_y(-0.50) * Quat::from_rotation_x(0.45) * palm(0);
        let left = bones.hand_of(0, Joint { turn: around, place: middle + look * vec3(0.018, -0.018, 0.012) * size });
        let mut held = Held::of(bones, placed, 0.0);
        held.hands = [left, right].map(|it| End { at: it.place + ahead, turn: it.turn, bends: Vec3::ZERO });
        for side in 0..2 {
            held.hands[side].bends = look * vec3(0.55 * SIDES[side], -1.0, -0.10);
            for (bone, turn) in held.grips(bones, side, 0.0, placed) {
                // Those of others hang from shoulders that are not raised.
                let raised = if bone == SHOULDER[side] + ARM { placed[SHOULDER[side]].turn.inverse() * placed[SPINE2].turn } else { Quat::IDENTITY };
                self.posture.turns[bone] = self.posture.turns[bone].slerp(raised * turn, much);
            }
        }
        bones.place_again(SHOULDER[0], &self.posture, placed);
    }

    /// Bends the legs so that each foot is where it should be.
    fn stand(&mut self, bones: &Bones, steering: &Steering, seconds: f32, placed: &mut [Joint]) {
        let measures = &bones.measures;
        let back = Quat::from_rotation_y(steering.heading - PI);
        let mut lacks = f32::MIN;
        for (side, foot) in self.feet.iter_mut().enumerate() {
            let left = SIDES[side];
            let [thigh, shin, ankle, toes] = [0, SHIN, FOOT, TOES].map(|it| THIGH[side] + it);
            // The foot in the person's frame, flat on the ground.
            let flat = back * (foot.place - vec3(steering.place.x, 0.0, steering.place.y));
            let level = Quat::from_rotation_y(-turn_between(steering.heading, foot.heading));
            let hip = placed[thigh].place;
            let longest = 0.997 * (measures.thigh + measures.shin);
            let ankle_at = |tilt: f32| flat + level * measures.rolled(tilt) + Vec3::Y * foot.high;
            // Whoever pushes themselves off has the leg almost straight, but no knee snaps.
            let away = ankle_at(foot.tilt).distance(hip);
            let reach = away.min(longest) + (stretched(away, longest) - away.min(longest)) * foot.pushes;
            if foot.lifted {
                foot.rises -= foot.rises * smoothing(seconds, 0.05);
            } else {
                // The heel of a leg that is too short comes up further.
                foot.rises = 0.0;
                for _ in 0..3 {
                    let far = |rises: f32| ankle_at(foot.tilt - rises).distance(hip);
                    let (over, nearer) = (far(foot.rises) - reach, (far(foot.rises) - far(foot.rises + 0.02)) / 0.02);
                    if over <= 1e-4 || nearer <= 0.02 || foot.tilt > 0.0 {
                        break;
                    }
                    foot.rises = (foot.rises + over / nearer.max(0.04)).min(RISES);
                }
            }
            let tilt = foot.tilt - foot.rises;
            let tilted = Quat::from_rotation_x(-tilt);
            let mut target = ankle_at(tilt);
            if foot.lifted {
                target = hip + (target - hip).clamp_length_max(reach);
            }
            let (across, down) = (vec2(target.x - hip.x, target.z - hip.z).length(), hip.y - target.y);
            let deepest = (longest * longest - across * across).max(0.01).sqrt();
            // A leg that swings may be a little too short, one that stands may not.
            if !foot.lifted {
                lacks = lacks.max(down - deepest);
            }
            // Knees point where the feet do, and hips a little less so.
            let facing = level * Quat::from_rotation_y(left * (-0.02 + 0.05 * (1.0 - self.walks))) * Vec3::Z;
            let (knee, target) = bent(hip, target, [measures.thigh, measures.shin], facing);
            let turns = &mut self.posture.turns;
            let rest = [bones.at[shin] - bones.at[thigh], bones.at[ankle] - bones.at[shin]];
            // From how the leg hangs at rest to how it is now, with the knee kept ahead.
            let [upper, lower] = [(rest[0], knee - hip), (rest[1], target - knee)].map(|(rest, now)| leg_turned(rest, now, target - hip, facing));
            let sole = level * tilted * turned_out(bones, side).inverse();
            for (bone, turn) in [(thigh, placed[HIPS].turn.inverse() * upper), (shin, upper.inverse() * lower), (ankle, lower.inverse() * sole)] {
                turns[bone] = bones.limits.held(bone, turn);
            }
            // Toes stay on the ground however far the heel comes up.
            turns[toes] = Quat::from_rotation_x(-(foot.toes + foot.rises).clamp(-0.3, 0.9));
        }
        bones.place_again(THIGH[0], &self.posture, placed);
        // What was missing this time will not be missing the next.
        let wish = (self.sunk + lacks).max(0.0);
        let quick = if lacks > 0.0 { smoothing(seconds, 0.02) } else { smoothing(seconds, 0.25) };
        let wish = if lacks > 0.0 { wish } else { (self.sunk + lacks.max(-0.05)).max(0.0) };
        self.sunk = (self.sunk + (wish - self.sunk) * quick).min(DEEPEST);
    }

    /// Where the head is in the world, for whoever wants to look at it.
    pub fn eyes(&self, bones: &Bones, steering: &Steering) -> Vec3 {
        vec3(steering.place.x, self.ground + bones.at[HEAD].y + 0.08, steering.place.y)
    }

    /// How high the ground is that they stand on.
    pub fn level(&self) -> f32 {
        self.ground
    }

    /// Which foot has just come down, and where, if one has since the round was `before`.
    pub fn stepped(&self, before: f32) -> Option<Vec3> {
        if !self.walking {
            return None;
        }
        let wrapped = self.round < before;
        if wrapped {
            return Some(self.feet[0].place);
        }
        (before < 0.5 && self.round >= 0.5).then(|| self.feet[1].place)
    }
}

/// How much of a run there is in going at a speed.
fn running(speed: f32) -> f32 {
    let share = ((speed - TROT) / (RUN - TROT)).clamp(0.0, 1.0);
    share * share * (3.0 - 2.0 * share)
}

/// How large everything is that belongs to a cycle for somebody who takes steps of a length: 1 for as
/// large as it was recorded.
fn much(bones: &Bones, cycle: &Cycle, step: f32) -> f32 {
    (step / (cycle.step * size(bones))).clamp(0.25, 1.15)
}

/// How large somebody is, compared to whoever was recorded.
fn size(bones: &Bones) -> f32 {
    bones.measures.hip / bones.strides.hip
}

/// How far a leg is stretched that reaches for something so far away: the closer that is to its whole length,
/// the slower it gets there.
fn stretched(away: f32, longest: f32) -> f32 {
    let bent = 0.94 * longest;
    if away < bent { away } else { bent + (longest - bent) * ((away - bent) / (longest - bent)).tanh() }
}

/// How far the toes already point outwards at rest.
pub(super) fn turned_out(bones: &Bones, side: usize) -> Quat {
    let [ankle, toes] = [FOOT, TOES].map(|it| bones.at[THIGH[side] + it]);
    let way = toes - ankle;
    Quat::from_rotation_y(way.x.atan2(way.z))
}

/// Where the knee is between a hip and an ankle, and where the ankle is if the leg is
/// too short.
pub fn bent(hip: Vec3, ankle: Vec3, [thigh, shin]: [f32; 2], ahead: Vec3) -> (Vec3, Vec3) {
    let longest = 0.9995 * (thigh + shin);
    let way = (ankle - hip).normalize_or(Vec3::NEG_Y);
    let away = hip.distance(ankle).clamp((thigh - shin).abs() + 0.02, longest);
    let along = (thigh * thigh - shin * shin + away * away) / (2.0 * away);
    let pole = (ahead - way * ahead.dot(way)).normalize_or(Vec3::Z);
    let knee = hip + way * along + pole * (thigh * thigh - along * along).max(0.0).sqrt();
    (knee, hip + way * away)
}

#[cfg(test)]
pub(super) mod tests {
    use std::sync::Arc;

    use super::*;
    use crate::STEP;
    use crate::crowd::Strides;

    /// Some of the library, who have learned from the player how to walk.
    fn learners() -> Vec<(String, Bones)> {
        let library = studio_assets::library_folder();
        let Ok(people) = studio_assets::people::open(&library.join("people.pack")) else { return Vec::new() };
        let Ok(wardrobe) = studio_assets::crowd::wardrobe(&library.join(studio_assets::crowd::FILE)) else { return Vec::new() };
        let strides = Arc::new(Strides::of(&people[0].rig).expect("he can walk"));
        wardrobe.looks(1).into_iter().step_by(23).map(|look| (look.name.clone(), Bones::new(&look).taught(strides.clone()))).collect()
    }

    /// Lets somebody go north for some seconds, and shows every step of it.
    pub(in crate::crowd) fn goes(bones: &Bones, speed: f32, seconds: f32, mut look: impl FnMut(&Gait, &Steering, &[Joint], f32)) {
        let mut steering = Steering { speed, ..Steering::default() };
        let mut gait = Gait::new(bones, Manner { seed: 0.37, ..Manner::default() }, &steering, |_| 0.0);
        let mut placed = Vec::new();
        for step in 0..(seconds / STEP) as usize {
            steering.place += steering.velocity() * STEP;
            gait.update(bones, &steering, &Gesture::default(), |_| 0.0, STEP, &mut placed);
            look(&gait, &steering, &placed, step as f32 * STEP);
        }
    }

    #[test]
    fn joints_go_as_far_as_his_and_no_further() {
        for (name, bones) in learners() {
            for speed in [0.0, 0.7, 1.3, 1.6, 2.4, 3.5, 4.5] {
                goes(&bones, speed, 5.0, |gait, _, _, time| {
                    for (bone, turn) in gait.posture.turns.iter().enumerate() {
                        let over = bones.limits.beyond(bone, *turn).map_or(0.0, |it| it.into_iter().fold(0.0, f32::max));
                        assert!(over < 0.5, "bone {bone} of {name} is {over:.1} degrees too far at {speed} m/s after {time:.2} s");
                    }
                });
            }
        }
    }

    #[test]
    fn feet_stay_where_they_come_down_and_hips_where_they_are() {
        for (name, bones) in learners() {
            for speed in [0.7, 1.3, 2.4, 3.5, 4.5] {
                let mut stood = [None::<Vec2>; 2];
                goes(&bones, speed, 5.0, |gait, steering, placed, time| {
                    assert!(gait.sunk < 0.03, "{name} walks with bent knees at {speed} m/s: {:.3}", gait.sunk);
                    for (side, foot) in gait.feet.iter().enumerate() {
                        // North is ahead of them.
                        let ankle = placed[THIGH[side] + FOOT].place;
                        let there = steering.place - vec2(ankle.x, ankle.z);
                        let flat = !foot.lifted && foot.tilt.abs() + foot.rises < 0.02 && time > 0.5;
                        stood[side] = flat.then(|| stood[side].unwrap_or(there));
                        let slid = stood[side].map_or(0.0, |it| it.distance(there));
                        assert!(slid < 0.012, "{name} slides {slid:.3} m at {speed} m/s after {time:.2} s");
                    }
                });
            }
        }
    }

    #[test]
    fn nobody_moves_in_jerks() {
        for (name, bones) in learners() {
            // He changes how fast a joint turns by up to 14 radians a second from one frame to the next, and
            // whoever runs for their life pushes themselves off harder.
            for (speed, most) in [(0.0, 3.0), (0.7, 10.0), (1.3, 20.0), (1.6, 28.0), (2.4, 20.0), (3.5, 20.0), (4.5, 60.0)] {
                let (mut before, mut spins): (Vec<Quat>, Vec<Vec3>) = Default::default();
                goes(&bones, speed, 5.0, |gait, _, _, time| {
                    let now: Vec<Vec3> = before.iter().zip(&gait.posture.turns).map(|(a, b)| (a.inverse() * *b).to_scaled_axis() / STEP).collect();
                    for (bone, jolt) in now.iter().zip(&spins).map(|(a, b)| a.distance(*b)).enumerate().filter(|_| time > 0.2) {
                        assert!(jolt < most, "bone {bone} of {name} jerks by {jolt:.0} at {speed} m/s after {time:.2} s");
                    }
                    (before, spins) = (gait.posture.turns.clone(), now);
                });
            }
        }
    }

    #[test]
    fn whoever_has_seen_nobody_walk_sets_one_foot_before_the_other() {
        for (name, bones) in learners().into_iter().step_by(4) {
            let bones = bones.taught(Arc::default());
            for speed in [1.3, 3.5] {
                let mut steps = [0; 2];
                let mut up = [false; 2];
                goes(&bones, speed, 5.0, |gait, _, _, _| {
                    for side in 0..2 {
                        steps[side] += usize::from(up[side] && !gait.feet[side].lifted);
                        up[side] = gait.feet[side].lifted;
                    }
                });
                assert!(steps[0].abs_diff(steps[1]) <= 1 && steps[0] >= 4, "{name} makes {steps:?} steps at {speed} m/s");
            }
        }
    }
}
