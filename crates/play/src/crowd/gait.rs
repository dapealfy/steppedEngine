//! How people in the street walk and stand. Nothing of it was recorded: the feet stay
//! where they touch the ground until it is time to lift them, and roll from the heel
//! over the ball to the toes. Hips, back, arms and head follow them the way that
//! measured walks do. So nobody slides, whatever their speed and however they turn.
//!
//! The gait goes round once for every two steps. It begins as the left heel touches
//! the ground; the right one does so half a round later.

use std::f32::consts::{PI, TAU};

use glam::{Quat, Vec2, Vec3, vec2, vec3};
use studio_assets::people::Joint;

use super::bones::*;
use super::gesture::{Arm, Gesture};
use crate::math::{smoothing, turn_between, way_of};

/// The share of a round that a foot is on the ground for, walking and running. Whoever
/// runs has both feet in the air in between.
const STANCE: [f32; 2] = [0.62, 0.36];
/// People begin to run at about this many metres a second, and do nothing else a little
/// above that.
const TROT: f32 = 2.05;
const RUN: f32 = 2.9;
/// The furthest that hips sink for both feet to reach the ground, in metres. A foot that
/// is further away has to make a step.
const DEEPEST: f32 = 0.075;
/// How far a foot is tilted as it goes round, in degrees with the toes up. It begins
/// as the heel touches the ground.
const TILT: [(f32, f32); 13] = [
    (0.0, 19.0),
    (0.045, 9.0),
    (0.09, 0.0),
    (0.36, 0.0),
    (0.43, -5.0),
    (0.52, -24.0),
    (0.59, -48.0),
    (0.64, -58.0),
    (0.71, -46.0),
    (0.80, -14.0),
    (0.88, 10.0),
    (0.95, 20.0),
    (1.0, 19.0),
];
/// The same for running. The heel comes up almost to the seat.
const KICK: [(f32, f32); 12] = [
    (0.0, 7.0),
    (0.05, 0.0),
    (0.17, 0.0),
    (0.24, -14.0),
    (0.31, -40.0),
    (0.36, -58.0),
    (0.46, -88.0),
    (0.58, -96.0),
    (0.70, -66.0),
    (0.82, -20.0),
    (0.93, 7.0),
    (1.0, 7.0),
];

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
    /// While it is in the air: where it left the ground, and since how much of its way.
    from: Vec3,
    from_heading: f32,
    lifted: bool,
    /// The share of a step that is only there to stand better.
    shuffle: f32,
    /// Radians, with the toes up.
    tilt: f32,
    /// How high the ball of the foot is.
    high: f32,
}

#[derive(Clone, Debug)]
pub struct Gait {
    pub manner: Manner,
    feet: [Foot; 2],
    /// How far round they are, from 0 to 1.
    pub round: f32,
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
    /// On which leg they rest while they stand, from -1 on the right to 1 on the left.
    rests: f32,
    pub posture: Posture,
}

impl Gait {
    pub fn new(bones: &Bones, manner: Manner, steering: &Steering, ground: impl Fn(Vec2) -> f32) -> Self {
        let mut gait = Self {
            manner,
            feet: Default::default(),
            round: manner.seed.fract(),
            walks: f32::from(steering.speed > 0.2),
            walking: steering.speed > 0.2,
            runs: running(steering.speed),
            ground: ground(steering.place),
            sunk: 0.0,
            gaze: Vec2::ZERO,
            time: manner.seed * 37.0,
            rests: 0.0,
            posture: bones.relaxed(),
        };
        for side in 0..2 {
            let own = (gait.round + 0.5 * side as f32).fract();
            let step = gait.step(steering.speed, bones);
            // As if they had been walking all along.
            let ahead = if gait.walking { step * (gait.stance() - 0.12 - 2.0 * own.min(gait.stance())) } else { 0.0 };
            let (place, heading) = gait.home(bones, side, steering, ahead);
            let place = vec3(place.x, ground(place), place.y);
            gait.feet[side] = Foot { place, heading, from: place, from_heading: heading, ..Foot::default() };
            gait.feet[side].lifted = gait.walking && own > gait.stance();
        }
        gait
    }

    /// The share of a round that a foot is on the ground for right now.
    fn stance(&self) -> f32 {
        STANCE[0] + (STANCE[1] - STANCE[0]) * self.runs
    }

    /// How long a step is at a speed. People take longer and quicker steps alike, and
    /// whoever runs takes mostly longer ones.
    fn step(&self, speed: f32, bones: &Bones) -> f32 {
        let speed = speed.max(0.0);
        let (walk, run) = ((0.39 * speed).sqrt(), speed / (2.6 + 0.1 * speed));
        ((walk + (run - walk) * self.runs) * self.manner.steps * bones.measures.scale.sqrt()).max(0.22)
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
            self.round = (self.stance() - 0.5 * first as f32).rem_euclid(1.0);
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
            self.round = (self.round + rate * seconds).fract();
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
        let rests = (self.time * 0.11 + self.manner.seed * 9.0).sin();
        self.rests = (rests * 2.6).clamp(-1.0, 1.0) * (1.0 - self.walks);
        self.pose(bones, steering, speed, step, gesture, seconds, placed);
    }

