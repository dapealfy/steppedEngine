//! What people did in front of cameras, carried over to somebody's bones by
//! scripts/character/capture.py: walking, turning, stopping, jumping and standing
//! around, for sixty moments of each second.

use std::ops::Range;

use bytemuck::{Pod, Zeroable};
use glam::{Quat, Vec3};
use serde::{Deserialize, Serialize};

use super::{Bone, Joint, Posture};

/// Moments in a second.
pub const RATE: f32 = 60.0;

/// What a take is good for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    /// Getting somewhere, and stopping there.
    Go,
    /// A jump, with what comes before and after it.
    Leap,
    /// Standing around.
    Stand,
    /// What one does with one's hands meanwhile.
    Act,
}

/// Where somebody is over the ground, and how far they have turned to the left.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Pod, Zeroable)]
pub struct Way {
    pub place: [f32; 3],
    pub turn: f32,
}

/// Something that somebody has in a hand during a take, and how it lies there.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Held {
    pub name: String,
    /// The bone that it goes along with.
    pub bone: usize,
    /// Its middle in the frame of that bone. It is as long as its y goes, and shows its
    /// front along z.
    pub turn: Quat,
    pub place: Vec3,
    /// The first and the last moment, counted from the first one of the take.
    pub moments: [usize; 2],
}

/// A piece of a recording.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Take {
    pub name: String,
    pub kind: Kind,
    /// Its last moment is the first one again, only further on, so that it never ends.
    pub circle: bool,
    /// Which of all moments are its own.
    pub moments: Range<usize>,
    /// Which of those are in the air.
    pub air: Option<Range<usize>>,
    /// Moments on which something else hangs, by name, counted from its first one.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub marks: Vec<(String, usize)>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub holds: Vec<Held>,
    /// How the bones are turned that don't move, and which ones do.
    pub(super) still: Vec<Quat>,
    pub(super) moving: Vec<u8>,
    /// Where their turns begin among all.
    pub(super) first: usize,
}

/// All takes, moment by moment.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Moves {
    pub takes: Vec<Take>,
    pub ways: Vec<Way>,
    /// Where the hips are, seen from the place on the ground.
    pub hips: Vec<[f32; 3]>,
    /// Whether the left and the right foot are down.
    pub down: Vec<[u8; 2]>,
    pub(crate) turns: Vec<[i16; 4]>,
}

impl Moves {
    /// The posture at a moment.
    pub fn posture(&self, take: usize, moment: usize) -> Posture {
        let it = &self.takes[take];
        let mut turns = it.still.clone();
        let first = it.first + (moment - it.moments.start) * it.moving.len();
        for (&bone, turn) in it.moving.iter().zip(&self.turns[first..]) {
            turns[usize::from(bone)] = Quat::from_array(turn.map(|it| f32::from(it) / 32767.0)).normalize();
        }
        Posture { turns, hips: self.hips[moment].into() }
    }

    /// The posture at any time during a take, in moments since its first one.
    pub fn at(&self, take: usize, time: f32) -> Posture {
        let moments = &self.takes[take].moments;
        let time = time.clamp(0.0, (moments.len() - 1) as f32);
        let first = moments.start + time as usize;
        let mut posture = self.posture(take, first);
        if time.fract() > 1e-3 && first + 1 < moments.end {
            posture.toward(&self.posture(take, first + 1), time.fract());
        }
        posture
    }

    /// Where somebody is over the ground at any time during a take.
    pub fn way(&self, take: usize, time: f32) -> (Vec3, f32) {
        let moments = &self.takes[take].moments;
        let time = time.clamp(0.0, (moments.len() - 1) as f32);
        let first = moments.start + time as usize;
        let (a, b) = (self.ways[first], self.ways[(first + 1).min(moments.end - 1)]);
        let share = time.fract();
        (Vec3::from(a.place).lerp(b.place.into(), share), a.turn + (b.turn - a.turn) * share)
    }

    /// Whether everything is as long as it says it is.
    pub(crate) fn is_sound(&self, bones: usize) -> bool {
        let count = self.ways.len();
        let whole = |it: &Take| {
            let moments = it.moments.clone();
            moments.start < moments.end
                && moments.end <= count
                && it.air.as_ref().is_none_or(|air| moments.start < air.start && air.start < air.end && air.end < moments.end)
                && it.marks.iter().all(|mark| mark.1 < moments.len())
                && it.holds.iter().all(|held| held.bone < bones && held.turn.is_normalized())
                && it.still.len() == bones
                && it.moving.iter().all(|&bone| usize::from(bone) < bones)
                && it.first + moments.len() * it.moving.len() <= self.turns.len()
        };
        self.hips.len() == count && self.down.len() == count && self.takes.iter().all(whole)
    }
}

/// Swaps left and right in a posture. Both sides of somebody are the same at rest.
pub struct Mirror {
    /// The bone on the other side of each bone.
    others: Vec<usize>,
    parents: Vec<Option<usize>>,
    rest: Vec<Quat>,
}

impl Mirror {
    pub fn new(bones: &[Bone], rest: &[Joint]) -> Self {
        let other = |name: &str| {
            let name = match (name.strip_prefix("Left"), name.strip_prefix("Right")) {
                (Some(rest), _) => format!("Right{rest}"),
                (_, Some(rest)) => format!("Left{rest}"),
                _ => return None,
            };
            bones.iter().position(|it| it.name == name)
        };
        Self {
            others: bones.iter().enumerate().map(|(index, it)| other(&it.name).unwrap_or(index)).collect(),
            parents: bones.iter().map(|it| it.parent).collect(),
            rest: rest.iter().map(|it| it.turn).collect(),
        }
    }

    pub fn swap(&self, posture: &mut Posture) {
        // How far each bone has turned since it was at rest is what gets mirrored.
        let mut turned: Vec<Quat> = Vec::with_capacity(self.rest.len());
        for (bone, &parent) in self.parents.iter().enumerate() {
            let own = posture.turns[bone];
            turned.push(parent.map_or(own, |parent| turned[parent] * own));
        }
        for (turn, rest) in turned.iter_mut().zip(&self.rest) {
            *turn *= rest.conjugate();
        }
        let mirrored = |bone: usize| {
            let it = turned[self.others[bone]];
            Quat::from_xyzw(it.x, -it.y, -it.z, it.w) * self.rest[bone]
        };
        for (bone, &parent) in self.parents.iter().enumerate() {
            let own = mirrored(bone);
            posture.turns[bone] = parent.map_or(own, |parent| mirrored(parent).conjugate() * own).normalize();
        }
        posture.hips.x = -posture.hips.x;
    }
}

