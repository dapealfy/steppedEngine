//! Banana plants: a clump of soft stems with huge leaves that the wind has torn.

use std::f32::consts::TAU;

use glam::{Quat, Vec3, vec2, vec3};

use super::{BLADE, GOLDEN_ANGLE, leaf_skin};
use crate::mesh::{Corner, Detail, Dice, Mesh, Ring, Skin, mix, smoothstep};

pub fn banana(seed: u32, detail: Detail) -> Mesh {
    let mut mesh = Mesh::default();
    let mut dice = Dice::new(seed, 0);
    let stems = 2 + (dice.unit() * 3.0) as u32;
    let first = dice.range(0.0, TAU);
    for stem in 0..stems {
        // One tall stem, with younger ones around it.
        let size = if stem == 0 {
            dice.range(0.95, 1.2)
        } else {
            dice.range(0.35, 0.85)
        };
        let turn = first + stem as f32 * 2.2 + dice.around(0.0, 0.5);
        let out = if stem == 0 {
            0.0
        } else {
            dice.range(0.35, 0.7)
        };
        let foot = vec3(turn.cos(), 0.0, turn.sin()) * out;
        single(&mut mesh, seed, stem, (foot, size), detail);
    }
    mesh
}

fn single(mesh: &mut Mesh, seed: u32, stem: u32, (foot, size): (Vec3, f32), detail: Detail) {
    let mut dice = Dice::new(seed, 10 + stem);
    let tall = 2.3 * size;
    let towards = dice.range(0.0, TAU);
    let lean = vec3(towards.cos(), 0.0, towards.sin()) * tall * dice.range(0.02, 0.14);
    let trunk = |t: f32| foot + lean * t * t + Vec3::Y * (tall * t - 0.15 * (1.0 - t));
    let count = detail.pick(8, 4, 2);
    let rings: Vec<Ring> = (0..=count)
        .map(|index| {
            let t = index as f32 / count as f32;
            // Dead sheaths wrap its foot, and it gets greener upwards.
            let colour = vec3(0.115, 0.080, 0.035).lerp(vec3(0.155, 0.20, 0.055), t.powf(0.7));
            Ring {
                centre: trunk(t),
                radius: size * mix(0.125, 0.06, t) + 0.05 * size * (-t * 14.0).exp(),
                colour,
                open: mix(0.5, 0.7, t),
                sway: vec3(0.35 * t * t, 0.0, 0.0),
                phase: 0.0,
            }
        })
        .collect();
    let skin = Skin {
        layer: BLADE,
        glow: 0.0,
        roughness: 0.6,
    };
    mesh.tube(&rings, detail.pick(10, 6, 4), vec2(0.25, 0.8), skin);

    let leaves = detail.pick(9, 9, 8);
    for index in 0..leaves {
        let age = (index as f32 + 0.5) / leaves as f32;
        leaf(
            mesh,
            seed,
            stem * 32 + index,
            age,
            (trunk(1.0), size),
            detail,
        );
    }
}

