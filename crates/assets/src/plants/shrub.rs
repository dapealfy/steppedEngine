//! Shrubs as people plant them between roads and in gardens: a few soft domes
//! that grew into each other, covered with sprays of leaves, and with twigs that
//! stick out because nobody cut them for a while.

use std::f32::consts::TAU;

use glam::{Quat, Vec3, vec2, vec3};

use super::{BLADE, GOLDEN_ANGLE, LEAVES, SMALL_LEAVES, leaf_skin};
use crate::mesh::{Corner, Detail, Dice, Mesh, Skin, mix, smoothstep};

/// One part of its crown: where its middle is, and how far it reaches.
type Dome = (Vec3, Vec3);

/// The tens of the seed say what kind it is: 0 for small green leaves, 1 for
/// pink flowers, 2 for young leaves that are orange, 3 for large leaves.
pub fn shrub(seed: u32, detail: Detail) -> Mesh {
    let kind = seed / 10;
    let mut dice = Dice::new(seed, 0);
    let tall = dice.range(0.86, 1.18);
    let wide = dice.range(0.66, 0.84);
    let mut domes: Vec<Dome> = vec![(Vec3::Y * tall * 0.50, vec3(wide * 0.70, tall * 0.48, wide * 0.70))];
    for index in 0..6 {
        let turn = index as f32 * GOLDEN_ANGLE + dice.around(0.0, 0.6);
        let out = wide * dice.range(0.34, 0.66);
        let round = wide * dice.range(0.36, 0.56);
        let centre = vec3(turn.cos() * out, tall * dice.range(0.26, 0.62), turn.sin() * out);
        domes.push((centre, vec3(round, tall * dice.range(0.24, 0.40), round * dice.range(0.8, 1.15))));
    }
    let mut mesh = Mesh::default();
    let (dark, bright) = [
        (vec3(0.026, 0.058, 0.010), vec3(0.128, 0.206, 0.030)),
        (vec3(0.024, 0.054, 0.011), vec3(0.100, 0.178, 0.030)),
        (vec3(0.036, 0.054, 0.010), vec3(0.240, 0.138, 0.034)),
        (vec3(0.034, 0.074, 0.014), vec3(0.150, 0.245, 0.040)),
    ][kind.min(3) as usize];
    inside(&mut mesh, &domes, tall, dark.lerp(bright, 0.12), detail);
    let layer = if kind == 3 { LEAVES } else { SMALL_LEAVES };
    let look = Look { tall, dark, bright, layer };
    let (count, size) = detail.pick((210, 0.37), (104, 0.52), (30, 0.92));
    for index in 0..count {
        let mut dice = Dice::new(seed, 100 + index);
        let Some((place, out)) = on_a_dome(&domes, &mut dice) else {
            continue;
        };
        let loose = vec3(dice.around(0.0, 0.8), dice.around(0.0, 0.5), dice.around(0.0, 0.8));
        let front = (out + loose).normalize_or(out);
        let up = Quat::from_axis_angle(front, dice.range(0.0, TAU)) * front.any_orthonormal_vector();
        let place = place + out * dice.around(0.0, 0.05);
        spray(&mut mesh, &look, place, front, up, out, size * dice.range(0.8, 1.25), detail, &mut dice);
    }
    // Long twigs that nobody has cut.
    for index in 0..detail.pick(26, 9, 3) {
        let mut dice = Dice::new(seed, 5000 + index);
        let Some((place, out)) = on_a_dome(&domes, &mut dice) else {
            continue;
        };
        let way = (out + Vec3::Y * dice.range(0.2, 0.9) + vec3(dice.around(0.0, 0.4), 0.0, dice.around(0.0, 0.4))).normalize();
        let front = way.cross(vec3(dice.around(0.0, 1.0), 0.3, dice.around(0.0, 1.0))).normalize_or(Vec3::X);
        let size = detail.pick(0.34, 0.48, 0.7) * dice.range(0.75, 1.2);
        spray(&mut mesh, &look, place + way * 0.30 * size, front, way, out, size, detail, &mut dice);
    }
    if kind == 1 {
        flowers(&mut mesh, seed, &domes, detail);
    }
    mesh
}

struct Look {
    tall: f32,
    dark: Vec3,
    bright: Vec3,
    layer: u8,
}

/// A place on the outside of the crown, and which way is out there. Places inside
/// of another dome do not count, and hardly anything grows on the underside.
fn on_a_dome(domes: &[Dome], dice: &mut Dice) -> Option<(Vec3, Vec3)> {
    let (centre, size) = domes[(dice.unit() * domes.len() as f32) as usize % domes.len()];
    let y = dice.range(-0.55, 1.0);
    let turn = dice.range(0.0, TAU);
    let around = (1.0 - y * y).sqrt();
    let way = vec3(turn.cos() * around, y, turn.sin() * around);
    let place = centre + way * size;
    let hidden = domes.iter().any(|&(other, reach)| other != centre && ((place - other) / reach).length() < 0.82);
    if hidden || place.y < 0.03 {
        return None;
    }
    Some((place, (way / size).normalize()))
}

