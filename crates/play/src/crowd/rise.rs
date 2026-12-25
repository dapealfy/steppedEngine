//! How somebody gets up who has fallen. Whoever lies on their back pulls up their knees,
//! sits up and comes to stand over a squat. Whoever lies on their front pushes the ground
//! away, comes onto all fours and stands up from one knee.
//!
//! A posture is told here by where the hips, the feet and the hands are. Knees and elbows
//! follow from that, so feet and hands stay where they hold on to the ground.

use std::f32::consts::PI;

use glam::{Mat3, Quat, Vec2, Vec3, vec2, vec3};
use studio_assets::people::Joint;
use studio_core::right_of;

use super::bones::*;
use super::gait::{bent, frame_of, turned_out};
use super::streets::{free, room, surface};
use crate::land::Surroundings;
use crate::math::{heading_of, smoothing};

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
    /// How somebody holds themselves whose bones are there.
    pub fn of(placed: &[Joint], level: f32) -> Self {
        let down = Vec3::Y * level;
        // The middle joint lies off the straight line between the others.
        let end = |root: usize, middle: usize, end: usize| {
            let [a, b, c] = [root, middle, end].map(|it| placed[it].place);
            let along = (c - a).normalize_or(Vec3::NEG_Y);
            let off = (b - a) - along * (b - a).dot(along);
            let usual = placed[root].turn * if end >= THIGH[0] { Vec3::Z } else { Vec3::NEG_Z };
            End { at: c - down, turn: placed[end].turn, bends: if off.length() > 0.012 { off.normalize() } else { usual } }
        };
        Self {
            hips: placed[HIPS].place - down,
            pelvis: placed[HIPS].turn,
            chest: placed[SPINE2].turn,
            head: placed[HEAD].turn,
            feet: THIGH.map(|it| end(it, it + SHIN, it + FOOT)),
            hands: SHOULDER.map(|it| end(it + ARM, it + FOREARM, it + HAND)),
            curl: 0.3,
        }
    }

    pub fn toward(&self, other: &Self, share: f32) -> Self {
        Self {
            hips: self.hips.lerp(other.hips, share),
            pelvis: self.pelvis.slerp(other.pelvis, share),
            chest: self.chest.slerp(other.chest, share),
            head: self.head.slerp(other.head, share),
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
        turns[SPINE..=SPINE2].fill(spine);
        let nape = self.chest.inverse() * self.head;
        turns[NECK] = Quat::IDENTITY.slerp(nape, 0.45);
        turns[HEAD] = turns[NECK].inverse() * nape;
        bones.placed(&posture, placed);
        posture
    }

    /// The bones for that, with the ground at `level`.
    pub fn posture(&self, bones: &Bones, level: f32, placed: &mut Vec<Joint>) -> Posture {
        let mut posture = self.trunk(bones, level, placed);
        for side in 0..2 {
            self.leg(bones, side, level, placed, &mut posture.turns);
            self.arm(bones, side, level, placed, &mut posture.turns);
        }
        bones.placed(&posture, placed);
        posture
    }

    fn leg(&self, bones: &Bones, side: usize, level: f32, placed: &[Joint], turns: &mut [Quat]) {
        let [thigh, shin, ankle] = [0, SHIN, FOOT].map(|it| THIGH[side] + it);
        let foot = &self.feet[side];
        let ahead = foot.bends.normalize_or(Vec3::Z);
        let hip = placed[thigh].place;
        let (knee, end) = bent(hip, foot.at + Vec3::Y * level, [bones.measures.thigh, bones.measures.shin], ahead);
        let rest = [bones.at[shin] - bones.at[thigh], bones.at[ankle] - bones.at[shin]];
        let upper = frame_of(knee - hip, ahead) * frame_of(rest[0], Vec3::Z).inverse();
        let lower = frame_of(end - knee, ahead) * frame_of(rest[1], Vec3::Z).inverse();
        turns[thigh] = placed[HIPS].turn.inverse() * upper;
        turns[shin] = upper.inverse() * lower;
        turns[ankle] = lower.inverse() * foot.turn;
    }

    fn arm(&self, bones: &Bones, side: usize, level: f32, placed: &[Joint], turns: &mut [Quat]) {
        let first = SHOULDER[side];
        let [arm, fore, wrist] = [ARM, FOREARM, HAND].map(|it| bones.at[first + it]);
        let (rest, rest_lower) = ((fore - arm).normalize(), (wrist - fore).normalize());
        let hand = &self.hands[side];
        let out = hand.bends.normalize_or(Vec3::NEG_Z);
        let shoulder = placed[first + ARM].place;
        let (elbow, end) = bent(shoulder, hand.at + Vec3::Y * level, [arm.distance(fore), fore.distance(wrist)], out);
        let (upper, lower) = ((elbow - shoulder).normalize_or(Vec3::NEG_Y), (end - elbow).normalize_or(Vec3::NEG_Y));
        // The elbow bends around its hinge, away from where it points.
        let hinge = bones.arms[side].hinge;
        let axis = (out - upper * out.dot(upper)).cross(upper).normalize_or(Vec3::NEG_X);
        // Of an arm that is folded up, that may be the wrong side of the upper arm.
        let folds = upper.dot(lower) < 0.5 && upper.cross(lower).dot(axis) < 0.0;
        let axis = if folds { -axis } else { axis };
        let basis = |along: Vec3, axis: Vec3| Mat3::from_cols(along, axis, along.cross(axis));
        let turned = Quat::from_mat3(&(basis(upper, axis) * basis(rest, hinge).transpose()));
        let angle = upper.cross(lower).dot(axis).atan2(upper.dot(lower)).max(0.0);
        // The arms of the models are bent a little already.
        let usual = bones.arms[side].straight * rest_lower;
        let usual = rest.cross(usual).dot(hinge).atan2(rest.dot(usual));
        let folded = Quat::from_axis_angle(hinge, angle - usual) * bones.arms[side].straight;
        // The forearm takes on most of how the hand is turned around it.
        let wants = (turned * folded).inverse() * hand.turn;
        let twist = 2.0 * wants.xyz().dot(rest_lower).atan2(wants.w);
        let twist = within(crate::math::turn_between(0.0, twist), 1.7);
        let roll = Quat::from_axis_angle(rest_lower, 0.75 * twist);
        let fore_turn = folded * roll;
        turns[first + ARM] = placed[SPINE2].turn.inverse() * turned;
        turns[first + FOREARM] = fore_turn;
        // No wrist bends further than this.
        let left = (turned * fore_turn).inverse() * hand.turn;
        let (axis, angle) = left.normalize().to_axis_angle();
        let angle = crate::math::turn_between(0.0, angle);
        turns[first + HAND] = Quat::from_axis_angle(axis, within(angle, 1.35));
        let palm = vec3(0.0, 0.0, -SIDES[side]);
        turns[first + FINGERS] = Quat::from_axis_angle(palm, 0.85 * self.curl);
        turns[first + TIPS] = Quat::from_axis_angle(palm, self.curl);
    }
}

