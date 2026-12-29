//! More hairs than a model brings. Brows and lashes that look groomed from close by have several
//! times as many as the files do, and finer ones: every hair gets companions beside it on the
//! skin, each a little longer or shorter and turned a little. A beard stays as it came: its
//! hairs are so many that people.wgsl draws the rest of them on the skin.

use std::collections::HashMap;

use glam::{Quat, Vec3};

use super::{Loose, Part, strands, stuff};

/// For brows and for lashes: how many hairs there are for each one that the file has, how far
/// away from it they lie at most, in metres, and how much thinner they all are.
const BROWS: (usize, f32, f32) = (3, 0.0009, 0.66);
const LASHES: (usize, f32, f32) = (2, 0.0003, 0.8);
/// Lashes are of the brows' kind. They begin less than this above the middle of the eyes.
const LIDS: f32 = 0.009;
/// A companion is turned by so many radians at most, and its length differs by this share.
const TURNED: f32 = 0.22;
const LONGER: f32 = 0.22;
/// How far around the root of a hair the skin is looked for.
const NEAR: f32 = 0.006;

/// The hairs of one kind with their companions, on the skin among `solid`.
pub(super) fn denser(kind: u8, part: Part, solid: &Part) -> Part {
    if kind != stuff::BROWS {
        return part;
    }
    let eyes: Vec<f32> = solid.corners.iter().filter(|it| it.kind == stuff::EYE).map(|it| it.at.y).collect();
    let lids = if eyes.is_empty() { f32::NEG_INFINITY } else { eyes.iter().sum::<f32>() / eyes.len() as f32 + LIDS };
    let cell = |at: Vec3| (at / NEAR).floor().as_ivec3().to_array();
    let mut skin: HashMap<[i32; 3], Vec<&Loose>> = HashMap::new();
    for it in solid.corners.iter().filter(|it| it.kind == stuff::SKIN) {
        skin.entry(cell(it.at)).or_default().push(it);
    }
    // Which way the skin faces below a root: away from the middle of the head if none is close.
    let faces = |root: Vec3| {
        let [x, y, z] = cell(root);
        let around = (-1..=1).flat_map(|i| (-1..=1).flat_map(move |j| (-1..=1).map(move |k| [x + i, y + j, z + k])));
        let near = around.filter_map(|it| skin.get(&it)).flatten();
        let closest = near.min_by(|a, b| a.at.distance_squared(root).total_cmp(&b.at.distance_squared(root)));
        closest.map_or_else(|| root.with_y(0.0).normalize_or(Vec3::Z), |it| it.normal)
    };
    let mut more = Part::default();
    for (number, range) in strands(&part).into_iter().enumerate() {
        let hair = &part.corners[range];
        let root = hair[0].at;
        let (times, beside, thinner) = if root.y < lids { LASHES } else { BROWS };
        let out = faces(root).normalize_or(Vec3::Z);
        let (one, two) = out.any_orthonormal_pair();
        for companion in 0..times {
            // Numbers from -1 to 1 that belong to this hair alone. The first one is the hair as it came.
            let mut luck = (number as u32).wrapping_mul(2_654_435_761).wrapping_add((companion as u32).wrapping_mul(0x9e37_79b9));
            let mut chance = || {
                luck = (luck ^ (luck >> 15)).wrapping_mul(0x2c1b_3c6d);
                luck = (luck ^ (luck >> 12)).wrapping_mul(0x297a_2d39);
                luck ^= luck >> 15;
                if companion == 0 { 0.0 } else { luck as f32 / u32::MAX as f32 * 2.0 - 1.0 }
            };
            let aside = beside * (chance() * one + chance() * two);
            let turn = Quat::from_axis_angle(out, TURNED * chance());
            let long = 1.0 + LONGER * chance();
            let first = more.corners.len() as u32;
            more.corners.extend(hair.iter().map(|it| Loose {
                at: root + aside + turn * (it.at - root) * long,
                normal: turn * it.normal,
                uv: [it.uv[0] * thinner, it.uv[1]],
                ..it.clone()
            }));
            more.indices.extend((1..hair.len() as u32).flat_map(|it| [first + it - 1, first + it]));
        }
    }
    more
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::vec3;

    fn corner(kind: u8, at: Vec3) -> Loose {
        let (bones, weights) = ([0; 4], [1.0, 0.0, 0.0, 0.0]);
        Loose { kind, at, normal: Vec3::Z, uv: [0.05, 0.0], open: 1.0, wet: 0.0, thin: 0.0, bones, weights, face: None, close: false, hangs: Default::default() }
    }

    #[test]
    fn every_hair_gets_companions_on_the_skin() {
        // Skin that faces ahead, an eye in it, a hair of a brow above that and a lash beside it.
        let skin = (0..400).map(|it| corner(stuff::SKIN, vec3((it % 20) as f32, (it / 20) as f32, 0.0) * 0.002));
        let solid = Part { corners: skin.chain([corner(stuff::EYE, vec3(0.02, 0.01, 0.0))]).collect(), indices: Vec::new() };
        let hair = |root: Vec3| (0..4).map(move |it| corner(stuff::BROWS, root + vec3(0.003, 0.0, 0.0005) * it as f32));
        let part = Part { corners: hair(vec3(0.01, 0.03, 0.0)).chain(hair(vec3(0.02, 0.012, 0.0))).collect(), indices: vec![0, 1, 1, 2, 2, 3, 4, 5, 5, 6, 6, 7] };
        let more = denser(stuff::BROWS, part, &solid);
        let hairs = strands(&more);
        assert_eq!(hairs.len(), BROWS.0 + LASHES.0);
        // The first of each is the hair as it came, only thinner.
        assert!(more.corners[3].at.abs_diff_eq(vec3(0.019, 0.03, 0.0015), 1e-6));
        assert!((more.corners[3].uv[0] - 0.05 * BROWS.2).abs() < 1e-6);
        for range in hairs {
            let root = more.corners[range.start].at;
            assert!(root.z.abs() < 1e-6, "a hair begins {} m off the skin", root.z);
            let long = more.corners[range.end - 1].at.distance(root);
            assert!((0.0070..0.0115).contains(&long), "a hair is {long} m long");
        }
        // Hair of the head stays as it is.
        let curls = Part { corners: hair(Vec3::ZERO).map(|it| Loose { kind: stuff::CURLS, ..it }).collect(), indices: vec![0, 1, 1, 2, 2, 3] };
        assert_eq!(denser(stuff::CURLS, curls, &solid).corners.len(), 4);
    }
}
