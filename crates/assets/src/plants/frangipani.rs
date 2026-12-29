//! The frangipani, kamboja in Indonesia, which grows in every temple garden:
//! thick grey branches that fork again and again, with a star of long leaves
//! and white flowers with a yellow heart at each tip.

use std::f32::consts::TAU;

use glam::{Quat, Vec3, vec2, vec3};

use super::{BLADE, BLOOMS, GOLDEN_ANGLE, TREE_BARK, leaf_skin, quarter};
use crate::mesh::{Corner, Detail, Dice, Mesh, Ring, Skin, mix, smoothstep};

struct Twig {
    at: Vec3,
    way: Vec3,
    radius: f32,
}

pub fn frangipani(seed: u32, detail: Detail) -> Mesh {
    let mut dice = Dice::new(seed, 0);
    let mut mesh = Mesh::default();
    let tall = dice.range(3.4, 4.6);
    let bark = Skin { layer: TREE_BARK, glow: 0.0, roughness: 0.85 };
    let ring = |at: Vec3, radius: f32| Ring {
        centre: at,
        radius,
        colour: Vec3::splat(mix(0.52, 0.66, (at.y / tall).clamp(0.0, 1.0))),
        open: mix(0.8, 0.55, smoothstep(0.3, 0.9, at.y / tall)),
        sway: vec3(0.35 * (at.y / tall).clamp(0.0, 1.0).powi(2), 0.0, 0.0),
        phase: 0.0,
    };
    // A short trunk, then one fork after the other.
    let lean = vec3(dice.around(0.0, 0.18), 1.0, dice.around(0.0, 0.18)).normalize();
    let trunk = tall * dice.range(0.20, 0.27);
    let thick = 0.034 * tall;
    let first = lean * trunk;
    let sides = detail.pick(9, 7, 4);
    mesh.tube(&[ring(Vec3::Y * -0.3, thick * 1.35), ring(Vec3::Y * 0.05, thick * 1.1), ring(first * 0.6, thick * 0.92), ring(first, thick)], sides, vec2(0.9, 0.9), bark);
    let mut tips = vec![Twig { at: first, way: lean, radius: thick }];
    let levels = 5;
    for level in 0..levels {
        let mut next = Vec::new();
        for (index, twig) in tips.iter().enumerate() {
            let mut dice = Dice::new(seed, 100 * (level + 1) + index as u32);
            let arms = if level == 0 || dice.chance(0.28) { 3 } else { 2 };
            let long = tall * 0.235 * 0.80_f32.powi(level as i32) * dice.range(0.8, 1.15);
            let around = twig.way.any_orthonormal_vector();
            let spin = dice.range(0.0, TAU);
            for arm in 0..arms {
                let turn = Quat::from_axis_angle(twig.way, spin + arm as f32 / arms as f32 * TAU + dice.around(0.0, 0.3));
                let spread = dice.range(0.50, 0.78);
                let way = (twig.way * (1.0 - 0.35 * spread) + turn * around * spread + Vec3::Y * 0.16).normalize();
                let radius = (twig.radius * dice.range(0.68, 0.76)).max(0.011);
                // They bend up again towards their ends.
                let end_way = (way + Vec3::Y * 0.35).normalize();
                let middle = twig.at + way * long * 0.55;
                let end = middle + end_way * long * 0.5;
                let sides = if level < 2 { sides } else { detail.pick(6, 4, 3) };
                let start = twig.at - twig.way * twig.radius * 0.3;
                let rings = [ring(start, radius * 1.12), ring(middle, radius), ring(end, radius * 0.92)];
                if detail == Detail::Low {
                    mesh.tube(&[rings[0], rings[2]], sides, vec2(0.9, 0.9), bark);
                } else {
                    mesh.tube(&rings, sides, vec2(0.9, 0.9), bark);
                }
                next.push(Twig { at: end, way: end_way, radius });
            }
        }
        tips = next;
        // Enough of them for a full crown.
        if tips.len() > 70 {
            break;
        }
    }
    for (index, tip) in tips.iter().enumerate() {
        let mut dice = Dice::new(seed, 50_000 + index as u32);
        star(&mut mesh, tip, tall, detail, &mut dice);
        if dice.chance(0.62) {
            flowers(&mut mesh, tip, tall, detail, &mut dice);
        }
    }
    mesh
}

