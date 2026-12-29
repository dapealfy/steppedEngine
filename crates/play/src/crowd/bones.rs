//! The bones of people in the street, and how a posture becomes places for them.
//! In their own frame people look along z, with y up and x to the left.

use std::sync::{Arc, LazyLock};

use glam::{Mat3, Mat4, Quat, Vec3, Vec4};
use studio_assets::crowd::Look;
use studio_assets::people::Joint;

use super::strides::Strides;
use crate::limits::Limits;

// The numbers of the bones. Matches `BONES` in scripts/character/crowd/body.py.
pub const HIPS: usize = 0;
pub const SPINE: usize = 1;
pub const SPINE1: usize = 2;
pub const SPINE2: usize = 3;
pub const NECK: usize = 4;
pub const HEAD: usize = 5;
/// The first bones of the arms and the legs, left and right.
pub const SHOULDER: [usize; 2] = [6, 12];
pub const THIGH: [usize; 2] = [18, 22];
/// What follows them, counted from there.
pub const ARM: usize = 1;
pub const FOREARM: usize = 2;
pub const HAND: usize = 3;
pub const FINGERS: usize = 4;
pub const TIPS: usize = 5;
pub const SHIN: usize = 1;
pub const FOOT: usize = 2;
pub const TOES: usize = 3;
/// A tail or long hair, and behind that the ribs of a skirt.
pub const SWING: usize = 26;
pub const RIBS: usize = 27;

/// How far the middle of a fist lies from the knuckles: towards the tips of the fingers, towards the thumb,
/// and out of the palm.
const FIST: Vec3 = Vec3::new(0.002, -0.006, 0.030);

/// Left is 1 along x, right is -1.
pub const SIDES: [f32; 2] = [1.0, -1.0];

/// How somebody holds themselves: how far their hips have moved, and how every bone is
/// turned against the one it hangs on, away from how they stand relaxed.
#[derive(Clone, Debug)]
pub struct Posture {
    pub hips: Vec3,
    pub turns: Vec<Quat>,
}

/// The lengths of a body that walking needs.
#[derive(Clone, Copy, Debug)]
pub struct Measures {
    /// Half the distance between the hips' joints, and how high they are.
    pub half: f32,
    pub hip: f32,
    pub thigh: f32,
    pub shin: f32,
    /// How high the ankle is above the ground, and how far the heel is behind it and
    /// the ball of the foot ahead.
    pub ankle: f32,
    pub heel: f32,
    pub ball: f32,
    /// Compared to somebody 1.75 m tall.
    pub scale: f32,
}

impl Measures {
    /// Where the ankle is above the ground of a foot that is tilted, with the toes up or down below 0: it rolls
    /// over the heel or over the ball.
    pub fn rolled(&self, tilt: f32) -> Vec3 {
        let pivot = Vec3::Z * if tilt > 0.0 { -self.heel } else { self.ball };
        pivot + Quat::from_rotation_x(-tilt) * (Vec3::Y * self.ankle - pivot)
    }
}

/// The bones of a look, ready to be posed.
#[derive(Clone, Debug)]
pub struct Bones {
    parents: Vec<Option<usize>>,
    pub at: Vec<Vec3>,
    pub measures: Measures,
    pub arms: [Hanging; 2],
    pub limits: Limits,
    /// How they walk, run and stand.
    pub(super) strides: Arc<Strides>,
}

/// Of those who have learned nothing from anybody.
static STIFF: LazyLock<Arc<Strides>> = LazyLock::new(Default::default);

/// How an arm hangs beside the body, compared to how it was modelled.
#[derive(Clone, Copy, Debug)]
pub struct Hanging {
    /// The axis of the elbow, and what makes the lower arm bend around that alone.
    pub hinge: Vec3,
    pub straight: Quat,
    /// How far the upper arm is lowered to the side for the hand to hang beside the
    /// thigh: less for broad hips, so that nobody reaches into their own.
    pub lowered: f32,
    /// How far ahead the upper arm goes and how far the elbow is bent of an arm that hangs, in radians.
    pub ahead: f32,
    pub bends: f32,
}

/// The axis of the elbow of somebody who stands relaxed with shoulder, elbow and wrist there, and
/// what makes the lower arm bend around that alone.
pub fn elbow([arm, fore, hand]: [Vec3; 3]) -> (Vec3, Quat) {
    let (upper, lower) = ((fore - arm).normalize(), (hand - fore).normalize());
    let hinge = (Vec3::NEG_X + upper * upper.x).normalize();
    (hinge, Quat::from_rotation_arc(lower, (lower - hinge * lower.dot(hinge)).normalize()))
}

impl Bones {
    pub fn new(look: &Look) -> Self {
        let (at, parents) = look.bones.iter().map(|it| (it.at, it.parent)).unzip();
        Self::of(at, parents, look.tall, look.wide)
    }

