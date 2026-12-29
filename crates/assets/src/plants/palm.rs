//! Coconut palms: a bare, leaning trunk and a crown of feathers. Every leaflet
//! is a triangle mesh of its own, because solid leaves are faster to draw than
//! textures with holes, and look better up close.

use std::f32::consts::TAU;

use glam::{Quat, Vec3, vec2, vec3};

use super::{BLADE, GOLDEN_ANGLE, LEAFLET, PALM_BARK, leaf_skin};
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
    // Every leaf that fell left a scar around the trunk, which is a little wider there.
    let scars = (height / 0.17) as u32;
    let count = detail.pick(scars * 2, 11, 5);
    let rings: Vec<Ring> = (0..=count)
        .map(|index| {
            // Its foot bends the most, so coarser versions have most of their rings there.
            let t = (index as f32 / count as f32).powf(detail.pick(1.0, 1.6, 1.6));
            Ring {
                centre: trunk(t),
                radius: (0.165 * (1.0 - 0.35 * t) + 0.16 * (-t * 22.0).exp()) * if detail != Detail::Full { 1.02 } else if index % 2 == 0 { 1.045 } else { 1.0 },
                // Textures are multiplied by twice the tint. Moss darkens its foot.
                colour: vec3(0.190, 0.188, 0.176).lerp(vec3(0.150, 0.150, 0.115), (-t * 9.0).exp())
                    * if detail != Detail::Full { 0.94 } else if index % 2 == 0 { 0.74 } else { 1.14 }
                    * mix(0.88, 1.12, dice.unit()),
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
    mesh.tube(&rings, detail.pick(12, 8, 5), vec2(1.0, 1.0), bark);

    let crown = trunk(1.0);
    let upright = (crown - trunk(0.96)).normalize();
    // Every version has the same fronds in the same places.
    const FRONDS: u32 = 26;
    for index in 0..FRONDS {
        // The youngest stand upright in the middle, the oldest hang down.
        let age = (index as f32 + 0.5) / FRONDS as f32;
        frond(&mut mesh, seed, index, age, (crown, upright), detail);
    }
    fibres(&mut mesh, seed, (crown, upright), detail);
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
    // Young ones are fresh, the grown ones deep green.
    let green = vec3(0.125, 0.225, 0.036).lerp(vec3(0.066, 0.150, 0.026), smoothstep(0.0, 0.35, age));
    let green = green * dice.range(0.82, 1.18);
    let green = green.lerp(vec3(0.20, 0.21, 0.04), dice.unit().powi(2) * 0.5);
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

    let count = detail.pick(12, 6, 3);
    let rib: Vec<Ring> = (0..=count)
        .map(|index| {
            let s = index as f32 / count as f32;
            Ring {
                centre: along(s).0,
                // The foot of a frond is as wide as a hand, where it holds on to the trunk.
                radius: 0.034 * (1.0 - s).powf(0.8) + 0.004 + 0.045 * (-s * 15.0).exp(),
                colour: vec3(0.20, 0.24, 0.07).lerp(colour, 0.3).lerp(vec3(0.17, 0.115, 0.06), 0.8 * (-s * 11.0).exp().max(0.8 * dry)),
                open: light(s),
                sway: sway(s),
                phase,
            }
        })
        .collect();
    mesh.tube(&rib, detail.pick(4, 3, 3), vec2(1.0, 1.0), leaf_skin(BLADE));

    // What one sees has all of its leaflets, also from afar. For shadows a few wide ones will do.
    let pairs = detail.pick(46, 46, 11);
    let wide = detail.pick(1.0, 1.0, 3.4);
    for pair in 0..pairs {
        let s = mix(0.17, 0.995, (pair as f32 + 0.5) / pairs as f32);
        let (base, ahead) = along(s);
        let level = ahead.cross(Vec3::Y).normalize_or(out.cross(Vec3::Y));
        let level = Quat::from_axis_angle(ahead, roll * s) * level;
        let up = level.cross(ahead);
        for (hand, side) in [(0, level), (1, -level)] {
            let mut dice = Dice::new(seed, 10_000 + index * 256 + pair * (92 / pairs) + hand);
            let spread = mix(1.15, 0.5, s) + dice.around(0.0, 0.12);
            let lift = mix(0.5, 0.15, s) + dice.around(0.0, 0.15);
            let size = mix(0.6, 1.0, smoothstep(0.12, 0.4, s))
                * mix(1.0, 0.3, smoothstep(0.55, 1.0, s))
                * dice.range(0.88, 1.08);
            let reach = 0.92 * size;
            let way = ahead * spread.cos() + (side * lift.cos() + up * lift.sin()) * spread.sin();
            let sag = mix(0.22, 0.5, age) * dice.range(0.7, 1.3) + 0.5 * dry;
            let place = |t: f32| base + way * (reach * t) - Vec3::Y * (reach * sag * t * t);
            // Some points are dry, more of them on old fronds.
            let burnt = if dice.chance(mix(0.15, 0.7, age)) { 0.8 } else { 0.0 };
            let tone = dice.range(0.88, 1.12);
            let across = (ahead - way * ahead.dot(way)).normalize_or(up);
            let half = 0.026 * wide * mix(0.7, 1.0, size);
            let face = way.cross(across).normalize();
            let face = if face.dot(up) < 0.0 { -face } else { face };
            let corner = |t: f32, position: Vec3, normal: Vec3, u: f32| Corner {
                position,
                normal,
                uv: vec2(u, t * reach * 2.0),
                colour: colour.lerp(vec3(0.27, 0.18, 0.07), burnt * smoothstep(0.55, 1.0, t)) * mix(0.92, 1.12, t) * tone,
                open: light(s),
                sway: sway(s) + Vec3::Z * (0.25 + 0.75 * t),
                phase: phase + s * 0.6 + 0.3 * hand as f32,
                skin: Skin { layer: LEAFLET, glow: 0.6, roughness: 0.49 },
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
        // As wide as the folded one on the whole, though it begins at a point.
        let start = mesh.add(corner(0.0, place(0.0), face, 0.5));
        let [left, right] = [(-1.18, 0.0), (1.18, 1.0)].map(|(aside, u)| mesh.add(corner(0.42, place(0.42) + across * aside, face, u)));
        let end = mesh.add(corner(1.0, tip, face, 0.5));
        mesh.solid.extend([start, right, left, left, right, end]);
    }
}

/// The feet of fallen fronds and a brown cloth of fibres wrap the top of the trunk, and
/// old stalks of flowers hang out of it.
fn fibres(mesh: &mut Mesh, seed: u32, (crown, upright): (Vec3, Vec3), detail: Detail) {
    let mut dice = Dice::new(seed, 8);
    let brown = vec3(0.150, 0.098, 0.052);
    let skin = Skin { layer: BLADE, glow: 0.0, roughness: 0.95 };
    let ring = |centre: Vec3, radius: f32, colour: Vec3| Ring { centre, radius, colour, open: 0.42, sway: vec3(1.0, 0.03, 0.0), phase: 0.0 };
    let wrap = [(-0.62, 0.115), (-0.42, 0.165), (-0.12, 0.205), (0.16, 0.17), (0.38, 0.05)].map(|(up, wide)| ring(crown + upright * up, wide, brown));
    mesh.tube(&wrap, detail.pick(11, 8, 5), vec2(0.12, 0.3), skin);
    if detail == Detail::Low {
        return;
    }
    for index in 0..15 {
        let turn = index as f32 * GOLDEN_ANGLE;
        let out = vec3(turn.cos(), 0.0, turn.sin());
        let from = crown - upright * dice.range(0.05, 0.60);
        let long = dice.range(0.16, 0.38);
        let end = from + out * (0.16 + 0.45 * long) + upright * long * 0.8;
        let colour = brown * dice.range(0.8, 1.7);
        let start = from + out * 0.08;
        let rings = [ring(start, 0.060, colour), ring(start.lerp(end, 0.5) - upright * 0.01, 0.042, colour), ring(end, 0.018, colour * 0.6)];
        if detail == Detail::Full {
            mesh.tube(&rings, 5, vec2(0.1, 0.3), skin);
        } else {
            mesh.tube(&[rings[0], rings[2]], 3, vec2(0.1, 0.3), skin);
        }
    }
    for _ in 0..5 {
        let turn = dice.range(0.0, TAU);
        let out = vec3(turn.cos(), 0.0, turn.sin());
        for _ in 0..6 {
            let long = dice.range(0.45, 0.95);
            let aside = vec3(dice.around(0.0, 0.18), 0.0, dice.around(0.0, 0.18));
            let from = crown + out * 0.15;
            let steps: &[(f32, f32)] = detail.pick(&[(0.0, 0.010), (0.35, 0.007), (0.7, 0.005), (1.0, 0.003)], &[(0.0, 0.010), (0.55, 0.006), (1.0, 0.003)], &[]);
            let hang = |&(t, wide): &(f32, f32)| ring(from + (out * 0.42 + aside * 2.0) * (long * t) - Vec3::Y * (long * t * t * 1.1 - 0.12 * t), wide, brown * 1.5);
            let rings: Vec<Ring> = steps.iter().map(hang).collect();
            mesh.tube(&rings, 3, vec2(0.1, 0.3), skin);
        }
    }
}

/// Coconuts hang in bunches below the crown.
fn nuts(mesh: &mut Mesh, seed: u32, crown: Vec3, detail: Detail) {
    let mut dice = Dice::new(seed, 7);
    let count = dice.range(8.0, 17.0) as u32;
    let skin = Skin {
        layer: BLADE,
        glow: 0.0,
        roughness: 0.6,
    };
    for _ in 0..count {
        let turn = dice.range(0.0, TAU);
        let out = vec3(turn.cos(), 0.0, turn.sin());
        let centre = crown + out * dice.range(0.25, 0.42) - Vec3::Y * dice.range(0.18, 0.62);
        let size = dice.range(0.10, 0.14);
        let ripe = vec3(0.120, 0.185, 0.035).lerp(vec3(0.25, 0.17, 0.05), dice.unit().powi(2));
        let (steps, sides) = detail.pick((6, 8), (4, 5), (2, 4));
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
