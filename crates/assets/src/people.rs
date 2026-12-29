//! People: a skin that hangs on bones, clothes and hair that go along with it, and
//! how the bones move. scripts/character/player/make.py makes the player from models that
//! came from Tripo, capture.py teaches him to move, and `prepare` packs both so that the
//! app can load them fast.
//!
//! In its own frame a person looks along z, with y up and x to the left, and stands
//! at 0. Lengths are in metres.

mod build;
mod even;
pub mod moves;
pub mod wardrobe;

use std::ops::Range;
use std::path::Path;
use std::sync::Arc;

use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Quat, Vec2, Vec3, Vec4};
use serde::{Deserialize, Serialize};

use crate::Pack;
use crate::crowd::Face;

pub(crate) use build::only_bones;
pub use build::{prepare, prepare_wardrobe, rig};
pub use moves::Moves;

pub const FILE: &str = "people.pack";
/// Pixels along each side of the picture of a skin.
pub const SIDE: u32 = 2048;
/// How many versions of a person there are, each coarser than the one before.
pub const LEVELS: usize = 4;
/// So many pixels may a metre have at most, for each version but the finest. That one is for
/// whoever a film shows closer than about 4 m, and costs too much for the player seen from behind.
pub const FINENESS: [f32; LEVELS - 1] = [500.0, 230.0, 60.0];

/// What the parts of a person are made of. Matches people.wgsl.
pub mod stuff {
    pub const SKIN: u8 = 0;
    pub const EYE: u8 = 1;
    pub const LASH: u8 = 2;
    pub const JERSEY: u8 = 3;
    pub const TWILL: u8 = 4;
    pub const LEATHER: u8 = 5;
    pub const RUBBER: u8 = 6;
    pub const MESH: u8 = 7;
    pub const LACES: u8 = 8;
    pub const SEAM: u8 = 9;
    /// These are hairs: ribbons that always turn towards the camera.
    pub const CURLS: u8 = 10;
    pub const FADE: u8 = 11;
    pub const BROWS: u8 = 12;
    pub const BEARD: u8 = 13;
    /// Hair that is modelled as a whole.
    pub const HAIR: u8 = 14;
    pub const TEETH: u8 = 15;
    /// Gums, tongue and whatever else is inside of the mouth.
    pub const MOUTH: u8 = 16;

    /// Whether something is drawn hair by hair.
    pub fn is_strand(it: u8) -> bool {
        (CURLS..HAIR).contains(&it)
    }

    /// Their names in the files from Blender, in the same order.
    pub const NAMES: [&str; 17] = [
        "skin", "eye", "lash", "jersey", "twill", "leather", "rubber", "mesh", "laces", "seam", "curls", "fade",
        "brows", "beard", "hair", "teeth", "mouth",
    ];
}

/// The second number of a corner's place is stored as a share of this: a hair may be
/// so many millimetres thick, and cloth so many metres away from its hem.
pub const THICKEST: f32 = 16.0;
pub const FROM_HEM: f32 = 0.5;

/// A corner of the mesh. Matches `PersonCorner` in people.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Pod, Zeroable)]
pub struct Corner {
    pub position: [f32; 3],
    /// Which way the surface faces, or a hair goes, and how open the place is.
    pub normal: [i16; 4],
    /// Its place in the picture of the skin or on the front of the eye. For cloth
    /// how far away the hem is, for a hair its radius and how far along it this is, and
    /// for hair as a whole how bright it is.
    pub uv: [u16; 2],
    /// The bones that move it, and how much each of them does.
    pub bones: [u8; 4],
    pub weights: [u8; 4],
    /// What it is made of. Then for a hair its side and a number of its own, for the skin how wet and how
    /// thin it is, and for cloth which way is out and, never 0 there, how loosely it hangs: see drape.rs.
    pub look: [u8; 4],
}

/// What a face can do, as it is called in the files of the scripts. Lids turn around the ball
/// of the eye: `glide` is how far they are off a straight line, and goes with the square of how
/// far they are shut.
pub const SHAPES: [&str; 8] = ["shut", "glide", "open", "smile", "sad", "raise", "knit", "round"];
/// The furthest that a corner may be moved by one of them, in metres.
pub const FURTHEST: f32 = 0.05;

