//! Triangles of plants and rocks, and the tools to make them.

use bytemuck::{Pod, Zeroable};
use glam::{Quat, Vec2, Vec3, vec2};
use half::f16;

use crate::srgb;

/// A corner of a triangle as the GPU reads it. Matches plants.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Pod, Zeroable)]
pub struct Packed {
    pub position: [f32; 3],
    /// In signed bytes. The last one is not used.
    pub normal: [i8; 4],
    /// Half-precision numbers.
    pub uv: [u16; 2],
    /// A tint in sRGB, and how much of the sky the spot sees.
    pub colour: [u8; 4],
    /// See [`Corner::sway`]; the last one is [`Corner::phase`].
    pub sway: [u8; 4],
    /// Layer of the textures, how much light shines through, and roughness.
    pub surface: [u8; 4],
}

/// What covers a part of a mesh.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Skin {
    /// Layer of the textures.
    pub layer: u8,
    /// How much light shines through, from 0 to 1.
    pub glow: f32,
    pub roughness: f32,
}

/// A corner while its mesh is being made.
#[derive(Clone, Copy, Debug, Default)]
pub struct Corner {
    pub position: Vec3,
    pub normal: Vec3,
    pub uv: Vec2,
    /// A tint, in linear light.
    pub colour: Vec3,
    /// How much of the sky it sees, from 0 to 1.
    pub open: f32,
    /// How much the wind moves it, from 0 to 1 each: with the whole plant, with
    /// its branch, and on its own.
    pub sway: Vec3,
    /// Where in their swing its branch and itself begin, from 0 to 1.
    pub phase: f32,
    pub skin: Skin,
}

impl Corner {
    pub fn packed(&self) -> Packed {
        let share = |value: f32| (value.clamp(0.0, 1.0) * 255.0).round() as u8;
        let normal = self.normal.normalize_or(Vec3::Y).to_array();
        let [x, y, z] = normal.map(|part| (part * 127.0).round() as i8);
        let [r, g, b] = self.colour.to_array().map(srgb);
        Packed {
            position: self.position.to_array(),
            normal: [x, y, z, 0],
            uv: self.uv.to_array().map(|it| f16::from_f32(it).to_bits()),
            colour: [r, g, b, share(self.open)],
            sway: [
                share(self.sway.x),
                share(self.sway.y),
                share(self.sway.z),
                share(self.phase.rem_euclid(1.0)),
            ],
            surface: [
                self.skin.layer,
                share(self.skin.glow),
                share(self.skin.roughness),
                0,
            ],
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct Mesh {
    pub corners: Vec<Corner>,
    /// Triangles that are solid everywhere. The GPU is fastest with these.
    pub solid: Vec<u32>,
    /// Triangles whose texture has holes.
    pub cutout: Vec<u32>,
}

/// A cross-section of a branch.
#[derive(Clone, Copy, Debug)]
pub struct Ring {
    pub centre: Vec3,
    pub radius: f32,
    pub colour: Vec3,
    pub open: f32,
    pub sway: Vec3,
    pub phase: f32,
}

impl Mesh {
    pub fn triangles(&self) -> usize {
        (self.solid.len() + self.cutout.len()) / 3
    }

    pub fn add(&mut self, corner: Corner) -> u32 {
        self.corners.push(corner);
        self.corners.len() as u32 - 1
    }

    pub fn append(&mut self, other: &Self) {
        let first = self.corners.len() as u32;
        self.corners.extend(&other.corners);
        self.solid.extend(other.solid.iter().map(|it| it + first));
        self.cutout.extend(other.cutout.iter().map(|it| it + first));
    }

    /// The lowest and the highest place along each axis.
    pub fn bounds(&self) -> (Vec3, Vec3) {
        let places = self.corners.iter().map(|it| it.position);
        places.fold((Vec3::MAX, Vec3::MIN), |(low, high), at| {
            (low.min(at), high.max(at))
        })
    }

    /// A round trunk or branch. `tile` is how much bark one copy of its
    /// texture covers, around it and along it, in metres.
    pub fn tube(&mut self, rings: &[Ring], sides: u32, tile: Vec2, skin: Skin) {
        let Some(widest) = rings.iter().map(|ring| ring.radius).reduce(f32::max) else {
            return;
        };
        let copies = (widest * std::f32::consts::TAU / tile.x).round().max(1.0);
        let mut across = Vec3::ZERO;
        let mut before = Vec3::Y;
        let mut along = 0.0;
        let first = self.corners.len() as u32;
        for (index, ring) in rings.iter().enumerate() {
            let last = &rings[index.saturating_sub(1)];
            let next = &rings[(index + 1).min(rings.len() - 1)];
            let ahead = (next.centre - last.centre).normalize_or(before);
            // Turning no more than the branch does keeps the bark from twisting.
            across = if index == 0 {
                ahead.any_orthonormal_vector()
            } else {
                Quat::from_rotation_arc(before, ahead) * across
            };
            before = ahead;
            let up = ahead.cross(across);
            along += ring.centre.distance(last.centre);
            // A branch that gets thinner faces its tip a little.
            let length = next.centre.distance(last.centre).max(1e-4);
            let taper = (last.radius - next.radius) / length;
            for side in 0..=sides {
                let share = side as f32 / sides as f32;
                let (sin, cos) = (share * std::f32::consts::TAU).sin_cos();
                let out = across * cos + up * sin;
                self.add(Corner {
                    position: ring.centre + out * ring.radius,
                    normal: (out + ahead * taper).normalize(),
                    uv: vec2(share * copies, along / tile.y),
                    colour: ring.colour,
                    open: ring.open,
                    sway: ring.sway,
                    phase: ring.phase,
                    skin,
                });
            }
        }
        let row = sides + 1;
        for ring in 0..rings.len() as u32 - 1 {
            for side in 0..sides {
                let a = first + ring * row + side;
                let (b, c, d) = (a + 1, a + row, a + row + 1);
                self.solid.extend([a, b, c, b, d, c]);
            }
        }
    }
}

/// Numbers that look random and are always the same for the same seed.
#[derive(Clone, Debug)]
pub struct Dice(u64);

impl Dice {
    /// Different numbers for every part of a plant. A coarser version of the
    /// plant can leave parts out without changing the others.
    pub fn new(seed: u32, part: u32) -> Self {
        let mut dice = Self(u64::from(seed) << 32 | u64::from(part));
        dice.next();
        dice
    }

    // SplitMix64, by Sebastiano Vigna.
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut mixed = self.0;
        mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        mixed ^ (mixed >> 31)
    }

    /// From 0 up to 1.
    pub fn unit(&mut self) -> f32 {
        (self.next() >> 40) as f32 / (1_u32 << 24) as f32
    }

    pub fn range(&mut self, low: f32, high: f32) -> f32 {
        low + (high - low) * self.unit()
    }

    /// As much as `spread` to either side of a number, mostly close to it.
    pub fn around(&mut self, middle: f32, spread: f32) -> f32 {
        middle + spread * (self.unit() + self.unit() - 1.0)
    }

    pub fn chance(&mut self, share: f32) -> bool {
        self.unit() < share
    }
}

/// How finely a plant is made. What one sees of a tree is the first two, which must look alike, and
/// pictures of the first further away. The last only throws its shadows, from some way off.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Detail {
    Full,
    Medium,
    Low,
}

impl Detail {
    pub const ALL: [Self; 3] = [Self::Full, Self::Medium, Self::Low];