/// No joint turns further than that. Halfway round it could as well turn the other way: there it
/// doesn't turn at all, so that it never leaps from one side to the other.
fn within(turn: f32, most: f32) -> f32 {
    const HALFWAY: f32 = 0.9;
    turn.clamp(-most, most) * ((PI - turn.abs()) / HALFWAY).clamp(0.0, 1.0)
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
    /// faces a heading, with the ground at `level`. None if there is no room for them.
    pub fn from(around: &Surroundings, lies: &[Joint], (old, faces): (Vec2, f32), level: f32, size: f32) -> Option<Self> {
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
        let ahead = facing * size * if on_the_back { 0.47 } else { 0.16 };
        // On the same side of every wall.
        let low = vec3(old.x, level + 0.45, old.y);
        let clear = |to: &Vec2| {
            let far = to.length();
            let way = to.normalize_or(facing);
            free(around, old + *to, level + 0.15) && room(around, low, vec3(way.x, 0.0, way.y), far) > far - 0.05
        };
        let aside = right_of(facing) * 0.45;
        let place = [ahead, Vec2::ZERO, 1.6 * ahead, aside, -aside, -ahead, 2.0 * aside, -2.0 * aside].into_iter().find(clear)? + old;
        let heading = heading_of(vec3(facing.x, 0.0, facing.y));
        let level = surface(around, vec3(place.x, level + 0.8, place.y)).unwrap_or(level);
        // The same bones as seen from where they will stand.
        let from = Joint { turn, place: vec3(old.x, 0.0, old.y) };
        let back = Quat::from_rotation_y(heading - PI);
        let into = Joint { turn: back, place: back * -vec3(place.x, 0.0, place.y) };
        let lies = lies.iter().map(|it| into.after(from.after(*it))).collect();
        Some(Self { place, heading, level, on_the_back, lies })
    }
}