/// The leaves at the end of a twig: they stand out to all sides and droop.
fn star(mesh: &mut Mesh, tip: &Twig, tall: f32, detail: Detail, dice: &mut Dice) {
    let high = (tip.at.y / tall).clamp(0.0, 1.0);
    let sway = vec3(0.35 * high * high, 0.25, 0.4);
    let phase = dice.unit();
    let (dark, bright) = (vec3(0.028, 0.062, 0.014), vec3(0.108, 0.190, 0.036));
    // What one sees has the same leaves from afar. For shadows a few wide ones will do.
    let count = detail.pick(14, 14, 7);
    let around = tip.way.any_orthonormal_vector();
    for leaf in 0..count {
        let turn = Quat::from_axis_angle(tip.way, leaf as f32 * GOLDEN_ANGLE + dice.around(0.0, 0.25));
        let out = turn * around;
        // The youngest ones point up, the others lie almost flat.
        let t = leaf as f32 / count as f32;
        let rise = mix(-0.15, 0.95, t) + dice.around(0.0, 0.2);
        let way = (out + tip.way * rise).normalize();
        let long = dice.range(0.26, 0.38) * mix(1.0, 0.7, t);
        let wide = long * detail.pick(0.27, 0.27, 0.44);
        let aside = way.cross(tip.way).normalize_or(Vec3::X);
        let top = aside.cross(way).normalize();
        let top = if top.dot(Vec3::Y) < 0.0 { -top } else { top };
        let tint = dark.lerp(bright, dice.unit() * mix(0.5, 1.0, high));
        let open = mix(0.55, 1.0, high) * mix(0.75, 1.0, t);
        let base = tip.at - tip.way * 0.05 * (1.0 - t) + way * 0.02;
        // Where it is along its length, how wide, and how far it droops.
        let rows = [(0.0, 0.10, 0.0), (0.38, 0.86, 0.02), (0.72, 0.92, 0.10), (1.0, 0.0, 0.24)];
        let corner = |along: f32, across: f32, drop: f32| Corner {
            position: base + way * along * long + aside * across * 0.5 * wide - Vec3::Y * drop * long + top * across.abs() * 0.10 * wide,
            normal: (top + aside * across * 0.35).normalize(),
            uv: vec2(0.5 + 0.45 * across, 1.0 - along),
            colour: tint * mix(0.9, 1.1, along),
            open,
            sway: vec3(sway.x, sway.y, 0.5 * along),
            phase,
            skin: leaf_skin(BLADE),
        };
        if detail == Detail::Low {
            let [a, b, c, d] = [(0.0, 0.0, 0.0), (0.55, -1.0, 0.05), (1.0, 0.0, 0.24), (0.55, 1.0, 0.05)]
                .map(|(along, width, drop)| mesh.add(corner(along, width, drop)));
            mesh.solid.extend([a, b, c, a, c, d]);
            continue;
        }
        if detail == Detail::Medium {
            let [start, _, _, end] = rows.map(|(along, _, drop)| mesh.add(corner(along, 0.0, drop)));
            let [[a, b], [c, d]] = [rows[1], rows[2]].map(|(along, width, drop)| [-width, width].map(|across| mesh.add(corner(along, across, drop))));
            mesh.solid.extend([start, b, a, a, b, d, a, d, c, c, d, end]);
            continue;
        }
        let mut last: Option<[u32; 3]> = None;
        for (along, width, drop) in rows {
            let ring = [mesh.add(corner(along, -width, drop)), mesh.add(corner(along, 0.0, drop)), mesh.add(corner(along, width, drop))];
            if let Some([a, b, c]) = last {
                let [d, e, f] = ring;
                mesh.solid.extend([a, b, e, a, e, d, b, c, f, b, f, e]);
            }
            last = Some(ring);
        }
    }
}

/// A bunch of flowers above the leaves, white with a yellow heart.
fn flowers(mesh: &mut Mesh, tip: &Twig, tall: f32, detail: Detail, dice: &mut Dice) {
    let high = (tip.at.y / tall).clamp(0.0, 1.0);
    let phase = dice.unit();
    let (left, top) = quarter(0);
    for index in 0..detail.pick(2, 2, 1) {
        let loose = vec3(dice.around(0.0, 0.8), 0.0, dice.around(0.0, 0.8));
        let out = (tip.way + Vec3::Y * 0.4 + loose * (1.0 + index as f32)).normalize();
        let size = 0.24 * dice.range(0.8, 1.15);
        let centre = tip.at + tip.way * 0.10 + out * dice.range(0.05, 0.10);
        let right = Quat::from_axis_angle(out, dice.range(0.0, TAU)) * out.any_orthonormal_vector();
        let up = out.cross(right);
        let corner = |x: f32, y: f32, lift: f32| Corner {
            position: centre + (right * x + up * y) * 0.5 * size + out * lift * size,
            normal: (out + Vec3::Y * 0.3 + (right * x + up * y) * 0.4).normalize(),
            uv: vec2(left + 0.25 + 0.25 * x, top + 0.25 - 0.25 * y),
            colour: Vec3::splat(0.5),
            open: 1.0,
            sway: vec3(0.35 * high * high, 0.25, 0.3),
            phase,
            skin: Skin { layer: BLOOMS, glow: 0.3, roughness: 0.6 },
        };
        let flat = detail.pick(0.0, 0.0, 0.07);
        let edge = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].map(|(x, y)| mesh.add(corner(x, y, flat)));
        if detail == Detail::Low {
            let [a, b, c, d] = edge;
            mesh.cutout.extend([a, b, c, a, c, d]);
            continue;
        }
        let middle = mesh.add(corner(0.0, 0.0, 0.22));
        for side in 0..4 {
            mesh.cutout.extend([edge[side], edge[(side + 1) % 4], middle]);
        }
    }
}
