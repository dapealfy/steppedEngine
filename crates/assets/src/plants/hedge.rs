//! A metre of clipped hedge, to be put together to longer ones: the dark inside
//! of twigs and shade, and sprays of small leaves all over it. Some are in
//! flower, and one kind has young leaves that are orange.

use std::f32::consts::TAU;

use glam::{Quat, Vec3, vec2, vec3};

use super::{BLADE, SMALL_LEAVES, leaf_skin};
use crate::mesh::{Corner, Detail, Dice, Mesh, Skin, mix, smoothstep};

/// Half the length of a piece, half its width, and its height, in metres.
const LONG: f32 = 0.5;
const WIDE: f32 = 0.78;
const TALL: f32 = 0.86;

/// The tens of the seed say what kind it is: 0 for green leaves, 1 for flowers,
/// and 2 for orange ones.
pub fn hedge(seed: u32, detail: Detail) -> Mesh {
    let kind = seed / 10;
    let mut mesh = Mesh::default();
    inside(&mut mesh, kind, detail);
    // A place on its outside, and which way is out there.
    let on = |face: usize, a: f32, b: f32| match face {
        0 => (vec3(a * LONG, TALL - 0.05 * b * b, b * WIDE * 0.92), vec3(0.0, 1.0, 0.45 * b * b * b)),
        1 | 2 => {
            let side = if face == 1 { 1.0 } else { -1.0 };
            let y = 0.5 + 0.5 * b;
            (vec3(a * LONG, mix(0.06, TALL - 0.06, y), side * WIDE * (1.0 - 0.08 * y * y)), vec3(0.0, 0.15 + 0.35 * y * y, side))
        }
        _ => {
            let side = if face == 3 { 1.0 } else { -1.0 };
            (vec3(side * LONG, mix(0.08, TALL - 0.08, 0.5 + 0.5 * b), a * WIDE * 0.88), vec3(side, 0.15, 0.2 * a))
        }
    };
    let (dark, bright) = [
        (vec3(0.034, 0.078, 0.011), vec3(0.150, 0.250, 0.036)),
        (vec3(0.030, 0.072, 0.012), vec3(0.118, 0.215, 0.036)),
        (vec3(0.048, 0.066, 0.012), vec3(0.285, 0.142, 0.036)),
    ][kind.min(2) as usize];
    // How many sprays there are along and across the top, the sides and the ends.
    let counts = detail.pick([(5, 7), (5, 4), (6, 4)], [(3, 3), (3, 2), (2, 1)], [(2, 2), (2, 1), (1, 1)]);
    let size = detail.pick(0.40, 0.66, 1.0);
    for face in 0..5 {
        let (across, down) = counts[[0, 1, 1, 2, 2][face]];
        for index in 0..across * down {
            let mut dice = Dice::new(seed, (face * 1000 + index) as u32);
            let spread = |cell: usize, count: usize, luck: f32| ((cell as f32 + 0.5 + luck) / count as f32) * 2.0 - 1.0;
            let a = spread(index % across, across, dice.around(0.0, 0.42)).clamp(-1.0, 1.0);
            let b = spread(index / across, down, dice.around(0.0, 0.42)).clamp(-1.0, 1.0);
            let (place, out) = on(face, a, b);
            let out = out.normalize();
            let loose = vec3(dice.around(0.0, 0.55), dice.around(0.0, 0.40), dice.around(0.0, 0.55));
            let front = (out + loose).normalize();
            let spin = Quat::from_axis_angle(front, dice.range(0.0, TAU));
            let right = spin * front.any_orthonormal_vector();
            let up = front.cross(right);
            let size = size * dice.range(0.85, 1.2);
            let high = smoothstep(0.15, 0.95, place.y / TALL);
            let tint = dark.lerp(bright, (dice.unit() * 0.75 + 0.25) * mix(0.35, 1.0, high));
            let open = mix(0.45, 1.0, high);
            let phase = dice.unit();
            // One of the four sprays of the picture, or all of them for a large card.
            let (left, top, part) = if detail == Detail::Full {
                (0.5 * (dice.unit() * 2.0).floor(), 0.5 * (dice.unit() * 2.0).floor(), 0.5)
            } else {
                (0.0, 0.0, 1.0)
            };
            let centre = place - out * 0.02;
            let corner = |x: f32, y: f32| Corner {
                position: centre + (right * x + up * y) * 0.5 * size,
                normal: (out * 1.1 + front * 0.35 + (right * x + up * y) * 0.25).normalize(),
                uv: vec2(left + part * (0.5 + 0.5 * x), top + part * (0.5 - 0.5 * y)),
                colour: tint,
                open,
                sway: vec3(0.0, 0.05, 0.22 * high),
                phase,
                skin: Skin {
                    layer: SMALL_LEAVES,
                    glow: 0.5,
                    roughness: 0.5,
                },
            };
            let [a, b, c, d] = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].map(|(x, y)| mesh.add(corner(x, y)));
            mesh.cutout.extend([a, b, c, a, c, d]);
        }
    }
    if kind == 1 {
        flowers(&mut mesh, seed, detail, &on);
    }
    mesh
}