/// Somebody on their way up.
pub struct Rise {
    /// What they pass through, and when, in seconds from the beginning.
    keys: Vec<(f32, Held)>,
    time: f32,
    shown: Even,
    /// The same with knees and elbows where they are on their way around their limbs.
    seen: Held,
    limbs: Limbs,
    knees: [Swivel; 2],
    elbows: [Swivel; 2],
}

/// Where legs and arms begin, as seen from the hips, and how long both parts of them are.
#[derive(Clone, Copy, Debug)]
struct Limbs {
    hips: [Vec3; 2],
    shoulders: [Vec3; 2],
    legs: [f32; 2],
    arms: [f32; 2],
}

impl Limbs {
    fn of(bones: &Bones) -> Self {
        let from = |bone: usize| bones.at[bone] - bones.at[HIPS];
        let [arm, fore, wrist] = [ARM, FOREARM, HAND].map(|it| bones.at[SHOULDER[0] + it]);
        Self {
            hips: THIGH.map(from),
            shoulders: SHOULDER.map(|it| from(it + ARM)),
            legs: [bones.measures.thigh, bones.measures.shin],
            arms: [arm.distance(fore), fore.distance(wrist)],
        }
    }

    /// A leg and an arm of somebody who holds themselves like that. So far above the ground are the
    /// middles of a knee and of an elbow that lie on it.
    fn at(&self, held: &Held, side: usize) -> [Limb; 2] {
        let [hip, shoulder] = [held.pelvis * self.hips[side], held.chest * self.shoulders[side]].map(|it| held.hips + it);
        [Limb::new(hip, held.feet[side].at, self.legs, 0.05), Limb::new(shoulder, held.hands[side].at, self.arms, 0.035)]
    }
}

/// A leg or an arm from its beginning to its end, around which its knee or its elbow can be.
struct Limb {
    way: Vec3,
    up: Vec3,
    aside: Vec3,
    /// How far from its upper side that may be, if it could be below the ground.
    most: Option<f32>,
}

impl Limb {
    fn new(root: Vec3, end: Vec3, [upper, lower]: [f32; 2], above: f32) -> Self {
        let way = (end - root).normalize_or(Vec3::NEG_Y);
        let away = root.distance(end).clamp((upper - lower).abs() + 0.02, 0.9995 * (upper + lower));
        let along = (upper * upper - lower * lower + away * away) / (2.0 * away);
        let off = (upper * upper - along * along).max(1e-6).sqrt();
        let up = Vec3::Y - way * way.y;
        let rises = up.length();
        let low = (above - root.y - way.y * along) / (off * rises).max(1e-6);
        let up = up.normalize_or(way.any_orthonormal_vector());
        Self { way, up, aside: way.cross(up), most: (low > -1.0).then(|| low.min(1.0).acos()) }
    }

    /// Goes around it from one side to another, by a share of that and no further than `fast`.
    fn turned(&self, from: Vec3, to: Vec3, share: f32, fast: f32) -> Vec3 {
        let across = |it: Vec3| it - self.way * it.dot(self.way);
        let to = across(to).normalize_or(across(from).normalize_or(self.up));
        let from = across(from).normalize_or(to);
        let around = |it: Vec3| it.dot(self.aside).atan2(it.dot(self.up));
        let (now, goal) = match self.most {
            // Only over the top.
            Some(most) => (around(from).clamp(-most, most), around(to).clamp(-most, most)),
            None => (around(from), around(from) + crate::math::turn_between(around(from), around(to))),
        };
        let (sin, cos) = (now + ((goal - now) * share).clamp(-fast, fast)).sin_cos();
        self.up * cos + self.aside * sin
    }
}