    pub fn pick<T>(self, full: T, medium: T, low: T) -> T {
        match self {
            Self::Full => full,
            Self::Medium => medium,
            Self::Low => low,
        }
    }
}

pub fn mix(from: f32, to: f32, share: f32) -> f32 {
    from + (to - from) * share
}

pub fn smoothstep(from: f32, to: f32, value: f32) -> f32 {
    let t = ((value - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::vec3;

    fn ring(height: f32, radius: f32) -> Ring {
        Ring {
            centre: Vec3::Y * height,
            radius,
            colour: Vec3::ONE,
            open: 1.0,
            sway: Vec3::ZERO,
            phase: 0.0,
        }
    }

    #[test]
    fn branches_face_outwards() {
        let mut mesh = Mesh::default();
        let rings = [ring(0.0, 0.3), ring(1.0, 0.2), ring(2.0, 0.1)];
        mesh.tube(&rings, 8, vec2(1.0, 1.0), Skin::default());
        assert_eq!(mesh.triangles(), 2 * 2 * 8);
        for triangle in mesh.solid.chunks(3) {
            let [a, b, c] = [0, 1, 2].map(|i| mesh.corners[triangle[i] as usize]);
            let facing = (b.position - a.position).cross(c.position - a.position);
            let middle = (a.position + b.position + c.position) / 3.0;
            assert!(facing.dot(middle * vec3(1.0, 0.0, 1.0)) > 0.0);
            assert!(facing.dot(a.normal) > 0.0);
        }
        let (low, high) = mesh.bounds();
        assert!(low.y == 0.0 && high.y == 2.0 && (high.x - 0.3).abs() < 1e-6);
    }

    #[test]
    fn dice_repeat_for_the_same_seed() {
        let roll = |seed, part| {
            let mut dice = Dice::new(seed, part);
            (0..4).map(|_| dice.unit()).collect::<Vec<_>>()
        };
        assert_eq!(roll(3, 9), roll(3, 9));
        assert_ne!(roll(3, 9), roll(3, 10));
        assert!(roll(1, 2).iter().all(|it| (0.0..1.0).contains(it)));
    }
}