    /// Feet go round while their owner walks.
    fn walk(&mut self, bones: &Bones, steering: &Steering, step: f32, rate: f32, ground: &impl Fn(Vec2) -> f32) {
        let (strong, stance, runs) = (self.strong(step), self.stance(), self.runs);
        let velocity = steering.velocity();
        let goes = velocity.length() > 0.12;
        for side in 0..2 {
            let own = (self.round + 0.5 * side as f32).fract();
            let up = own > stance;
            let mut foot = self.feet[side];
            if up && !foot.lifted {
                foot.lifted = true;
                (foot.from, foot.from_heading) = (foot.place, foot.heading);
            }
            if up {
                // It will come down where the body needs it then.
                let left = (1.0 - own) / rate;
                let half_way = way_of(steering.heading + 0.5 * steering.turning * left);
                let there = Steering {
                    place: steering.place + (vec2(half_way.x, half_way.z) * steering.speed + steering.drift) * left,
                    heading: steering.heading + steering.turning * left,
                    ..*steering
                };
                let ahead = if goes { (stance - 0.12) * step + 0.02 } else { 0.0 };
                let (to, heading) = self.home(bones, side, &there, ahead);
                let share = (own - stance) / (1.0 - stance);
                let moved = share * share * (3.0 - 2.0 * share);
                let from = vec2(foot.from.x, foot.from.z);
                let at = from.lerp(to, moved);
                let high = ground(to);
                foot.place = vec3(at.x, foot.from.y + (high - foot.from.y) * (moved * 1.4).min(1.0), at.y);
                foot.heading = foot.from_heading + turn_between(foot.from_heading, heading) * moved;
                // The ball swings through low, and is up as the heel comes down.
                let swings = strong * 0.058 * (PI * share).sin().max(0.0).powf(0.8);
                let kicks = 0.10 * step.min(1.7) * (PI * share.powf(0.85)).sin().max(0.0);
                foot.high = swings + (kicks - swings) * runs;
            } else {
                foot.lifted = false;
                foot.high = 0.0;
            }
            // One curve belongs to the walk and one to the run, whatever is in between.
            let (stands, other) = (own / stance, (own - stance) / (1.0 - stance));
            let on = |own: f32| if up { own + other * (1.0 - own) } else { stands * own };
            let (tilt, kick) = (along(&TILT, on(STANCE[0])) * strong, along(&KICK, on(STANCE[1])));
            foot.tilt = (tilt + (kick - tilt) * runs).to_radians();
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
                if share >= 1.0 {
                    foot.shuffle = 0.0;
                }
            } else {
                let settled = smoothing(seconds, 0.08);
                foot.high -= foot.high * settled;
                foot.tilt -= foot.tilt * settled;
            }
        }
    }

    /// How large all movements are for steps of a length: 1 for those of a brisk walk.
    fn strong(&self, step: f32) -> f32 {
        (step / 0.70).clamp(0.25, 1.15)
    }

    #[allow(clippy::too_many_arguments)]
    fn pose(
        &mut self,
        bones: &Bones,
        steering: &Steering,
        speed: f32,
        step: f32,
        gesture: &Gesture,
        seconds: f32,
        placed: &mut Vec<Joint>,
    ) {
        let manner = self.manner;
        let walks = self.walks;
        let runs = self.runs * walks;
        let strong = self.strong(step) * walks;
        let wave = |round: f32| (TAU * (self.round - round)).cos();
        let degrees = |x: f32, y: f32, z: f32| {
            Quat::from_rotation_y(y.to_radians()) * Quat::from_rotation_x(x.to_radians()) * Quat::from_rotation_z(z.to_radians())
        };
        let slow = |speed: f32, seed: f32| (self.time * speed + manner.seed * seed).sin();

        // The pelvis: ahead on the side of the leg that is, lower on the side of the one
        // that swings, and over the one that stands.
        let rests = self.rests;
        let yaw = -4.5 * strong * manner.hips.sqrt() * wave(0.0);
        let roll = 3.2 * strong * manner.hips * wave(0.17) + 3.6 * rests;
        let hips = &mut self.posture.hips;
        hips.x = (0.019 * strong * wave(0.30) + 0.034 * rests) * bones.measures.scale;
        hips.z = 0.010 * strong * (2.0 * TAU * (self.round - 0.10)).cos() + 0.008 * slow(0.37, 3.0) * (1.0 - walks);
        // Highest over a straight leg, lowest with both feet on the ground. Whoever runs
        // is highest in the air, and lowest over a leg that bends.
        let walked = 0.021 * strong * strong * (2.0 * TAU * (self.round - 0.30)).cos();
        let ran = (0.034 * (2.0 * TAU * (self.round - 0.43)).cos() - 0.034) * bones.measures.scale;
        let bob = walked + (ran - walked) * runs;
        hips.y = bob - 0.016 * strong * (1.0 - runs) - 0.010 * rests.abs() + self.ground - self.sunk;
        // They lean into the run, further the faster they get.
        let into = runs * (4.0 + 1.3 * speed.min(6.0));
        let tilt = 1.5 * walks + 0.55 * into;
        let turns = &mut self.posture.turns;
        turns[HIPS] = degrees(tilt, yaw, roll);

        // The chest turns against it, stays upright, and breathes.
        let breath = slow(1.45, 1.0);
        let swings = (4.6 + 4.0 * runs) * strong * manner.arms.sqrt() * wave(0.02);
        let against = -yaw + swings + gesture.turn.to_degrees();
        let upright = -roll * 1.12 - 1.4 * rests;
        let bend = manner.lean * walks + manner.slouch + gesture.bend.to_degrees() + into - tilt;
        turns[SPINE] = degrees(0.40 * bend, 0.30 * against, 0.42 * upright);
        turns[SPINE1] = degrees(0.35 * bend - 0.3 * breath, 0.35 * against, 0.34 * upright);
        turns[SPINE2] = degrees(0.25 * bend - 0.6 * breath, 0.35 * against, 0.24 * upright);
        // The head stays level, and looks where it wants to.
        let gaze = self.gaze + gesture.gaze + vec2(0.02 * slow(0.71, 5.0), 0.015 * slow(0.53, 7.0));
        let aside = gaze.x.clamp(-1.25, 1.25).to_degrees() - swings - gesture.turn.to_degrees();
        let nod = -gaze.y.clamp(-0.9, 0.7).to_degrees() - 0.55 * bend - 0.75 * runs * tilt - 0.6 * walked * (1.0 - runs) * 40.0;
        turns[NECK] = degrees(0.45 * nod, 0.40 * aside, -0.4 * gesture.tilt.to_degrees());
        turns[HEAD] = degrees(0.55 * nod, 0.60 * aside, -0.6 * gesture.tilt.to_degrees());

        // Arms swing against the legs, a little late, and bend more as they come forward.
        for side in 0..2 {
            let left = SIDES[side];
            let swing = -left * wave(0.03);
            let much = strong * manner.arms;
            let hang = Arm {
                ahead: (-1.5 + 16.0 * much * swing - 1.5 * much).to_radians() + 0.02 * slow(0.61, 2.0 + side as f32),
                out: (1.0 * slow(0.43, 4.0 + side as f32) + 1.5 * much).to_radians(),
                twist: 0.10,
                elbow: (-2.0 + 7.0 * walks + 10.0 * much * -left * wave(0.08)).to_radians(),
                roll: 0.35,
                wrist: 0.02 - 0.10 * much * -left * wave(0.16),
                curl: 0.05 + 0.05 * slow(0.29, 6.0 + side as f32),
            };
            // Bent at a right angle, from the hip to the height of the chest.
            let pumps = Arm {
                ahead: 0.02 + 0.66 * swing * manner.arms.clamp(0.8, 1.15),
                out: 0.16,
                twist: 0.30 + 0.16 * swing,
                elbow: 1.50 + 0.26 * swing,
                roll: 0.10,
                wrist: 0.05,
                curl: 0.80,
            };
            let hang = hang.toward(&pumps, runs);
            let (own, share) = gesture.arms[side];
            let arm = hang.toward(&own, share);
            arm.pose(bones, side, turns);
            // Shoulders go along.
            let lift = 0.05 * (arm.out + 0.2).max(0.0) + 0.10 * (arm.ahead - 0.9).max(0.0);
            let reach = 0.05 * swing * much;
            turns[SHOULDER[side]] =
                Quat::from_rotation_y(-left * reach) * Quat::from_rotation_z(left * (lift - 0.010 * (1.0 + breath)));
        }
        turns[SWING..].fill(Quat::IDENTITY);
        bones.placed(&self.posture, placed);
        self.stand(bones, steering, seconds, placed);
    }

    /// Bends the legs so that each foot is where it should be.
    fn stand(&mut self, bones: &Bones, steering: &Steering, seconds: f32, placed: &mut [Joint]) {
        let measures = &bones.measures;
        let back = Quat::from_rotation_y(steering.heading - PI);
        let mut lacks = 0.0_f32;
        for (side, foot) in self.feet.iter().enumerate() {
            let left = SIDES[side];
            let [thigh, shin, ankle, toes] = [0, SHIN, FOOT, TOES].map(|it| THIGH[side] + it);
            // The foot in the person's frame, flat on the ground.
            let flat = back * (foot.place - vec3(steering.place.x, 0.0, steering.place.y));
            let level = Quat::from_rotation_y(-turn_between(steering.heading, foot.heading));
            // It rolls over the heel with the toes up, and over the ball with the heel up.
            let pivot = if foot.tilt > 0.0 { vec3(0.0, 0.0, -measures.heel) } else { vec3(0.0, 0.0, measures.ball) };
            let tilted = Quat::from_rotation_x(-foot.tilt);
            let up = vec3(0.0, measures.ankle, 0.0);
            let target = flat + level * (pivot + tilted * (up - pivot)) + Vec3::Y * foot.high;
            let hip = placed[thigh].place;
            let longest = 0.997 * (measures.thigh + measures.shin);
            let (across, down) = (vec2(target.x - hip.x, target.z - hip.z).length(), hip.y - target.y);
            let deepest = (longest * longest - across * across).max(0.01).sqrt();
            // A leg that swings may be a little too short, one that stands may not.
            lacks = lacks.max((down - deepest) * if foot.lifted { 0.6 * (1.0 - self.runs) } else { 1.0 });
            // Knees point where the feet do, and hips a little less so.
            let facing = level * Quat::from_rotation_y(left * (-0.02 + 0.05 * (1.0 - self.walks))) * Vec3::Z;
            let (knee, target) = bent(hip, target, [measures.thigh, measures.shin], facing);
            let turns = &mut self.posture.turns;
            let rest = [bones.at[shin] - bones.at[thigh], bones.at[ankle] - bones.at[shin]];
            // From how the leg hangs at rest to how it is now, with the knee kept ahead.
            let upper = frame_of(knee - hip, facing) * frame_of(rest[0], Vec3::Z).inverse();
            let lower = frame_of(target - knee, facing) * frame_of(rest[1], Vec3::Z).inverse();
            let sole = level * tilted * turned_out(bones, side).inverse();
            turns[thigh] = placed[HIPS].turn.inverse() * upper;
            turns[shin] = upper.inverse() * lower;
            turns[ankle] = lower.inverse() * sole;
            // Toes stay on the ground while the heel is up.
            turns[toes] = Quat::from_rotation_x(-(-foot.tilt - 0.05).clamp(0.0, 0.75) * if foot.lifted { 0.6 } else { 1.0 });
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

/// How far the toes already point outwards at rest.
pub(super) fn turned_out(bones: &Bones, side: usize) -> Quat {
    let [ankle, toes] = [FOOT, TOES].map(|it| bones.at[THIGH[side] + it]);
    let way = toes - ankle;
    Quat::from_rotation_y(way.x.atan2(way.z))
}

/// Turns y against `down` and z as far towards `ahead` as that allows.
pub(super) fn frame_of(down: Vec3, ahead: Vec3) -> Quat {
    let y = -down.normalize_or(Vec3::NEG_Y);
    let z = (ahead - y * ahead.dot(y)).normalize_or(Vec3::Z);
    Quat::from_mat3(&glam::Mat3::from_cols(y.cross(z), y, z))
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

/// A value on a smooth curve through points that go round and round. The first one is
/// at 0, and the last one is the same again, at 1.
fn along(points: &[(f32, f32)], at: f32) -> f32 {
    let last = points.len() - 1;
    let next = (1..last).find(|&it| points[it].0 > at).unwrap_or(last) as isize;
    // Any point, however many rounds away.
    let point = |index: isize| {
        let (rounds, own) = (index.div_euclid(last as isize), index.rem_euclid(last as isize));
        (points[own as usize].0 + rounds as f32, points[own as usize].1)
    };
    let [a, b, c, d] = [next - 2, next - 1, next, next + 1].map(point);
    let wide = c.0 - b.0;
    // Slopes that never overshoot (Fritsch and Carlson, 1980).
    let slope = |p: (f32, f32), q: (f32, f32)| (q.1 - p.1) / (q.0 - p.0);
    let mean = |p: f32, q: f32| if p * q <= 0.0 { 0.0 } else { 2.0 * p * q / (p + q) };
    let (m, n) = (mean(slope(a, b), slope(b, c)) * wide, mean(slope(b, c), slope(c, d)) * wide);
    let t = (at - b.0) / wide;
    let (t2, t3) = (t * t, t * t * t);
    (2.0 * t3 - 3.0 * t2 + 1.0) * b.1 + (t3 - 2.0 * t2 + t) * m + (3.0 * t2 - 2.0 * t3) * c.1 + (t3 - t2) * n
}
