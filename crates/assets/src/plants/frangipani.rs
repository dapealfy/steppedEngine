//! The frangipani, kamboja in Indonesia, which grows in every temple garden:
//! thick grey branches that fork again and again, with a star of long leaves
//! and white flowers with a yellow heart at each tip.

use std::f32::consts::TAU;

use glam::{Quat, Vec3, vec2, vec3};

use super::{BLADE, GOLDEN_ANGLE, SMALL_LEAVES, TREE_BARK, leaf_skin};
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
    let sides = detail.pick(9, 6, 4);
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
                if level < 3 || detail != Detail::Low {
                    let sides = if level < 2 { sides } else { detail.pick(6, 4, 3) };
                    let start = twig.at - twig.way * twig.radius * 0.3;
                    let rings = [ring(start, radius * 1.12), ring(middle, radius), ring(end, radius * 0.92)];
                    let rings: &[Ring] = &rings;
                    if detail == Detail::Low {
                        mesh.tube(&[ring(start, radius * 1.1), ring(end, radius)], sides, vec2(0.9, 0.9), bark);
                    } else {
                        mesh.tube(rings, sides, vec2(0.9, 0.9), bark);
                    }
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
    if detail == Detail::Low {
        // A few cards with many leaves on each.
        for card in 0..2 {
            let turn = dice.range(0.0, TAU);
            let face = (Vec3::Y + vec3(turn.cos(), 0.0, turn.sin()) * 0.7 * card as f32).normalize();
            let right = face.any_orthonormal_vector();
            let up = face.cross(right);
            let tint = dark.lerp(bright, dice.unit());
            let edge = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].map(|(x, y)| {
                mesh.add(Corner {
                    position: tip.at + (right * x + up * y) * 0.36,
                    normal: (Vec3::Y * 0.7 + face * 0.4).normalize(),
                    uv: vec2(0.5 + 0.5 * x, 0.5 - 0.5 * y),
                    colour: tint,
                    open: mix(0.5, 1.0, high),
                    sway,
                    phase,
                    skin: Skin { layer: SMALL_LEAVES, glow: 0.55, roughness: 0.5 },
                })
            });
            let [a, b, c, d] = edge;
            mesh.cutout.extend([a, b, c, a, c, d]);
        }
        return;
    }
    let count = detail.pick(14, 8, 0);
    let around = tip.way.any_orthonormal_vector();
    for leaf in 0..count {
        let turn = Quat::from_axis_angle(tip.way, leaf as f32 * GOLDEN_ANGLE + dice.around(0.0, 0.25));
        let out = turn * around;
        // The youngest ones point up, the others lie almost flat.
        let t = leaf as f32 / count as f32;
        let rise = mix(-0.15, 0.95, t) + dice.around(0.0, 0.2);
        let way = (out + tip.way * rise).normalize();
        let long = dice.range(0.26, 0.38) * mix(1.0, 0.7, t);
        let wide = long * detail.pick(0.27, 0.36, 0.0);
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

/// A few flowers above the leaves, each with five petals like a small wheel.
fn flowers(mesh: &mut Mesh, tip: &Twig, tall: f32, detail: Detail, dice: &mut Dice) {
    let high = (tip.at.y / tall).clamp(0.0, 1.0);
    let phase = dice.unit();
    let white = vec3(0.86, 0.83, 0.74);
    let heart = vec3(0.86, 0.52, 0.045);
    for _ in 0..detail.pick(6, 3, 1) {
        let out = vec3(dice.around(0.0, 1.0), dice.range(0.4, 1.1), dice.around(0.0, 1.0)).normalize();
        let centre = tip.at + tip.way * 0.09 + out * dice.range(0.07, 0.13);
        let right = Quat::from_axis_angle(out, dice.range(0.0, TAU)) * out.any_orthonormal_vector();
        let up = out.cross(right);
        let size = detail.pick(0.042, 0.055, 0.105) * dice.range(0.85, 1.15);
        let petals = detail.pick(5, 4, 3);
        let corner = |at: Vec3, colour: Vec3, u: f32| Corner {
            position: at,
            normal: (out + Vec3::Y * 0.3).normalize(),
            uv: vec2(0.5 + 0.2 * u, 0.5),
            colour,
            open: 1.0,
            sway: vec3(0.35 * high * high, 0.25, 0.3),
            phase,
            skin: Skin { layer: BLADE, glow: 0.35, roughness: 0.6 },
        };
        let middle = mesh.add(corner(centre, heart, 0.0));
        for petal in 0..petals {
            let turn = petal as f32 / petals as f32 * TAU;
            let at = |angle: f32, r: f32, lift: f32| centre + (right * angle.cos() + up * angle.sin()) * r * size + out * lift * size;
            let wide = TAU / petals as f32 * 0.52;
            let a = mesh.add(corner(at(turn - 0.55 * wide, 0.72, 0.16), white.lerp(heart, 0.12), -1.0));
            let b = mesh.add(corner(at(turn + 0.05, 1.12, 0.30), white, 0.0));
            let c = mesh.add(corner(at(turn + wide, 0.80, 0.30), white, 1.0));
            mesh.solid.extend([middle, a, b, middle, b, c]);
        }
    }
}