/// How far a corner goes along with each of [`SHAPES`]. Matches `faces` in people.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Pod, Zeroable)]
pub struct Carried {
    pub by: [Carry; SHAPES.len()],
}

/// How one thing that a face does changes a corner.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Pod, Zeroable)]
pub struct Carry {
    /// Shares of [`FURTHEST`].
    pub place: [i16; 3],
    /// How much more open to the light the place gets.
    pub open: i16,
    /// Half of how much the normal changes. The last number is unused.
    pub normal: [i8; 4],
}

/// The mesh of a person.
#[derive(Clone, Debug, Default)]
pub struct Model {
    pub corners: Vec<Corner>,
    /// How the first corners go along with the face. All others stay where they are.
    pub faces: Vec<Carried>,
    pub indices: Vec<u32>,
    /// Which of the indices each version uses, the finest first. Hairs come last in each of them.
    pub levels: Vec<Range<u32>>,
}

/// Where a bone is in the frame of its parent, or how it has moved.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Joint {
    pub turn: Quat,
    pub place: Vec3,
}

impl Joint {
    pub const IDENTITY: Self = Self { turn: Quat::IDENTITY, place: Vec3::ZERO };

    /// First `inner`, then this one.
    pub fn after(self, inner: Self) -> Self {
        Self { turn: self.turn * inner.turn, place: self.place + self.turn * inner.place }
    }

    pub fn inverse(self) -> Self {
        let turn = self.turn.conjugate();
        Self { turn, place: turn * -self.place }
    }

    pub fn matrix(self) -> Mat4 {
        Mat4::from_rotation_translation(self.turn, self.place)
    }

    /// As a dual quaternion. Mixing those bends joints without pinching them.
    pub fn dual(self) -> [Vec4; 2] {
        let real = self.turn;
        let dual = Quat::from_vec4(self.place.extend(0.0)) * real;
        [Vec4::from(real), 0.5 * Vec4::from(dual)]
    }

    /// The joint that a dual quaternion stands for.
    pub fn of([real, dual]: [Vec4; 2]) -> Self {
        let (q, d) = (real.truncate(), dual.truncate());
        Self { turn: Quat::from_vec4(real), place: 2.0 * (real.w * d - dual.w * q + q.cross(d)) }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Bone {
    pub name: String,
    /// Always earlier in the list.
    pub parent: Option<usize>,
    /// At rest, in the frame of the parent.
    pub rest: Joint,
}

/// How a body holds itself: each bone in the frame of its parent.
#[derive(Clone, Debug, PartialEq)]
pub struct Posture {
    pub turns: Vec<Quat>,
    pub hips: Vec3,
}

impl Posture {
    /// Goes `share` of the way to another posture.
    pub fn toward(&mut self, other: &Self, share: f32) {
        if share <= 0.0 {
            return;
        }
        for (own, &other) in self.turns.iter_mut().zip(&other.turns) {
            *own = mixed(*own, other, share);
        }
        self.hips = self.hips.lerp(other.hips, share);
    }
}

/// Between two turns, the short way round.
fn mixed(a: Quat, b: Quat, share: f32) -> Quat {
    let b = if a.dot(b) < 0.0 { -b } else { b };
    Quat::from_vec4(Vec4::from(a).lerp(Vec4::from(b), share)).normalize()
}

/// The bones of a person, and the moves they know.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Rig {
    pub bones: Vec<Bone>,
    pub moves: Moves,
}

impl Rig {
    pub fn bone(&self, name: &str) -> Option<usize> {
        self.bones.iter().position(|it| it.name.rsplit(':').next() == Some(name))
    }

    /// Where all bones are at rest, in the person's frame.
    pub fn at_rest(&self) -> Vec<Joint> {
        self.placed(|index| self.bones[index].rest)
    }

