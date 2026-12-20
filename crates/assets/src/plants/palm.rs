//! Coconut palms: a bare, leaning trunk and a crown of feathers. Every leaflet
//! is a triangle mesh of its own, because solid leaves are faster to draw than
//! textures with holes, and look better up close.

use std::f32::consts::TAU;

use glam::{Quat, Vec3, vec2, vec3};

use super::{BLADE, GOLDEN_ANGLE, PALM_BARK, leaf_skin};
use crate::mesh::{Corner, Detail, Dice, Mesh, Ring, Skin, mix, smoothstep};

pub fn coconut_palm(seed: u32, detail: Detail) -> Mesh {
    let mut mesh = Mesh::default();
    let mut dice = Dice::new(seed, 0);
    let height = dice.range(9.0, 14.0);
    let lean = height * dice.range(0.08, 0.28);
    let towards = dice.range(0.0, TAU);
    let side = vec3(towards.cos(), 0.0, towards.sin());
    let wobble = dice.range(0.0, TAU);

    // Young palms grow at an angle, and straighten up towards the light.
    let trunk = |t: f32| {
        let out = lean * (1.0 - (1.0 - t).powi(2));
        let bow = 0.12 * (t * 5.0 + wobble).sin() * t;
        side * out + side.cross(Vec3::Y) * bow + Vec3::Y * (height * t - 0.4 * (1.0 - t))
    };
    let count = detail.pick(16, 9, 5);
    let rings: Vec<Ring> = (0..=count)
        .map(|index| {
            let t = index as f32 / count as f32;
            Ring {
                centre: trunk(t),
                radius: 0.165 * (1.0 - 0.35 * t) + 0.16 * (-t * 22.0).exp(),
                // Textures are multiplied by twice the tint.
                colour: Vec3::splat(mix(0.36, 0.48, t)),
                open: mix(0.65, 0.8, t),
                sway: vec3(t * t, 0.0, 0.0),
                phase: 0.0,
            }
        })
        .collect();
    let bark = Skin {
        layer: PALM_BARK,
        glow: 0.0,
        roughness: 0.9,
    };
    mesh.tube(&rings, detail.pick(12, 7, 5), vec2(1.0, 1.0), bark);

    let crown = trunk(1.0);
    let upright = (crown - trunk(0.96)).normalize();
    let fronds = detail.pick(26, 24, 20);
    for index in 0..fronds {
        // The youngest stand upright in the middle, the oldest hang down.
        let age = (index as f32 + 0.5) / fronds as f32;
        frond(&mut mesh, seed, index, age, (crown, upright), detail);
    }
    if detail != Detail::Low {
        nuts(&mut mesh, seed, crown, detail);
    }
    mesh
}

fn frond(
    mesh: &mut Mesh,
    seed: u32,
    index: u32,
    age: f32,
    (crown, upright): (Vec3, Vec3),
    detail: Detail,
) {
    let mut dice = Dice::new(seed, 100 + index);
    let turn = index as f32 * GOLDEN_ANGLE + dice.around(0.0, 0.3);
    let tilt = Quat::from_rotation_arc(Vec3::Y, upright);
    let out = tilt * vec3(turn.cos(), 0.0, turn.sin());
    let rise = mix(1.35, -0.6, age.powf(0.85)) + dice.around(0.0, 0.15);
    let droop = mix(0.75, 1.2, age) * dice.range(0.85, 1.15);
    let length = 4.6 * mix(0.7, 1.0, smoothstep(0.0, 0.25, age)) * dice.range(0.9, 1.08);
    let roll = dice.around(0.0, 0.5);
    let phase = dice.unit();
    // Old fronds turn yellow, and the oldest brown.
    let dry = smoothstep(0.86, 1.0, age) * dice.range(0.3, 1.0);
    let green = vec3(0.095, 0.165, 0.030) * dice.range(0.8, 1.15);
    let green = green.lerp(vec3(0.17, 0.19, 0.04), dice.unit() * 0.35);
    let colour = green.lerp(vec3(0.24, 0.16, 0.07), dry);

    const FINE: usize = 24;
    let mut spine = [(Vec3::ZERO, Vec3::X); FINE + 1];
    let mut at = crown;
    for (step, point) in spine.iter_mut().enumerate() {
        let s = step as f32 / FINE as f32;
        let angle = rise - droop * s.powf(1.5) * 1.35;
        let ahead = out * angle.cos() + Vec3::Y * angle.sin();
        *point = (at, ahead);
        at += ahead * (length / FINE as f32);
    }
    let along = |s: f32| {
        let at = s.clamp(0.0, 1.0) * FINE as f32;
        let index = (at as usize).min(FINE - 1);
        let (a, b) = (spine[index], spine[index + 1]);
        let t = at - index as f32;
        (a.0.lerp(b.0, t), a.1.lerp(b.1, t).normalize())
    };
    let sway = |s: f32| vec3(1.0, s.powf(1.4), 0.0);
    // Deep in the crown it is dark.
    let light = |s: f32| mix(0.35, 1.0, smoothstep(0.0, 0.35, s)) * mix(1.0, 0.75, age);

    let count = detail.pick(12, 7, 4);
    let rib: Vec<Ring> = (0..=count)
        .map(|index| {
            let s = index as f32 / count as f32;
            Ring {
                centre: along(s).0,
                radius: 0.045 * (1.0 - s).powf(0.8) + 0.004,
                colour: vec3(0.20, 0.22, 0.06).lerp(colour, 0.3),
                open: light(s),
                sway: sway(s),
                phase,
            }
        })
        .collect();
    mesh.tube(&rib, detail.pick(4, 3, 3), vec2(1.0, 1.0), leaf_skin(BLADE));

    let pairs = detail.pick(46, 26, 11);
    let wide = detail.pick(1.0, 1.65, 3.4);
    for pair in 0..pairs {
        let s = mix(0.17, 0.995, (pair as f32 + 0.5) / pairs as f32);
        let (base, ahead) = along(s);
        let level = ahead.cross(Vec3::Y).normalize_or(out.cross(Vec3::Y));
        let level = Quat::from_axis_angle(ahead, roll * s) * level;
        let up = level.cross(ahead);
        for (hand, side) in [(0, level), (1, -level)] {
            let mut dice = Dice::new(seed, 10_000 + index * 256 + pair * 2 + hand);
            let spread = mix(1.15, 0.5, s) + dice.around(0.0, 0.12);
            let lift = mix(0.5, 0.15, s) + dice.around(0.0, 0.15);
            let size = mix(0.6, 1.0, smoothstep(0.12, 0.4, s))
                * mix(1.0, 0.3, smoothstep(0.55, 1.0, s))
                * dice.range(0.88, 1.08);
            let reach = 0.92 * size;
            let way = ahead * spread.cos() + (side * lift.cos() + up * lift.sin()) * spread.sin();
            let sag = mix(0.22, 0.5, age) * dice.range(0.7, 1.3) + 0.5 * dry;
            let place = |t: f32| base + way * (reach * t) - Vec3::Y * (reach * sag * t * t);
            let across = (ahead - way * ahead.dot(way)).normalize_or(up);
            let half = 0.026 * wide * mix(0.7, 1.0, size);
            let face = way.cross(across).normalize();
            let face = if face.dot(up) < 0.0 { -face } else { face };
            let corner = |t: f32, position: Vec3, normal: Vec3, u: f32| Corner {
                position,
                normal,
                uv: vec2(u, t * reach * 2.0),
                colour: colour * mix(0.92, 1.12, t),
                open: light(s),
                sway: sway(s) + Vec3::Z * (0.25 + 0.75 * t),
                phase: phase + s * 0.6 + 0.3 * hand as f32,
                skin: leaf_skin(BLADE),
            };
            leaflet(mesh, detail, (&place, across * half, face), corner);
        }
    }
}