fn leaf(
    mesh: &mut Mesh,
    seed: u32,
    index: u32,
    age: f32,
    (crown, size): (Vec3, f32),
    detail: Detail,
) {
    let mut dice = Dice::new(seed, 1000 + index);
    let turn = index as f32 * GOLDEN_ANGLE + dice.around(0.0, 0.4);
    let out = vec3(turn.cos(), 0.0, turn.sin());
    let rise = mix(1.42, 0.35, age) + dice.around(0.0, 0.15);
    let droop = mix(0.7, 1.9, age) * dice.range(0.85, 1.15);
    let length = 2.5 * size * mix(0.8, 1.0, smoothstep(0.0, 0.3, age)) * dice.range(0.88, 1.1);
    let half_width = 0.31 * size * dice.range(0.88, 1.12);
    let twist = dice.around(0.0, 0.5);
    let phase = dice.unit();
    let dry = smoothstep(0.85, 1.0, age) * dice.unit();
    let fresh = vec3(0.12, 0.215, 0.035).lerp(vec3(0.17, 0.26, 0.05), dice.unit() * 0.6);
    let colour = fresh.lerp(vec3(0.22, 0.15, 0.06), dry);

    const FINE: usize = 24;
    /// Share of the length that is a bare stalk.
    const STALK: f32 = 0.16;
    let mut spine = [(Vec3::ZERO, Vec3::X); FINE + 1];
    let mut at = crown - Vec3::Y * 0.12 * size;
    for (step, point) in spine.iter_mut().enumerate() {
        let s = step as f32 / FINE as f32;
        let angle = rise - droop * s.powf(1.7);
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
    let sway = |s: f32| vec3(0.35, s.powf(1.5), 0.0);
    let light = |s: f32| mix(0.4, 1.0, smoothstep(0.0, 0.3, s)) * mix(1.0, 0.8, age);

    let count = detail.pick(12, 7, 4);
    let rib: Vec<Ring> = (0..=count)
        .map(|index| {
            let s = index as f32 / count as f32;
            Ring {
                centre: along(s).0,
                radius: size * (0.028 * (1.0 - s).powf(0.7) + 0.003),
                colour: vec3(0.27, 0.33, 0.12).lerp(colour, 0.2 + 0.5 * dry),
                open: light(s),
                sway: sway(s),
                phase,
            }
        })
        .collect();
    mesh.tube(&rib, detail.pick(5, 4, 3), vec2(1.0, 1.0), leaf_skin(BLADE));

    let pieces = detail.pick(22, 10, 5);
    for (hand, sign) in [(0, 1.0), (1, -1.0)] {
        let mut dice = Dice::new(seed, 5000 + index * 2 + hand);
        // How far the edge hangs at each border between two pieces, and
        // whether the leaf is torn there. Old leaves are torn more often.
        let mut hang = || dice.range(0.08, 0.3) + 0.35 * dry;
        let borders: Vec<f32> = (0..=pieces).map(|_| hang()).collect();
        let torn: Vec<bool> = (0..=pieces)
            .map(|_| dice.chance(mix(0.08, 0.5, age) * detail.pick(1.0, 1.3, 1.0)))
            .collect();
        let width = |s: f32| {
            let t = (s - STALK) / (1.0 - STALK);
            half_width
                * (std::f32::consts::PI * t.powf(0.85))
                    .sin()
                    .max(0.0)
                    .powf(0.5)
        };
        for piece in 0..pieces {
            let border = |index: usize| mix(STALK, 1.0, index as f32 / pieces as f32);
            let (from, to) = (border(piece), border(piece + 1));
            let loose = torn[piece] || torn[piece + 1];
            let own = 0.5 * (borders[piece] + borders[piece + 1])
                + if loose { dice.range(0.0, 0.45) } else { 0.0 };
            // A tear opens towards the edge.
            let gap = (to - from) * 0.14;
            let ends = [
                (from, borders[piece], torn[piece], gap),
                (to, borders[piece + 1], torn[piece + 1], -gap),
            ];
            let mut rows = [[0; 3]; 2];
            for (row, (s, shared, torn, gap)) in rows.iter_mut().zip(ends) {
                let hang = if torn { own } else { shared };
                let (base, ahead) = along(s);
                let level = ahead.cross(Vec3::Y).normalize_or(out.cross(Vec3::Y)) * sign;
                let level = Quat::from_axis_angle(ahead, twist * s) * level;
                let up = level.cross(ahead) * sign;
                let edge = if torn { along(s + gap).0 } else { base };
                let wide = width(s);
                for (slot, t) in row.iter_mut().zip([0.0, 0.5, 1.0]) {
                    // It rises from the rib like a shallow V, then bends over.
                    let bend = 0.34 * t - hang * t * t * 1.7;
                    let slope = 0.34 - hang * t * 3.4;
                    let start = base.lerp(edge, t);
                    *slot = mesh.add(Corner {
                        position: start + (level + up * bend / t.max(0.01)) * (wide * t),
                        normal: (up - level * slope).normalize(),
                        // The veins run from the rib to the edge.
                        uv: vec2(s * length * 3.0, t),
                        colour: colour * mix(1.12, 0.92, t),
                        open: light(s),
                        sway: sway(s) + Vec3::Z * t * if torn { 1.0 } else { 0.45 },
                        phase: phase + s * 0.5 + 0.13 * piece as f32,
                        skin: leaf_skin(BLADE),
                    });
                }
            }
            let [a, b] = rows;
            for t in 0..2 {
                let (p, q, r, s) = (a[t], a[t + 1], b[t], b[t + 1]);
                if sign > 0.0 {
                    mesh.solid.extend([p, r, q, q, r, s]);
                } else {
                    mesh.solid.extend([p, q, r, q, s, r]);
                }
            }
        }
    }
}