/// Bunches of bright pink bracts, most of them on the sunny top.
fn flowers(mesh: &mut Mesh, seed: u32, detail: Detail, on: &dyn Fn(usize, f32, f32) -> (Vec3, Vec3)) {
    let (every, bracts, size) = detail.pick((1, 6, 0.034), (2, 3, 0.060), (4, 2, 0.105));
    for bunch in (0..34_u32).step_by(every) {
        let mut dice = Dice::new(seed, 9000 + bunch);
        let face = if dice.chance(0.55) { 0 } else { 1 + (dice.unit() * 2.0) as usize };
        let (place, out) = on(face, dice.range(-1.0, 1.0), dice.range(if face == 0 { -1.0 } else { -0.2 }, 1.0));
        let tone = vec3(0.50, 0.035, 0.215).lerp(vec3(0.72, 0.150, 0.400), dice.unit());
        let phase = dice.unit();
        for _ in 0..bracts {
            let spread = 0.055 + size;
            let shift = vec3(dice.around(0.0, spread), dice.around(0.0, spread), dice.around(0.0, spread));
            let centre = place + out.normalize() * 0.05 + shift;
            let front = (out + shift * 9.0).normalize_or(out);
            let right = Quat::from_axis_angle(front, dice.range(0.0, TAU)) * front.any_orthonormal_vector();
            let up = front.cross(right);
            let size = size * dice.range(0.8, 1.25);
            let corner = |x: f32, y: f32| Corner {
                position: centre + (right * x + up * y) * size,
                normal: (front + out * 0.6).normalize(),
                uv: vec2(0.5 + 0.2 * x, 0.5 + 0.2 * y),
                colour: tone,
                open: 1.0,
                sway: vec3(0.0, 0.05, 0.25),
                phase,
                skin: leaf_skin(BLADE),
            };
            // A pointed leaf.
            let [a, b, c, d] = [(0.0, -1.0), (0.62, 0.05), (0.0, 1.1), (-0.62, 0.05)].map(|(x, y)| mesh.add(corner(x, y)));
            mesh.solid.extend([a, b, c, a, c, d]);
        }
    }
}

/// What one sees between the leaves.
fn inside(mesh: &mut Mesh, kind: u32, detail: Detail) {
    let outline = [
        vec2(0.66, -0.02),
        vec2(0.71, 0.40),
        vec2(0.66, 0.68),
        vec2(0.46, 0.78),
        vec2(-0.46, 0.78),
        vec2(-0.66, 0.68),
        vec2(-0.71, 0.40),
        vec2(-0.66, -0.02),
    ];
    let usual = if kind == 2 { vec3(0.088, 0.062, 0.015) } else { vec3(0.048, 0.090, 0.016) };
    // The fewer leaves there are in front of it, the more it looks like them.
    let colour = usual * detail.pick(0.62, 0.80, 1.15);
    let corner = |x: f32, at: glam::Vec2, normal: Vec3| Corner {
        position: vec3(x, at.y, at.x),
        normal,
        uv: vec2(x * 3.0, at.y * 3.0 + at.x),
        colour: colour * mix(0.5, 1.0, smoothstep(0.0, 0.7, at.y)),
        open: mix(0.25, detail.pick(0.5, 0.7, 0.95), smoothstep(0.0, 0.7, at.y)),
        sway: Vec3::ZERO,
        phase: 0.0,
        skin: Skin { layer: BLADE, glow: 0.1, roughness: 0.8 },
    };
    for pair in outline.windows(2) {
        let out = vec3(0.0, pair[0].x - pair[1].x, pair[1].y - pair[0].y).normalize();
        let [a, b] = [pair[0], pair[1]].map(|at| mesh.add(corner(-LONG, at, out)));
        let [c, d] = [pair[0], pair[1]].map(|at| mesh.add(corner(LONG, at, out)));
        mesh.solid.extend([a, b, d, a, d, c]);
    }
    for side in [-1.0, 1.0] {
        // Its ends are only seen where a hedge stops, and there in broad daylight.
        let ring = outline.map(|at| {
            let end = corner(side * LONG * 0.98, at, vec3(side, 0.25, 0.0).normalize());
            mesh.add(Corner { colour: end.colour * 1.5, open: 0.5 + 0.4 * at.y, ..end })
        });
        for step in 1..ring.len() - 1 {
            mesh.solid.extend([ring[0], ring[step], ring[step + 1]]);
        }
    }
}