/// A narrow, pointed leaf. Up close it is folded along its middle.
fn leaflet(
    mesh: &mut Mesh,
    detail: Detail,
    (place, across, face): (&dyn Fn(f32) -> Vec3, Vec3, Vec3),
    corner: impl Fn(f32, Vec3, Vec3, f32) -> Corner,
) {
    let tip = place(1.0);
    if detail == Detail::Full {
        let fold = across.length() * 0.7;
        let lean = across.normalize_or(Vec3::X) * 0.55;
        let mut rows = [[0; 4]; 2];
        for (row, (t, width)) in rows.iter_mut().zip([(0.0, 0.55), (0.45, 1.0)]) {
            let middle = place(t) + face * (fold * width);
            let (left, right) = (place(t) - across * width, place(t) + across * width);
            *row = [
                mesh.add(corner(t, left, (face - lean).normalize(), 0.0)),
                mesh.add(corner(t, middle, (face - lean * 0.5).normalize(), 0.5)),
                mesh.add(corner(t, middle, (face + lean * 0.5).normalize(), 0.5)),
                mesh.add(corner(t, right, (face + lean).normalize(), 1.0)),
            ];
        }
        let end = mesh.add(corner(1.0, tip, face, 0.5));
        let [near, far] = rows;
        for side in [0, 2] {
            let (a, b) = (near[side], near[side + 1]);
            let (c, d) = (far[side], far[side + 1]);
            mesh.solid.extend([a, b, c, b, d, c, c, d, end]);
        }
    } else {
        let a = mesh.add(corner(0.0, place(0.0) - across * 0.6, face, 0.0));
        let b = mesh.add(corner(0.0, place(0.0) + across * 0.6, face, 1.0));
        let c = mesh.add(corner(0.5, place(0.5) - across, face, 0.0));
        let d = mesh.add(corner(0.5, place(0.5) + across, face, 1.0));
        let end = mesh.add(corner(1.0, tip, face, 0.5));
        mesh.solid.extend([a, b, c, b, d, c, c, d, end]);
    }
}

/// Coconuts hang in bunches below the crown.
fn nuts(mesh: &mut Mesh, seed: u32, crown: Vec3, detail: Detail) {
    let mut dice = Dice::new(seed, 7);
    let count = dice.range(5.0, 12.0) as u32;
    let skin = Skin {
        layer: BLADE,
        glow: 0.0,
        roughness: 0.6,
    };
    for _ in 0..count {
        let turn = dice.range(0.0, TAU);
        let out = vec3(turn.cos(), 0.0, turn.sin());
        let centre = crown + out * dice.range(0.22, 0.36) - Vec3::Y * dice.range(0.15, 0.55);
        let size = dice.range(0.10, 0.14);
        let ripe = vec3(0.10, 0.13, 0.03).lerp(vec3(0.22, 0.13, 0.05), dice.unit());
        let (steps, sides) = detail.pick((6, 8), (3, 5), (2, 4));
        let rings: Vec<Ring> = (0..=steps)
            .map(|step| {
                let angle = step as f32 / steps as f32 * std::f32::consts::PI;
                Ring {
                    centre: centre - Vec3::Y * (size * 1.15 * angle.cos()),
                    radius: (size * angle.sin()).max(0.002),
                    colour: ripe,
                    open: 0.45,
                    sway: vec3(1.0, 0.05, 0.0),
                    phase: 0.0,
                }
            })
            .collect();
        mesh.tube(&rings, sides, vec2(1.0, 1.0), skin);
    }
}
