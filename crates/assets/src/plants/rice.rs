//! Clumps of rice, as they stand in rows in a paddy: just planted, in full leaf,
//! or ripe, with golden ears that hang over.

use std::f32::consts::TAU;

use glam::{Vec3, vec2, vec3};

use super::{BLADE, leaf_skin};
use crate::mesh::{Corner, Detail, Dice, Mesh, mix, smoothstep};

/// The tens of the seed say how old it is: 0 for young, 1 for lush, 2 for ripe.
/// The library has two forms of each age, as grow.wgsl expects.
pub fn rice(seed: u32, detail: Detail) -> Mesh {
    let age = (seed / 10).min(2) as usize;
    let mut mesh = Mesh::default();
    let tall = [0.34, 0.68, 0.80][age];
    let blades = [detail.pick(12, 7, 4), detail.pick(24, 12, 6), detail.pick(22, 11, 6)][age];
    let wide = detail.pick(1.0, 1.6, 3.0);
    let segments = detail.pick(4, 2, 1);
    let spread = [0.03, 0.055, 0.06][age];
    let (dark, light) = [
        (vec3(0.105, 0.205, 0.030), vec3(0.165, 0.290, 0.050)),
        (vec3(0.050, 0.120, 0.014), vec3(0.105, 0.205, 0.028)),
        (vec3(0.230, 0.200, 0.045), vec3(0.340, 0.270, 0.070)),
    ][age];
    for index in 0..blades {
        let mut dice = Dice::new(seed, index);
        let turn = TAU * (index as f32 + dice.unit()) / blades as f32;
        let out = vec3(turn.cos(), 0.0, turn.sin());
        let foot = out * dice.unit().sqrt() * spread;
        let across = out.cross(Vec3::Y);
        // Every third stalk of ripe rice carries an ear.
        let ear = age == 2 && index % 3 != 1;
        let length = tall * if ear { dice.range(0.85, 1.05) } else { dice.range(0.6, 1.0) };
        let bend = match (age, ear) {
            (0, _) => dice.range(0.12, 0.45),
            (_, false) => dice.range(0.2, 0.7),
            _ => dice.range(0.75, 1.15),
        };
        let half = 0.0042 * wide * dice.range(0.8, 1.25) * if ear { 1.7 } else { 1.0 };
        let tone = dark.lerp(light, dice.unit());
        let gold = vec3(0.46, 0.34, 0.10).lerp(vec3(0.36, 0.25, 0.07), dice.unit());
        let phase = dice.unit();
        let place = |t: f32| {
            let over = bend * t * t;
            let droop = if ear { 0.55 * smoothstep(0.55, 1.0, t) * t } else { 0.35 * over * t };
            foot + out * (0.62 * over * length) + Vec3::Y * (length * (t - 0.45 * droop) - 0.02)
        };
        let corner = |t: f32, side: f32| {
            let ahead = (place((t + 0.05).min(1.05)) - place((t - 0.05).max(0.0))).normalize();
            let face = ahead.cross(across);
            let face = if face.y < 0.0 { -face } else { face };
            // An ear is thickest near its end, and a blade at its foot.
            let full = if ear { mix(0.35, 1.3, smoothstep(0.55, 0.8, t)) * (1.0 - 0.5 * t.powi(6)) } else { 1.0 - t * t };
            let colour = if ear { tone.lerp(gold, smoothstep(0.5, 0.7, t)) } else { tone };
            Corner {
                position: place(t) + across * side * half * full,
                normal: (Vec3::Y * 0.8 + face * 0.4 + across * side * 0.25).normalize(),
                uv: vec2(0.5 + 0.5 * side, t * length * 4.0),
                colour: colour * mix(0.32, 1.0, smoothstep(0.0, 0.7, t)),
                open: mix(0.3, 1.0, smoothstep(0.0, 0.75, t)),
                sway: vec3(0.0, 0.0, t * t * 0.8),
                phase,
                skin: leaf_skin(BLADE),
            }
        };
        let mut last = [mesh.add(corner(0.0, -1.0)), mesh.add(corner(0.0, 1.0))];
        for segment in 1..=segments {
            let t = segment as f32 / segments as f32;
            if segment == segments && !ear {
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
