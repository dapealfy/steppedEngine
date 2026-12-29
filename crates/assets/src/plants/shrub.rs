//! Shrubs as people plant them between roads and in gardens: a few soft domes
//! that grew into each other, covered with sprays of leaves, and with twigs that
//! stick out because nobody cut them for a while.

use std::f32::consts::TAU;

use glam::{Quat, Vec3, vec2, vec3};

use super::{BLOOMS, GLOSSY, GOLDEN_ANGLE, LEAVES, TOOTHED, quarter};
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
        (vec3(0.27, 0.30, 0.27), vec3(0.62, 0.68, 0.55)),
        (vec3(0.27, 0.31, 0.29), vec3(0.62, 0.70, 0.56)),
        (vec3(0.30, 0.28, 0.24), vec3(1.00, 0.52, 0.42)),
        (vec3(0.28, 0.32, 0.29), vec3(0.62, 0.70, 0.55)),
    ][kind.min(3) as usize];
    let layer = [GLOSSY, TOOTHED, GLOSSY, LEAVES][kind.min(3) as usize];
    // The second version has the same sprays as the first, only flat ones. The third has a few large
    // cards with four sprays each. It throws the shadows, and stands in for shrubs that are tiny.
    let card = detail.pick(Card::Bent, Card::Flat, Card::Four);
    // The shade between the leaves is made of leaves, too.
    let shade = Look { tall: 4.0 * tall, dark: dark * 0.42, bright: dark, layer };
    for index in 0..detail.pick(90, 90, 16) {
        let mut dice = Dice::new(seed, 20_000 + index);
        let (centre, size) = domes[(dice.unit() * domes.len() as f32) as usize % domes.len()];
        let turn = dice.range(0.0, TAU);
        let way = vec3(turn.cos(), dice.range(-0.4, 1.0), turn.sin()).normalize();
        let place = centre + way * size * dice.range(0.10, 0.72);
        let front = (way + vec3(dice.around(0.0, 1.2), dice.around(0.0, 1.2), dice.around(0.0, 1.2))).normalize_or(way);
        let up = Quat::from_axis_angle(front, dice.range(0.0, TAU)) * front.any_orthonormal_vector();
        let size = detail.pick(0.42, 0.42, 0.95) * dice.range(0.85, 1.2);
        spray(&mut mesh, &shade, place, front, up, way, size, detail.pick(Card::Flat, Card::Flat, Card::Four), &mut dice);
    }
    let look = Look { tall, dark, bright, layer };
    let (count, size) = detail.pick((210, 0.37), (210, 0.37), (30, 0.92));
    for index in 0..count {
        let mut dice = Dice::new(seed, 100 + index);
        let Some((place, out)) = on_a_dome(&domes, &mut dice) else {
            continue;
        };
        let loose = vec3(dice.around(0.0, 0.8), dice.around(0.0, 0.5), dice.around(0.0, 0.8));
        let front = (out + loose).normalize_or(out);
        let up = Quat::from_axis_angle(front, dice.range(0.0, TAU)) * front.any_orthonormal_vector();
        let place = place + out * dice.around(0.0, 0.05);
        spray(&mut mesh, &look, place, front, up, out, size * dice.range(0.8, 1.25), card, &mut dice);
    }
    // Long twigs that nobody has cut.
    for index in 0..detail.pick(26, 26, 3) {
        let mut dice = Dice::new(seed, 5000 + index);
        let Some((place, out)) = on_a_dome(&domes, &mut dice) else {
            continue;
        };
        let way = (out + Vec3::Y * dice.range(0.2, 0.9) + vec3(dice.around(0.0, 0.4), 0.0, dice.around(0.0, 0.4))).normalize();
        let front = way.cross(vec3(dice.around(0.0, 1.0), 0.3, dice.around(0.0, 1.0))).normalize_or(Vec3::X);
        let size = detail.pick(0.34, 0.34, 0.7) * dice.range(0.75, 1.2);
        spray(&mut mesh, &look, place + way * 0.30 * size, front, way, out, size, card, &mut dice);
    }
    if kind == 1 {
        flowers(&mut mesh, seed, &domes, detail);
    }
    mesh
}

/// What a card shows.
#[derive(Clone, Copy, PartialEq)]
enum Card {
    /// A spray that bulges, or it would look like paper.
    Bent,
    Flat,
    /// Four sprays beside each other.
    Four,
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

#[allow(clippy::too_many_arguments)]
fn spray(mesh: &mut Mesh, look: &Look, centre: Vec3, front: Vec3, up: Vec3, out: Vec3, size: f32, card: Card, dice: &mut Dice) {
    let up = (up - front * up.dot(front)).normalize_or(front.any_orthonormal_vector());
    let right = up.cross(front);
    let high = smoothstep(0.05, 0.95, centre.y / look.tall) * mix(0.6, 1.0, smoothstep(-0.4, 0.5, out.y));
    let tint = look.dark.lerp(look.bright, dice.unit() * mix(0.30, 1.0, high) + 0.12 * high);
    let open = mix(0.30, 1.0, high);
    let phase = dice.unit();
    let (left, top, part) = if card == Card::Four {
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
    if card == Card::Bent {
        let middle = mesh.add(corner(0.0, 0.1, 0.16));
        for side in 0..4 {
            mesh.cutout.extend([edge[side], edge[(side + 1) % 4], middle]);
        }
    } else {
        let [a, b, c, d] = edge;
        mesh.cutout.extend([a, b, c, a, c, d]);
    }
}

/// Bunches of bougainvillea, most of them where the sun is.
fn flowers(mesh: &mut Mesh, seed: u32, domes: &[Dome], detail: Detail) {
    let (every, size) = detail.pick((1, 0.21), (1, 0.21), (5, 0.48));
    for bunch in (0..150_u32).step_by(every) {
        let mut dice = Dice::new(seed, 9000 + bunch);
        let Some((place, out)) = on_a_dome(domes, &mut dice) else {
            continue;
        };
        if out.y < -0.1 {
            continue;
        }
        let phase = dice.unit();
        let loose = vec3(dice.around(0.0, 0.5), dice.around(0.0, 0.5), dice.around(0.0, 0.5));
        let front = (out + loose).normalize_or(out);
        let right = Quat::from_axis_angle(front, dice.range(0.0, TAU)) * front.any_orthonormal_vector();
        let up = front.cross(right);
        let size = size * dice.range(0.75, 1.25);
        let centre = place + out * 0.10;
        let (left, top) = quarter(1);
        let tint = Vec3::splat(0.5 * dice.range(0.8, 1.15));
        let corner = |x: f32, y: f32, lift: f32| Corner {
            position: centre + (right * x + up * y) * 0.5 * size + front * lift * size,
            normal: (out + front * 0.5 + (right * x + up * y) * 0.3).normalize(),
            uv: vec2(left + 0.25 + 0.25 * x, top + 0.25 - 0.25 * y),
            colour: tint,
            open: 1.0,
            sway: vec3(0.0, 0.15, 0.35),
            phase,
            skin: Skin { layer: BLOOMS, glow: 0.4, roughness: 0.6 },
        };
        let edge = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].map(|(x, y)| mesh.add(corner(x, y, 0.0)));
        if detail == Detail::Full {
            let middle = mesh.add(corner(0.0, 0.0, 0.18));
            for side in 0..4 {
                mesh.cutout.extend([edge[side], edge[(side + 1) % 4], middle]);
            }
        } else {
            let [a, b, c, d] = edge;
            mesh.cutout.extend([a, b, c, a, c, d]);
        }
    }
}
