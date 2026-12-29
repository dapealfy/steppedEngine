//! Which corners of a person are cloth, how loosely that hangs, and which way is away from the body
//! there: people.wgsl moves it in the wind by that. The files do not say it, but it follows from what
//! they do say. The picture of the skin tells in its alpha what is bare, a garment comes in pieces of its
//! own, and cloth hangs from where it is highest. So whatever clothes somebody is given need nothing more.

use std::collections::HashMap;
use std::ops::Range;

use glam::Vec3;

use super::{Bone, Joint, Loose, stuff};
use crate::Image;
use crate::mesh::smoothstep;

/// The share of its height from the top on that a garment lies close to the body: a shirt down to the
/// arms, trousers down to the hips.
const FIRM: f32 = 0.30;
/// The same for a sleeve, along the arm.
const FIRM_SLEEVE: f32 = 0.15;
/// Which way is out is the same for both sides of a hem and for a seam, so it is evened out over so
/// many metres.
const EVEN: f32 = 0.03;

/// How cloth hangs at a corner.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Hangs {
    /// From 0 where it cannot move, or is no cloth at all, to 1 at a hem.
    pub loose: f32,
    /// Away from the body, as long as a metre.
    pub out: Vec3,
}

impl Hangs {
    /// Three numbers from 0 to 1 for a corner, which people.wgsl takes apart again: which way is out, as a
    /// place on an octahedron, and how loose it is.
    pub fn packed(self) -> [f32; 3] {
        let flat = self.out / self.out.abs().element_sum().max(1e-6);
        let [x, y] = if flat.z >= 0.0 { [flat.x, flat.y] } else { [(1.0 - flat.y.abs()) * sign(flat.x), (1.0 - flat.x.abs()) * sign(flat.y)] };
        [0.5 + 0.5 * x, 0.5 + 0.5 * y, self.loose]
    }
}

fn sign(it: f32) -> f32 {
    if it < 0.0 { -1.0 } else { 1.0 }
}

/// Finds out how everything that somebody wears hangs. `pieces` are the corners of each piece of the file,
/// and `rest` is where the bones are at rest.
pub(super) fn drape(corners: &mut [Loose], pieces: &[Range<usize>], picture: &Image, (bones, rest): (&[Bone], &[Joint])) {
    let cloth = |it: &Loose| match it.kind {
        stuff::JERSEY | stuff::TWILL => true,
        stuff::SKIN => {
            let [x, y] = [(it.uv[0], picture.width), (it.uv[1], picture.height)].map(|(at, side)| ((at * side as f32) as u32).min(side - 1));
            picture.pixels[(y * picture.width + x) as usize][3] < 128
        }
        _ => false,
    };
    let arms: Vec<Option<Arm>> = (0..bones.len()).map(|it| Arm::of(it, bones, rest)).collect();
    let worn = pieces.iter().filter(|it| 2 * corners[(*it).clone()].iter().filter(|it| cloth(it)).count() > it.len());
    let worn = worn.map(|it| (it.clone(), heights(&corners[it.clone()], &arms))).collect();
    for garment in garments(corners, worn) {
        let (low, high) = garment.iter().fold((f32::MAX, f32::MIN), |(low, high), it| (low.min(it.1.0), high.max(it.1.1)));
        let own: Vec<usize> = garment.into_iter().flat_map(|it| it.0).collect();
        // How far down each arm its sleeves reach.
        let mut sleeves: HashMap<usize, f32> = HashMap::new();
        for it in own.iter().map(|&it| &corners[it]) {
            if let Some(arm) = lead(it).and_then(|it| arms[it].as_ref()) {
                let far = sleeves.entry(arm.side).or_default();
                *far = far.max(arm.along(it.at));
            }
        }
        let outward = Outward::of(own.iter().map(|&it| &corners[it]), (bones, rest));
        for it in own {
            let corner = &corners[it];
            let below = smoothstep(FIRM, 1.0, (high - corner.at.y) / (high - low).max(1e-3));
            let mut loose = below;
            for (&bone, &weight) in corner.bones.iter().zip(&corner.weights) {
                if let Some(arm) = arms[usize::from(bone)].as_ref().filter(|_| weight > 0.0) {
                    let far = sleeves.get(&arm.side).copied().unwrap_or(1.0).max(0.05);
                    loose += weight * (smoothstep(FIRM_SLEEVE, 1.0, arm.along(corner.at) / far) - below);
                }
            }
            corners[it].hangs = Hangs { loose: loose.clamp(0.0, 1.0), out: outward.at(corner.at) };
        }
    }
}

/// The bone that moves a corner most.
fn lead(it: &Loose) -> Option<usize> {
    let most = (0..4).max_by(|&a, &b| it.weights[a].total_cmp(&it.weights[b]))?;
    (it.weights[most] > 0.0).then(|| usize::from(it.bones[most]))
}