    /// Those of somebody who stands relaxed with their bones at these places, in the order
    /// above, and is so tall and half as broad as that where their hands hang.
    pub fn of(at: Vec<Vec3>, parents: Vec<Option<usize>>, tall: f32, wide: f32) -> Self {
        let [hip, knee, ankle, ball] = [0, SHIN, FOOT, TOES].map(|it| at[THIGH[0] + it]);
        let scale = tall / 1.75;
        let arms = [0, 1].map(|side| {
            let [arm, fore, hand] = [ARM, FOREARM, HAND].map(|part| at[SHOULDER[side] + part]);
            let upper = (fore - arm).normalize();
            let (hinge, straight) = elbow([arm, fore, hand]);
            // The hand hangs right beside the hips and what is worn there.
            let wide = wide + 0.028 * scale - arm.x.abs();
            let long = arm.distance(fore) + fore.distance(hand);
            let hangs = (wide / long).clamp(0.06, 0.26).asin();
            let rests = (upper.x * SIDES[side]).atan2(-upper.y);
            let lower = straight * (hand - fore).normalize();
            let (ahead, bends) = (upper.z.atan2(-upper.y), upper.cross(lower).dot(hinge).atan2(upper.dot(lower)));
            Hanging { hinge, straight, lowered: rests - hangs, ahead, bends }
        });
        Self {
            parents,
            measures: Measures {
                half: hip.x.abs(),
                hip: hip.y,
                thigh: hip.distance(knee),
                shin: knee.distance(ankle),
                ankle: ankle.y,
                heel: 0.052 * scale,
                ball: (ball - ankle).with_y(0.0).length(),
                scale,
            },
            limits: Limits::crowd(&at),
            at,
            arms,
            strides: STIFF.clone(),
        }
    }

    /// The same for somebody who walks, runs and stands like that.
    pub fn taught(self, strides: Arc<Strides>) -> Self {
        Self { strides, ..self }
    }

    /// The same for somebody who sits on the ground with crossed legs with ease.
    pub fn supple(self) -> Self {
        Self { limits: self.limits.supple(&self.at), ..self }
    }

    pub fn count(&self) -> usize {
        self.at.len()
    }

    /// Standing relaxed.
    pub fn relaxed(&self) -> Posture {
        Posture { hips: Vec3::ZERO, turns: vec![Quat::IDENTITY; self.count()] }
    }

    /// Where all bones are in a posture, in the person's frame.
    pub fn placed(&self, posture: &Posture, placed: &mut Vec<Joint>) {
        placed.clear();
        for index in 0..self.count() {
            placed.push(self.joint(index, posture, placed));
        }
    }

    /// How the left fist (0) or the right one (1) lies in the frame of `placed`: something in it runs along y,
    /// past the thumb, z leads out of the palm, and the origin is its middle.
    pub fn fist(&self, placed: &[Joint], side: usize) -> Option<Mat4> {
        let it = placed.get(SHOULDER[side] + HAND)?.after(self.fist_at_rest(side));
        Some(Mat4::from_rotation_translation(it.turn, it.place))
    }

    /// Where the hand is whose fist lies there and is turned like that.
    pub fn hand_of(&self, side: usize, fist: Joint) -> Joint {
        let rest = self.fist_at_rest(side);
        let turn = fist.turn * rest.turn.inverse();
        Joint { turn, place: fist.place - turn * rest.place }
    }

    /// A fist as seen from its hand, which hangs down with the palm at the thigh and the thumb ahead.
    fn fist_at_rest(&self, side: usize) -> Joint {
        let hand = SHOULDER[side] + HAND;
        let knuckles = self.at[hand + 1] - self.at[hand];
        let fingers = knuckles.normalize_or(Vec3::NEG_Y);
        let palm = Vec3::NEG_X * SIDES[side];
        let out = palm.reject_from_normalized(fingers).normalize_or(palm);
        let thumb = out.cross(fingers) * SIDES[side];
        let place = knuckles + (fingers * FIST.x + thumb * FIST.y + out * FIST.z) * self.measures.scale;
        Joint { turn: Quat::from_mat3(&Mat3::from_cols(thumb.cross(out), thumb, out)), place }
    }

    /// How somebody is bent whose bones are there.
    pub fn bent(&self, placed: &[Joint]) -> Posture {
        let against = |(index, it): (usize, &Joint)| self.parents[index].map_or(it.turn, |parent| (placed[parent].turn.inverse() * it.turn).normalize());
        Posture { hips: placed[HIPS].place - self.at[HIPS], turns: placed.iter().enumerate().map(against).collect() }
    }

    /// `share` of the way from one posture to another one. Every joint goes there by itself, and so
    /// none of them ever goes further than in both.
    pub fn between(&self, from: &Posture, to: &Posture, share: f32) -> Posture {
        let turns = from.turns.iter().zip(&to.turns).enumerate().map(|(bone, (from, to))| self.limits.between(bone, [*from, *to], share));
        Posture { hips: from.hips.lerp(to.hips, share), turns: turns.collect() }
    }

    /// Places a bone and all that follow it anew, after some of their turns changed.
    pub fn place_again(&self, from: usize, posture: &Posture, placed: &mut [Joint]) {
        for index in from..self.count() {
            placed[index] = self.joint(index, posture, placed);
        }
    }

    fn joint(&self, index: usize, posture: &Posture, placed: &[Joint]) -> Joint {
        let turn = posture.turns[index];
        match self.parents[index] {
            Some(parent) => placed[parent].after(Joint { turn, place: self.at[index] - self.at[parent] }),
            None => Joint { turn, place: self.at[index] + posture.hips },
        }
    }

    /// How a bone has moved since they stood relaxed.
    pub fn moved(&self, placed: &[Joint], bones: &mut Vec<[Vec4; 2]>) {
        bones.extend(placed.iter().zip(&self.at).map(|(it, &at)| {
            it.after(Joint { turn: Quat::IDENTITY, place: -at }).dual()
        }));
    }
}