/// A card with one spray of leaves, or with four of them if it is a coarse one.
#[allow(clippy::too_many_arguments)]
fn spray(mesh: &mut Mesh, look: &Look, centre: Vec3, front: Vec3, up: Vec3, out: Vec3, size: f32, detail: Detail, dice: &mut Dice) {
    let up = (up - front * up.dot(front)).normalize_or(front.any_orthonormal_vector());
    let right = up.cross(front);
    let high = smoothstep(0.05, 0.95, centre.y / look.tall) * mix(0.6, 1.0, smoothstep(-0.4, 0.5, out.y));
    let tint = look.dark.lerp(look.bright, dice.unit() * mix(0.30, 1.0, high) + 0.12 * high);
    let open = mix(0.30, 1.0, high);
    let phase = dice.unit();
    let (left, top, part) = if detail == Detail::Low {
        (0.0, 0.0, 1.0)
    } else {
        (0.5 * (dice.unit() * 2.0).floor(), 0.5 * (dice.unit() * 2.0).floor(), 0.5)
    };
    let flip = if dice.chance(0.5) { -1.0 } else { 1.0 };
    let corner = |x: f32, y: f32, lift: f32| Corner {
        position: centre + (right * x * flip + up * y) * 0.5 * size + front * lift * size,
        normal: (out * 0.95 + front * 0.4 + (right * x * flip + up * y) * 0.3).normalize(),
        uv: vec2(left + part * (0.5 + 0.5 * x), top + part * (0.5 - 0.5 * y)),
        colour: tint,
        open,
        sway: vec3(0.0, 0.18 * high, 0.40),
        phase,
        skin: Skin {
            layer: look.layer,
            glow: 0.55,
            roughness: 0.5,
        },
    };
    let edge = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].map(|(x, y)| mesh.add(corner(x, y, 0.0)));
    if detail == Detail::Full {
        // It bulges, or it would look like paper.
        let middle = mesh.add(corner(0.0, 0.1, 0.16));
        for side in 0..4 {
            mesh.cutout.extend([edge[side], edge[(side + 1) % 4], middle]);
        }
    } else {
        let [a, b, c, d] = edge;
        mesh.cutout.extend([a, b, c, a, c, d]);
    }
}

/// The shade between the leaves, so that one does not see through.
fn inside(mesh: &mut Mesh, domes: &[Dome], tall: f32, colour: Vec3, detail: Detail) {
    let (rows, sides) = detail.pick((5, 9), (4, 7), (3, 6));
    let share = detail.pick(0.54, 0.60, 0.84);
    let bright = detail.pick(0.26, 0.36, 1.05);
    for &(centre, size) in &domes[..detail.pick(7, 5, 3)] {
        let first = mesh.corners.len() as u32;
        for row in 0..=rows {
            let slope = mix(-1.35, 1.571, row as f32 / rows as f32);
            for side in 0..=sides {
                let turn = side as f32 / sides as f32 * TAU;
                let way = vec3(turn.cos() * slope.cos(), slope.sin(), turn.sin() * slope.cos());
                let place = (centre + way * size * share).max(vec3(f32::MIN, -0.02, f32::MIN));
                let high = smoothstep(0.0, 0.9, place.y / tall);
                mesh.add(Corner {
                    position: place,
                    normal: way,
                    uv: vec2(turn, slope),
                    colour: colour * bright * mix(0.5, 1.0, high),
                    open: mix(0.10, detail.pick(0.25, 0.35, 0.85), high),
                    sway: Vec3::ZERO,
                    phase: 0.0,
                    skin: Skin { layer: BLADE, glow: 0.0, roughness: 0.9 },
                });
            }
        }
        let width = sides + 1;
        for row in 0..rows {
            for side in 0..sides {
                let a = first + row * width + side;
                let (b, c, d) = (a + 1, a + width, a + width + 1);
                mesh.solid.extend([a, c, b, b, c, d]);
            }
        }
    }
}

/// Bunches of bright pink bracts, most of them where the sun is.
fn flowers(mesh: &mut Mesh, seed: u32, domes: &[Dome], detail: Detail) {
    let (every, bracts, size) = detail.pick((1, 6, 0.030), (2, 3, 0.055), (4, 2, 0.100));
    for bunch in (0..46_u32).step_by(every) {
        let mut dice = Dice::new(seed, 9000 + bunch);
        let Some((place, out)) = on_a_dome(domes, &mut dice) else {
            continue;
        };
        if out.y < -0.1 {
            continue;
        }
        let tone = vec3(0.50, 0.035, 0.215).lerp(vec3(0.72, 0.150, 0.400), dice.unit());
        let phase = dice.unit();
        for _ in 0..bracts {
            let spread = 0.05 + size;
            let shift = vec3(dice.around(0.0, spread), dice.around(0.0, spread), dice.around(0.0, spread));
            let centre = place + out * dice.range(0.05, 0.12) + shift;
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
                sway: vec3(0.0, 0.15, 0.35),
                phase,
                skin: leaf_skin(BLADE),
            };
            // A pointed leaf.
            let [a, b, c, d] = [(0.0, -1.0), (0.62, 0.05), (0.0, 1.1), (-0.62, 0.05)].map(|(x, y)| mesh.add(corner(x, y)));
            mesh.solid.extend([a, b, c, a, c, d]);
        }
    }
}