/// Where a knee or an elbow points on its way to somewhere else, evened out twice.
#[derive(Clone, Copy, Debug)]
struct Swivel([Vec3; 2]);

impl Swivel {
    fn go_on(&mut self, limb: &Limb, goal: Vec3, share: f32, fast: f32) -> Vec3 {
        self.0[0] = limb.turned(self.0[0], goal, share, 2.0 * fast);
        self.0[1] = limb.turned(self.0[1], self.0[0], share, fast);
        self.0[1]
    }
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

impl Rise {
    /// From how somebody lies to how they stand. Both are told in the frame of where they
    /// will stand. `slow` stretches it.
    pub fn new(bones: &Bones, lies: Held, stands: Held, on_the_back: bool, slow: f32) -> Self {
        let between = if on_the_back { from_the_back(bones, &stands) } else { from_the_front(bones, &stands) };
        let mut keys = vec![(0.0, lies)];
        keys.extend(between.into_iter().map(|(time, held)| (time * slow, held)));
        let last = keys.last().map_or(0.0, |it| it.0);
        keys.push((last + 0.42 * slow, stands));
        let [knees, elbows] = [lies.feet, lies.hands].map(|it| it.map(|end| Swivel([end.bends; 2])));
        Self { keys, time: 0.0, shown: Even::new(lies), seen: lies, limbs: Limbs::of(bones), knees, elbows }
    }

    /// Moves on by `seconds`, and tells how they hold themselves then.
    pub fn update(&mut self, seconds: f32) -> &Held {
        const LAG: f32 = 0.075;
        self.time += seconds;
        let next = self.keys.iter().position(|it| it.0 > self.time).unwrap_or(self.keys.len() - 1).max(1);
        let ((from, a), (to, b)) = (&self.keys[next - 1], &self.keys[next]);
        let goal = a.toward(b, ((self.time - from) / (to - from).max(1e-3)).clamp(0.0, 1.0));
        self.seen = *self.shown.go_on(&goal, LAG, seconds);
        // Knees and elbows can go around so fast, in radians.
        let (share, fast) = (smoothing(seconds, LAG), 12.0 * seconds);
        for side in 0..2 {
            let [leg, arm] = self.limbs.at(&self.seen, side);
            self.seen.feet[side].bends = self.knees[side].go_on(&leg, goal.feet[side].bends, share, fast);
            self.seen.hands[side].bends = self.elbows[side].go_on(&arm, goal.hands[side].bends, share, fast);
        }
        &self.seen
    }

    pub fn is_done(&self) -> bool {
        self.keys.last().is_none_or(|it| self.time > it.0 + 0.30)
    }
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

    /// Whoever a car has knocked down may lie there with their legs and arms in any way.
    #[test]
    fn no_knee_leaps_however_somebody_lies() {
        let path = studio_assets::library_folder().join(studio_assets::crowd::FILE);
        let Ok(wardrobe) = studio_assets::crowd::wardrobe(&path) else { return };
        let bones = Bones::new(&wardrobe.looks(1)[0]);
        let mut placed = Vec::new();
        let mut stands = bones.relaxed();
        bones.placed(&stands, &mut placed);
        let stood = Held::of(&placed, 0.0);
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
            bones.placed(&stands, &mut placed);
            // Nobody lies with their hands or feet in the ground.
            let mut lies = Held::of(&placed, 0.0);
            lies.feet.iter_mut().chain(&mut lies.hands).for_each(|it| it.at.y = it.at.y.max(0.06));
            let mut rise = Rise::new(&bones, lies, stood, on_the_back, 1.0);
            let mut last: Option<Vec<Joint>> = None;
            let mut time = 0.0;
            while !rise.is_done() {
                time += STEP;
                let held = *rise.update(STEP);
                held.posture(&bones, 0.0, &mut placed);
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
