//! The bones of people in the street, and how a posture becomes places for them.
//! In their own frame people look along z, with y up and x to the left.

use glam::{Quat, Vec3, Vec4};
use studio_assets::crowd::Look;
use studio_assets::people::Joint;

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

/// The bones of a look, ready to be posed.
#[derive(Clone, Debug)]
pub struct Bones {
    parents: Vec<Option<usize>>,
    pub at: Vec<Vec3>,
    pub measures: Measures,
    pub arms: [Hanging; 2],
}

/// How an arm hangs beside the body, compared to how it was modelled.
#[derive(Clone, Copy, Debug)]
pub struct Hanging {
    /// The axis of the elbow, and what makes the lower arm bend around that alone.
    pub hinge: Vec3,
    pub straight: Quat,
    /// How far the upper arm is lowered to the side for the hand to hang beside the
    /// thigh: less for broad hips, so that nobody reaches into their own.
    pub lowered: f32,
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
            let (upper, lower) = ((fore - arm).normalize(), (hand - fore).normalize());
            let hinge = (Vec3::NEG_X + upper * upper.x).normalize();
            let straight = Quat::from_rotation_arc(lower, (lower - hinge * lower.dot(hinge)).normalize());
            // The hand hangs right beside the hips and what is worn there.
            let wide = wide + 0.028 * scale - arm.x.abs();
            let long = arm.distance(fore) + fore.distance(hand);
            let hangs = (wide / long).clamp(0.06, 0.26).asin();
            let rests = (upper.x * SIDES[side]).atan2(-upper.y);
            Hanging { hinge, straight, lowered: rests - hangs }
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
            at,
            arms,
        }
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