    /// Where all bones are in a posture, in the person's frame.
    pub fn standing(&self, posture: &Posture) -> Vec<Joint> {
        self.placed(|index| {
            let bone = &self.bones[index];
            let place = if bone.parent.is_none() { posture.hips } else { bone.rest.place };
            Joint { turn: posture.turns[index], place }
        })
    }

    fn placed(&self, own: impl Fn(usize) -> Joint) -> Vec<Joint> {
        let mut placed: Vec<Joint> = Vec::with_capacity(self.bones.len());
        for (index, bone) in self.bones.iter().enumerate() {
            let own = own(index);
            placed.push(bone.parent.map_or(own, |parent| placed[parent].after(own)));
        }
        placed
    }
}

/// What moves somebody's clothes and hair, in the world.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Drape {
    /// The air that comes at them, in metres a second: the wind less their own way.
    pub air: Vec3,
    /// How far the hem of what they wear above the waist lags behind the body, and then that of the left
    /// and of the right leg of their trousers, in metres.
    pub lags: [Vec3; 3],
}

/// Somebody as they are drawn in a frame.
#[derive(Clone, Debug, PartialEq)]
pub struct PersonPose {
    /// Which of the renderer's people it is.
    pub model: usize,
    /// From their own frame into the world, in this frame and in the one before.
    pub now: Mat4,
    pub before: Mat4,
    /// For every bone how it has moved since the person was at rest, as a dual quaternion.
    pub bones: Vec<[Vec4; 2]>,
    pub face: Face,
    /// Where the eyes look: so many radians to the person's left, and up.
    pub gaze: Vec2,
    /// The lips are pushed forward as in "who" at 1, and drawn apart as in "see" at -1.
    pub lips: f32,
    /// How wet with sweat they are, how bruised, and how muddy, each from 0 to 1.
    pub worn: Vec3,
    /// They wear a helmet, which presses their hair flat.
    pub hat: bool,
    pub dyed: bool,
    /// The camera looks out of their eyes: only shadows and mirrors show them.
    pub unseen: bool,
    pub cloth: Drape,
    /// What they wear instead of what the model has on: garments of the [`wardrobe`], by their places in its list,
    /// in the order in which they go over each other.
    pub clothes: Vec<usize>,
}

/// Somebody from the library.
#[derive(Clone, Debug)]
pub struct Person {
    pub name: String,
    pub model: Model,
    pub rig: Arc<Rig>,
    /// The compressed picture of the skin, with all its levels.
    pub skin: Vec<u8>,
}

#[derive(Serialize, Deserialize)]
struct Entry {
    name: String,
    /// Who it is that wears this outfit, as a place in the list, if it is another outfit of somebody
    /// earlier. They have the same bones and moves, and those are not written again.
    #[serde(default)]
    wearer: Option<usize>,
    bones: Vec<Bone>,
    takes: Vec<moves::Take>,
    levels: Vec<Range<u32>>,
    /// The blocks with everything that is long.
    corners: usize,
    faces: usize,
    indices: usize,
    skin: usize,
    ways: usize,
    hips: usize,
    down: usize,
    turns: usize,
}

/// Everybody in the library, once for each outfit. It is empty if nobody was prepared.
pub fn open(path: &Path) -> Result<Vec<Person>, String> {
    if !path.exists() {
        return Ok(Vec::new());
    }
    let mut pack: Pack<Vec<Entry>> = Pack::open(path)?;
    let entries = std::mem::take(&mut pack.about);
    let mut people: Vec<Person> = Vec::new();
    for it in entries {
        let damaged = || format!("{} is damaged in the library", it.name);
        let corners: Vec<Corner> = many(pack.read(it.corners)?).ok_or_else(damaged)?;
        let faces: Vec<Carried> = many(pack.read(it.faces)?).ok_or_else(damaged)?;
        let indices: Vec<u32> = many(pack.read(it.indices)?).ok_or_else(damaged)?;
        let rig = if let Some(wearer) = it.wearer {
            people.get(wearer).map(|it| it.rig.clone()).ok_or_else(damaged)?
        } else {
            let moves = Moves {
                ways: many(pack.read(it.ways)?).ok_or_else(damaged)?,
                hips: many(pack.read(it.hips)?).ok_or_else(damaged)?,
                down: many(pack.read(it.down)?).ok_or_else(damaged)?,
                turns: many(pack.read(it.turns)?).ok_or_else(damaged)?,
                takes: it.takes,
            };
            Arc::new(Rig { bones: it.bones, moves })
        };
        let bones = rig.bones.len();
        let model = Model { corners, faces, indices, levels: it.levels };
        let sound = model.is_sound(bones)
            && rig.bones.iter().enumerate().all(|(index, bone)| bone.parent.is_none_or(|parent| parent < index))
            && rig.moves.is_sound(bones);
        if !sound {
            return Err(format!("{} is damaged in the library", it.name));
        }
        people.push(Person {
            model,
            rig,
            skin: pack.read(it.skin)?,
            name: it.name,
        });
    }
    Ok(people)
}

