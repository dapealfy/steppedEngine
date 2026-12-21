//! Tufts of grass, and patches of a lawn. Each blade is a narrow strip that
//! bends over.

use std::f32::consts::TAU;

use glam::{Vec3, vec2, vec3};

use super::{BLADE, leaf_skin};
use crate::mesh::{Corner, Detail, Dice, Mesh, mix, smoothstep};

/// `tall` is the height of the longest blades, in metres.
pub fn grass(seed: u32, tall: f32, detail: Detail) -> Mesh {
    let blades = detail.pick(26, 13, 6);
    let wide = detail.pick(1.0, 1.5, 2.6);
    grown(seed, tall, 0.2, blades, wide, detail.pick(4, 2, 1))
}

/// A patch of a lawn that was mown some weeks ago.
pub fn turf(seed: u32, detail: Detail) -> Mesh {
    let blades = detail.pick(230, 100, 40);
    let wide = detail.pick(1.15, 1.9, 3.6);
    grown(seed, 0.19, 0.36, blades, wide, detail.pick(2, 1, 1))
}

/// So many blades on a disc that reaches `reach` metres from its middle.
fn grown(seed: u32, tall: f32, reach: f32, blades: u32, wide: f32, segments: u32) -> Mesh {
    let mut mesh = Mesh::default();
    for index in 0..blades {
        let mut dice = Dice::new(seed, index);
        let turn = dice.range(0.0, TAU);
        let out = vec3(turn.cos(), 0.0, turn.sin());
        let foot = out * dice.unit().sqrt() * reach;
        let facing = turn + dice.around(0.0, 1.2);
        let lean = vec3(facing.cos(), 0.0, facing.sin());
        let across = lean.cross(Vec3::Y);
        let length = tall * dice.range(0.45, 1.0);
        let bend = dice.range(0.15, 0.75);
        let half = 0.0045 * wide * dice.range(0.7, 1.3) * (tall / 0.35).sqrt();
        let dry = if dice.chance(0.12) { dice.unit() } else { 0.0 };
        let tip = vec3(0.115, 0.170, 0.036).lerp(vec3(0.165, 0.195, 0.050), dice.unit());
        let tip = tip.lerp(vec3(0.30, 0.24, 0.12), dry);
        let phase = dice.unit();
        let place = |t: f32| {
            let up = length * t * (1.0 - 0.35 * bend * t * t);
            foot + lean * (bend * length * t * t) + Vec3::Y * (up - 0.02)
        };
        let corner = |t: f32, side: f32| {
            let slope = lean * (2.0 * bend * t) + Vec3::Y * (1.0 - 1.05 * bend * t * t);
            let face = slope.normalize().cross(across);
            let face = if face.y < 0.0 { -face } else { face };
            Corner {
                position: place(t) + across * side * half * (1.0 - t * t),
                // Mostly upwards, so that grass is lit like the ground it grows on.
                normal: (Vec3::Y * 0.9 + face * 0.4 + across * side * 0.25).normalize(),
                uv: vec2(0.5 + 0.5 * side, t * length * 4.0),
                colour: tip * mix(0.28, 1.0, smoothstep(0.0, 0.75, t)),
                open: mix(0.35, 1.0, smoothstep(0.0, 0.7, t)),
                sway: vec3(0.0, 0.0, t * t * (0.5 + 0.5 * length / tall)),
                phase,
                skin: leaf_skin(BLADE),
            }
        };
        let mut last = [mesh.add(corner(0.0, -1.0)), mesh.add(corner(0.0, 1.0))];
        for segment in 1..=segments {
            let t = segment as f32 / segments as f32;
            if segment == segments {
                let end = mesh.add(corner(1.0, 0.0));
                mesh.solid.extend([last[0], last[1], end]);
            } else {
                let next = [mesh.add(corner(t, -1.0)), mesh.add(corner(t, 1.0))];
                let [a, b, c, d] = [last[0], last[1], next[0], next[1]];
                mesh.solid.extend([a, b, c, b, d, c]);
                last = next;
            }
        }
    }
    mesh
}