/// An arm, for each of its bones: where it begins, and which way it goes down.
struct Arm {
    /// The bone that it begins with.
    side: usize,
    from: Vec3,
    way: Vec3,
}

impl Arm {
    fn of(bone: usize, bones: &[Bone], rest: &[Joint]) -> Option<Self> {
        let named = |it: usize| bones[it].name.rsplit(':').next().unwrap_or_default();
        let mut side = bone;
        while !matches!(named(side), "LeftArm" | "RightArm") {
            side = bones[side].parent?;
        }
        let elbow = bones.iter().position(|it| it.parent == Some(side))?;
        let from = rest[side].place;
        Some(Self { side, from, way: (rest[elbow].place - from).normalize_or(Vec3::NEG_Y) })
    }

    fn along(&self, at: Vec3) -> f32 {
        (at - self.from).dot(self.way)
    }
}

/// How low and how high a piece reaches, without its sleeves.
fn heights(corners: &[Loose], arms: &[Option<Arm>]) -> (f32, f32) {
    let on_arm = |it: &Loose| lead(it).is_some_and(|it| arms[it].is_some());
    let body = corners.iter().filter(|it| !on_arm(it)).map(|it| it.at.y);
    body.fold((f32::MAX, f32::MIN), |(low, high), y| (low.min(y), high.max(y)))
}

type Piece = (Range<usize>, (f32, f32));

/// Pieces that share most of their height and touch are one garment: a shirt, its hems and its buttons.
/// The hem of a shirt is as high as the belt below it, so each goes with what is closest.
fn garments(corners: &[Loose], mut pieces: Vec<Piece>) -> Vec<Vec<Piece>> {
    pieces.sort_by(|(_, a), (_, b)| (b.1 - b.0).total_cmp(&(a.1 - a.0)));
    let mut garments: Vec<Vec<Piece>> = Vec::new();
    for piece in pieces {
        let (low, high) = piece.1;
        let along = |&(_, (from, to)): &Piece| high.min(to) - low.max(from) > 0.5 * (high - low).min(to - from);
        let some = corners[piece.0.clone()].iter().step_by(piece.0.len().div_ceil(60));
        let away = |garment: &Vec<Piece>| -> f32 {
            let nearest = |at: Vec3| {
                let others = garment.iter().flat_map(|it| &corners[it.0.clone()]);
                others.map(|it| it.at.distance_squared(at)).fold(f32::MAX, f32::min).sqrt()
            };
            some.clone().map(|it| nearest(it.at)).sum()
        };
        let closest = garments.iter_mut().filter(|it| it.iter().any(along)).min_by(|a, b| away(a).total_cmp(&away(b)));
        match closest {
            Some(garment) => garment.push(piece),
            None => garments.push(vec![piece]),
        }
    }
    garments
}

/// Which way the outside of a garment faces, all around, in a coarse grid.
struct Outward(HashMap<[i32; 3], Vec3>);

impl Outward {
    fn cell(at: Vec3) -> [i32; 3] {
        (at / EVEN).floor().as_ivec3().to_array()
    }

    fn of<'a>(corners: impl Iterator<Item = &'a Loose>, (bones, rest): (&[Bone], &[Joint])) -> Self {
        let mut sums: HashMap<[i32; 3], Vec3> = HashMap::new();
        for it in corners {
            // The inside of a hem faces the body. Then the other way is out.
            let bone = lead(it).unwrap_or(0);
            let from = rest[bone].place;
            let to = bones.iter().position(|it| it.parent == Some(bone)).map_or(from, |it| rest[it].place);
            let share = ((it.at - from).dot(to - from) / (to - from).length_squared().max(1e-9)).clamp(0.0, 1.0);
            let away = it.at - from.lerp(to, share);
            *sums.entry(Self::cell(it.at)).or_default() += if it.normal.dot(away) < 0.0 { -it.normal } else { it.normal };
        }
        Self(sums)
    }

    fn at(&self, at: Vec3) -> Vec3 {
        let [x, y, z] = Self::cell(at);
        let around = (-2..=2).flat_map(|i| (-2..=2).flat_map(move |j| (-2..=2).map(move |k| [x + i, y + j, z + k])));
        let sum: Vec3 = (around.filter_map(|it| self.0.get(&it).map(|sum| (it, *sum))))
            .map(|(cell, sum)| {
                let middle = (Vec3::from_array(cell.map(|it| it as f32)) + 0.5) * EVEN;
                sum * (-0.5 * (middle.distance_squared(at) / (EVEN * EVEN))).exp()
            })
            .sum();
        sum.normalize_or(Vec3::Z)
    }
}

#[cfg(test)]
mod tests {
    use glam::{Quat, vec3};

    use super::*;