/// The things that some bytes are, if they are a whole number of them.
pub(crate) fn many<T: Pod>(bytes: Vec<u8>) -> Option<Vec<T>> {
    bytes.len().is_multiple_of(size_of::<T>()).then(|| bytemuck::pod_collect_to_vec(&bytes))
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::vec3;
    use std::f32::consts::FRAC_PI_2;

    /// A back between two arms, that bends to the left while both arms stay where they are.
    fn bends() -> Rig {
        let bone = |name: &str, parent, place| Bone { name: name.into(), parent, rest: Joint { turn: Quat::IDENTITY, place } };
        let bones = vec![
            bone("Hips", None, Vec3::Y),
            bone("Spine", Some(0), Vec3::Y),
            bone("LeftArm", Some(1), Vec3::X),
            bone("RightArm", Some(1), Vec3::NEG_X),
        ];
        let packed = |it: Quat| it.to_array().map(|it| (it * 32767.0).round() as i16);
        let take = moves::Take {
            name: "Bend".into(),
            kind: moves::Kind::Act,
            circle: false,
            moments: 0..2,
            air: None,
            marks: Vec::new(),
            holds: Vec::new(),
            still: vec![Quat::IDENTITY; 4],
            moving: vec![1],
            first: 0,
        };
        let moves = Moves {
            takes: vec![take],
            ways: vec![moves::Way::default(), moves::Way { place: [0.0, 0.0, 1.0], turn: 0.5 }],
            hips: vec![[0.0, 1.0, 0.0], [0.2, 1.0, 2.0]],
            down: vec![[1; 2]; 2],
            turns: vec![packed(Quat::IDENTITY), packed(Quat::from_rotation_z(FRAC_PI_2))],
        };
        Rig { bones, moves }
    }

    #[test]
    fn bones_follow_their_parents() {
        let rig = bends();
        assert!(rig.moves.is_sound(4) && !rig.moves.is_sound(3));
        assert_eq!(rig.bone("Spine"), Some(1));
        assert_eq!(rig.at_rest()[1].place, vec3(0.0, 2.0, 0.0));
        let end = rig.standing(&rig.moves.posture(0, 1));
        assert!(end[1].place.abs_diff_eq(vec3(0.2, 2.0, 2.0), 1e-6));
        // What hangs above the second bone is now to the right of it.
        let moved = end[1].after(rig.at_rest()[1].inverse());
        let hand = moved.turn * vec3(0.0, 3.0, 0.0) + moved.place;
        assert!(hand.abs_diff_eq(vec3(-0.8, 2.0, 2.0), 1e-3), "{hand}");
    }

    #[test]
    fn moves_are_smooth_between_their_moments() {
        let moves = bends().moves;
        let half = moves.at(0, 0.5);
        assert!((half.turns[1].to_axis_angle().1 - 0.5 * FRAC_PI_2).abs() < 1e-3);
        assert!(half.hips.abs_diff_eq(vec3(0.1, 1.0, 1.0), 1e-6));
        assert_eq!(moves.way(0, 0.5), (vec3(0.0, 0.0, 0.5), 0.25));
        // Before the beginning and after the end nothing moves.
        assert_eq!(moves.at(0, -3.0), moves.posture(0, 0));
        assert_eq!(moves.at(0, 9.0), moves.posture(0, 1));
    }

    #[test]
    fn a_mirror_swaps_both_sides() {
        let rig = bends();
        let mirror = moves::Mirror::new(&rig.bones, &rig.at_rest());
        let was = rig.moves.posture(0, 1);
        let mut other = was.clone();
        mirror.swap(&mut other);
        let (one, two) = (rig.standing(&was), rig.standing(&other));
        for (bone, partner) in [(0, 0), (1, 1), (2, 3), (3, 2)] {
            let there = two[partner].place * vec3(-1.0, 1.0, 1.0);
            assert!(one[bone].place.abs_diff_eq(there, 1e-4), "{} against {there}", one[bone].place);
        }
        mirror.swap(&mut other);
        assert!(other.turns.iter().zip(&was.turns).all(|(a, b)| a.angle_between(*b) < 1e-3));
    }

    #[test]
    fn another_outfit_shares_the_bones_and_moves() {
        let folder = std::env::temp_dir().join(format!("studio-outfits-{}", std::process::id()));
        // Whoever has nobody's outfit brings bones and moves of their own.
        let packed = |wearers: &[Option<usize>]| {
            let path = folder.join(FILE);
            let mut writer = crate::PackWriter::create(&path).unwrap();
            let entry = |&wearer: &Option<usize>| {
                let Rig { bones, moves } = if wearer.is_none() { bends() } else { Rig::default() };
                let corner = Corner { bones: [3, 0, 0, 0], weights: [255, 0, 0, 0], ..Default::default() };
                Entry {
                    name: "somebody".into(),
                    wearer,
                    corners: writer.add(bytemuck::bytes_of(&corner)).unwrap(),
                    faces: writer.add(&[]).unwrap(),
                    indices: writer.add(bytemuck::cast_slice(&[0_u32; 3])).unwrap(),
                    skin: writer.add(&[7]).unwrap(),
                    ways: writer.add(bytemuck::cast_slice(&moves.ways)).unwrap(),
                    hips: writer.add(bytemuck::cast_slice(&moves.hips)).unwrap(),
                    down: writer.add(bytemuck::cast_slice(&moves.down)).unwrap(),
                    turns: writer.add(bytemuck::cast_slice(&moves.turns)).unwrap(),
                    levels: vec![0..3; LEVELS],
                    bones,
                    takes: moves.takes,
                }
            };
            let entries: Vec<Entry> = wearers.iter().map(entry).collect();
            writer.finish(entries).unwrap();
            open(&path)
        };
        let both = packed(&[None, Some(0)]).unwrap();
        assert_eq!((both.len(), &*both[1].rig), (2, &bends()));
        assert!(Arc::ptr_eq(&both[0].rig, &both[1].rig));
        // Nobody has to have a second outfit, and it cannot come before the first one.
        assert_eq!(packed(&[None]).unwrap().len(), 1);
        assert!(packed(&[Some(1), None]).is_err() && packed(&[None, Some(1)]).is_err());
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn dual_quaternions_move_like_the_joint() {
        let joint = Joint { turn: Quat::from_rotation_x(0.7) * Quat::from_rotation_y(-1.1), place: vec3(0.3, -2.0, 5.0) };
        let [real, dual] = joint.dual();
        let (q, d) = (real.truncate(), dual.truncate());
        let point = vec3(0.4, 0.5, -0.6);
        // As people.wgsl does it.
        let turned = point + 2.0 * q.cross(q.cross(point) + real.w * point);
        let shift = 2.0 * (real.w * d - dual.w * q + q.cross(d));
        assert!((turned + shift).abs_diff_eq(joint.turn * point + joint.place, 1e-5));
        let back = Joint::of(joint.dual());
        assert!(back.turn.angle_between(joint.turn) < 1e-3 && back.place.abs_diff_eq(joint.place, 1e-5));
    }
}