    /// A body with one arm that hangs at its side.
    fn skeleton() -> (Vec<Bone>, Vec<Joint>) {
        let joint = |place| Joint { turn: Quat::IDENTITY, place };
        let bone = |name: &str, parent, place| Bone { name: name.into(), parent, rest: joint(place) };
        let bones = vec![
            bone("Hips", None, vec3(0.0, 1.0, 0.0)),
            bone("Spine", Some(0), vec3(0.0, 0.4, 0.0)),
            bone("LeftArm", Some(1), vec3(0.2, 0.0, 0.0)),
            bone("LeftForeArm", Some(2), vec3(0.0, -0.3, 0.0)),
        ];
        let rest = [vec3(0.0, 1.0, 0.0), vec3(0.0, 1.4, 0.0), vec3(0.2, 1.4, 0.0), vec3(0.2, 1.1, 0.0)].map(joint);
        (bones, rest.to_vec())
    }

    /// A tube around a bone from one height down to another one. It faces outwards, or inwards.
    fn tube(bone: u8, (x, high, low): (f32, f32, f32), wide: f32, faces: f32, worn: bool) -> Vec<Loose> {
        let corner = |it: usize| {
            let (row, turn) = (it / 16, (it % 16) as f32 / 16.0 * std::f32::consts::TAU);
            let out = vec3(turn.cos(), 0.0, turn.sin());
            Loose {
                kind: stuff::SKIN,
                at: vec3(x, high + (low - high) * row as f32 / 10.0, 0.0) + out * wide,
                normal: out * faces,
                uv: [if worn { 0.75 } else { 0.25 }, 0.5],
                open: 1.0,
                wet: 0.0,
                thin: 0.0,
                bones: [bone, 0, 0, 0],
                weights: [1.0, 0.0, 0.0, 0.0],
                face: None,
                close: false,
                hangs: Hangs::default(),
            }
        };
        (0..11 * 16).map(corner).collect()
    }

    #[test]
    fn cloth_hangs_from_where_it_is_highest() {
        let picture = Image { width: 2, height: 1, pixels: vec![[200, 150, 120, 255], [30, 40, 90, 0]] };
        let (bones, rest) = skeleton();
        // His skin, a shirt with a sleeve, the inside of its hem, and shorts.
        let parts = [
            tube(0, (0.0, 1.5, 0.0), 0.15, 1.0, false),
            tube(0, (0.0, 1.5, 0.9), 0.17, 1.0, true),
            tube(2, (0.2, 1.4, 1.15), 0.06, 1.0, true),
            tube(0, (0.0, 1.0, 0.9), 0.168, -1.0, true),
            tube(0, (0.0, 1.05, 0.5), 0.16, 1.0, true),
        ];
        let mut pieces = Vec::new();
        let mut corners: Vec<Loose> = Vec::new();
        for part in parts {
            pieces.push(corners.len()..corners.len() + part.len());
            corners.extend(part);
        }
        drape(&mut corners, &pieces, &picture, (&bones, &rest));
        let of = |piece: usize, row: usize| corners[pieces[piece].start + 16 * row].hangs;
        assert!(corners[pieces[0].clone()].iter().all(|it| it.hangs == Hangs::default()), "skin never moves");
        for piece in [1, 2, 4] {
            assert_eq!(of(piece, 0).loose, 0.0, "it is held at the top");
            assert!(of(piece, 10).loose > 0.95, "and loose at the hem: {:?}", of(piece, 10));
            assert!((0..10).all(|row| of(piece, row).loose <= of(piece, row + 1).loose));
        }
        // The hem goes along with the shirt that it belongs to, and both know which way is out.
        assert!((of(3, 10).loose - of(1, 10).loose).abs() < 1e-3);
        for it in corners.iter().filter(|it| it.hangs.loose > 0.0) {
            let middle = if it.bones[0] == 2 { vec3(0.2, it.at.y, 0.0) } else { vec3(0.0, it.at.y, 0.0) };
            assert!(it.hangs.out.dot((it.at - middle).normalize()) > 0.8, "{:?} at {}", it.hangs, it.at);
        }
    }

    #[test]
    fn a_way_survives_being_packed() {
        for out in [Vec3::X, Vec3::NEG_Z, vec3(0.3, -0.5, -0.7), vec3(-0.6, 0.1, 0.4)].map(Vec3::normalize) {
            let [x, y, loose] = Hangs { loose: 0.5, out }.packed().map(|it| (it * 255.0).round() / 255.0);
            // As people.wgsl does it.
            let (x, y) = (2.0 * x - 1.0, 2.0 * y - 1.0);
            let z = 1.0 - x.abs() - y.abs();
            let fold = (-z).max(0.0);
            let back = vec3(x - fold * sign(x), y - fold * sign(y), z).normalize();
            assert!(back.dot(out) > 0.999 && (loose - 0.5).abs() < 0.01, "{back} instead of {out}");
        }
    }
}
