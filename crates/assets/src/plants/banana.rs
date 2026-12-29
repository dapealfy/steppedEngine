//! Banana plants: a clump of soft stems with huge leaves. The wind tears them
//! along their veins into strips, each of which hangs in its own way.

use std::f32::consts::{PI, TAU};

use glam::{Quat, Vec3, vec2, vec3};

use super::{BANANA, BLADE, GOLDEN_ANGLE, SHEATHS, leaf_skin};
use crate::mesh::{Corner, Detail, Dice, Mesh, Ring, Skin, mix, smoothstep};

pub fn banana(seed: u32, detail: Detail) -> Mesh {
    let mut mesh = Mesh::default();
    let mut dice = Dice::new(seed, 0);
    let stems = 2 + (dice.unit() * 3.0) as u32;
    let first = dice.range(0.0, TAU);
    for stem in 0..stems {
        // One tall stem, with younger ones around it.
        let size = if stem == 0 { dice.range(1.0, 1.25) } else { dice.range(0.35, 0.85) };
        let turn = first + stem as f32 * 2.2 + dice.around(0.0, 0.5);
        let out = if stem == 0 { 0.0 } else { dice.range(0.35, 0.7) };
        let foot = vec3(turn.cos(), 0.0, turn.sin()) * out;
        single(&mut mesh, seed, stem, (foot, size), detail);
    }
    mesh
}

fn single(mesh: &mut Mesh, seed: u32, stem: u32, (foot, size): (Vec3, f32), detail: Detail) {
    let mut dice = Dice::new(seed, 10 + stem);
    let tall = 2.3 * size;
    let towards = dice.range(0.0, TAU);
    let side = vec3(towards.cos(), 0.0, towards.sin());
    let lean = side * tall * dice.range(0.02, 0.14);
    let trunk = |t: f32| foot + lean * t * t + Vec3::Y * (tall * t - 0.15 * (1.0 - t));
    let count = detail.pick(12, 7, 2);
    let rings: Vec<Ring> = (0..=count)
        .map(|index| {
            let t = index as f32 / count as f32;
            // Dead sheaths wrap its foot, and it gets greener upwards.
            let colour = vec3(0.50, 0.36, 0.30).lerp(vec3(0.52, 0.58, 0.50), smoothstep(0.0, 0.5, t));
            Ring {
                centre: trunk(t),
                radius: size * (mix(0.125, 0.062, t) + 0.05 * (-t * 14.0).exp()) * dice.range(0.97, 1.03),
                colour,
                open: mix(0.45, 0.7, t),
                sway: vec3(0.35 * t * t, 0.0, 0.0),
                phase: 0.0,
            }
        })
        .collect();
    let skin = Skin { layer: SHEATHS, glow: 0.0, roughness: 0.55 };
    mesh.tube(&rings, detail.pick(14, 9, 4), vec2(0.8, 0.8), skin);

    let crown = trunk(1.0);
    // Every version has the same leaves.
    const LEAVES: u32 = 9;
    for index in 0..LEAVES {
        let age = (index as f32 + 0.5) / LEAVES as f32;
        leaf(mesh, seed, stem * 32 + index, Life::Green(age), (crown, size), detail);
    }
    // Dead ones hang down around the stem until somebody cuts them off.
    if size > 0.6 {
        let dead = 2 + (dice.unit() * 3.0) as u32;
        for index in 0..if detail == Detail::Low { 2 } else { dead } {
            let at = crown - Vec3::Y * (0.10 + 0.07 * index as f32) * size;
            leaf(mesh, seed, stem * 32 + 16 + index, Life::Dead, (at, size), detail);
        }
    }
    // The tallest bears fruit, on two of three.
    if stem == 0 && seed % 3 != 0 {
        fruit(mesh, seed, crown, side, size, detail);
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Life {
    /// From 0 for the youngest to 1 for the oldest.
    Green(f32),
    Dead,
}

/// A border between two strips of a leaf: where it is along the leaf, and how far
/// the tear reaches in from the edge, as a share of the leaf's width.
#[derive(Clone, Copy)]
struct Tear {
    at: f32,
    deep: f32,
}

fn leaf(mesh: &mut Mesh, seed: u32, index: u32, life: Life, (crown, size): (Vec3, f32), detail: Detail) {
    let mut dice = Dice::new(seed, 1000 + index);
    let dead = life == Life::Dead;
    let age = if let Life::Green(age) = life { age } else { 1.0 };
    let turn = index as f32 * GOLDEN_ANGLE + dice.around(0.0, 0.4);
    let out = vec3(turn.cos(), 0.0, turn.sin());
    // Dead ones are broken at their stalk.
    let rise = if dead { dice.range(-0.85, -0.15) } else { mix(1.42, 0.35, age) + dice.around(0.0, 0.15) };
    let droop = if dead { 1.52 + rise } else { mix(0.6, 1.9, age) * dice.range(0.85, 1.15) };
    let length = 2.5 * size * mix(0.8, 1.0, smoothstep(0.0, 0.3, age)) * dice.range(0.88, 1.1) * if dead { 0.72 } else { 1.0 };
    let half_width = 0.33 * size * dice.range(0.88, 1.12) * if dead { 0.85 } else { 1.0 };
    let twist = dice.around(0.0, if dead { 1.2 } else { 0.5 });
    let phase = dice.unit();
    // The oldest green ones turn yellow, and brown from their edges inwards.
    let yellow = smoothstep(0.70, 1.0, age) * dice.unit();
    let fresh = vec3(0.115, 0.250, 0.030).lerp(vec3(0.190, 0.315, 0.050), dice.unit() * mix(1.0, 0.4, age));
    let green = fresh.lerp(vec3(0.400, 0.330, 0.050), 0.75 * yellow);
    let brown = vec3(0.185, 0.128, 0.076) * dice.range(0.75, 1.15);
    let colour = if dead { brown } else { green };

    const FINE: usize = 24;
    /// Share of the length that is a bare stalk.
    const STALK: f32 = 0.16;
    let mut spine = [(Vec3::ZERO, Vec3::X); FINE + 1];
    let mut at = crown - Vec3::Y * 0.12 * size;
    for (step, point) in spine.iter_mut().enumerate() {
        let s = step as f32 / FINE as f32;
        let bent = if dead { smoothstep(0.0, 0.20, s) } else { s.powf(1.7) };
        let angle = rise - droop * bent;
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
    let sway = |s: f32| vec3(0.35, s.powf(1.5) * if dead { 0.5 } else { 1.0 }, 0.0);
    let light = |s: f32| mix(0.4, 1.0, smoothstep(0.0, 0.3, s)) * if dead { 0.55 } else { mix(1.0, 0.8, age) };

    let count = detail.pick(12, 7, 4);
    let rib: Vec<Ring> = (0..=count)
        .map(|index| {
            let s = index as f32 / count as f32;
            Ring {
                centre: along(s).0,
                // The stalk is wide where it leaves the stem.
                radius: if dead { 0.6 } else { 1.0 } * size * (0.024 * (1.0 - s).powf(0.7) + 0.003 + 0.022 * (-s * 16.0).exp()),
                colour: if dead { brown * 0.9 } else { vec3(0.29, 0.36, 0.13).lerp(colour, 0.2 + 0.4 * yellow) },
                open: light(s),
                sway: sway(s),
                phase,
            }
        })
        .collect();
    mesh.tube(&rib, detail.pick(6, 4, 3), vec2(1.0, 1.0), leaf_skin(BLADE));

    let width = |s: f32| {
        let t = ((s - STALK) / (1.0 - STALK)).clamp(0.0, 1.0);
        half_width * (PI * t.powf(0.80)).sin().max(0.0).powf(0.42)
    };
    let ragged = if dead { 0.75 } else { (mix(0.02, 0.85, age.powf(1.2)) * dice.range(0.5, 1.4)).min(1.0) };
    let across: &[f32] = detail.pick(&[0.0, 0.25, 0.5, 0.75, 1.0], &[0.0, 0.5, 1.0], &[0.0, 0.55, 1.0]);
    for (hand, sign) in [(0, 1.0), (1, -1.0)] {
        let mut dice = Dice::new(seed, 5000 + index * 2 + hand);
        let mut tears = vec![Tear { at: STALK, deep: 0.0 }];
        for _ in 0..(ragged * 24.0) as u32 {
            // Most of them come together, where the wind got hold of the leaf.
            let last = tears[tears.len() - 1].at;
            let gap = 0.012 + 0.16 * dice.unit().powf(2.6) / (0.4 + ragged);
            let tear = Tear { at: last + gap, deep: 1.0 - 0.75 * dice.unit().powi(2) };
            if tear.at > 0.965 {
                break;
            }
            // From afar they are the same. Only shadows do without the short ones.
            if detail != Detail::Low || tear.deep > 0.72 && gap > 0.022 {
                tears.push(tear);
            }
        }
        tears.push(Tear { at: 1.0, deep: 0.0 });
        for (strip, ends) in tears.windows(2).enumerate() {
            let mut dice = Dice::new(seed, 20_000 + index * 128 + hand * 64 + strip as u32 % 64);
            let [from, to] = [ends[0], ends[1]];
            let long = (to.at - from.at) * length;
            // Narrow strips have nothing that holds them up.
            let own = dice.around(0.25, 0.35) + 0.9 * dice.unit() * (1.0 - smoothstep(0.03, 0.30, long));
            let tone = dice.range(0.92, 1.08);
            let shorter = 1.0 - 0.10 * dice.unit().powi(2);
            let steps = (long / detail.pick(0.055, 0.11, 0.32)).ceil().max(1.0) as usize;
            let mut before: Vec<u32> = Vec::new();
            for step in 0..=steps {
                let share = step as f32 / steps as f32;
                let s = mix(from.at, to.at, share);
                let (_, ahead) = along(s);
                let level = ahead.cross(Vec3::Y).normalize_or(out.cross(Vec3::Y)) * sign;
                let level = Quat::from_axis_angle(ahead, twist * s) * level;
                let up = level.cross(ahead) * sign;
                let wide = width(s) * shorter;
                // How loose it is here: not at all, where the leaf still holds together.
                let deep = mix(from.deep, to.deep, share);
                let wave = (s * 34.0 + phase * 9.0).sin() * 0.5 + (s * 71.0 + phase * 31.0).sin() * 0.3;
                let mut place = Vec3::ZERO;
                let mut last = 0.0;
                let mut row = Vec::with_capacity(across.len());
                for &t in across {
                    let loose = if deep > 0.0 { smoothstep(1.0 - deep, 1.0, t) } else { 0.0 };
                    // It rises from the rib like a shallow V, and its edge bends over.
                    let hang = mix(0.35, 0.75, age) + if dead { 0.45 } else { 0.0 };
                    let slope = |t: f32| 0.42 - (hang + own * loose) * 1.5 * t + 0.30 * wave * t * t;
                    let angle = slope(0.5 * (last + t));
                    place += (level * angle.cos() + up * angle.sin()) * (wide * (t - last));
                    last = t;
                    // Veins lean towards the tip, and a tear opens towards the edge.
                    let lean = 0.045 * t * t * (1.0 - s);
                    let open = (0.5 - share) * (to.at - from.at).min(0.10) * 0.30 * loose;
                    let angle = slope(t);
                    let edge = t * t * t;
                    let tint = colour.lerp(brown, if dead { 0.0 } else { (0.75 * yellow + 0.25 * age * loose) * edge });
                    row.push(mesh.add(Corner {
                        position: along(s + lean + open).0 + place,
                        normal: (up * angle.cos() - level * angle.sin()).normalize(),
                        uv: vec2(0.01 + 0.985 * t, s * length / 0.85 + 0.37 * index as f32),
                        colour: tint * (2.0 * mix(0.5, 0.46, t) * tone),
                        open: light(s),
                        sway: sway(s) + Vec3::Z * t * mix(0.40, 1.0, loose),
                        phase: phase + s * 0.5 + 0.13 * strip as f32 * loose,
                        skin: Skin { layer: BANANA, glow: if dead { 0.25 } else { 0.6 }, roughness: if dead { 0.8 } else { 0.40 } },
                    }));
                }
                for (a, b) in before.windows(2).zip(row.windows(2)) {
                    let (p, q, r, s) = (a[0], a[1], b[0], b[1]);
                    mesh.solid.extend(if sign > 0.0 { [p, r, q, q, r, s] } else { [p, q, r, q, s, r] });
                }
                before = row;
            }
        }
    }
}

/// A bunch hangs from the crown on a thick, bent stalk: hands of green fruit that
/// point upwards, and below them the purple bud of the flowers still to come.
fn fruit(mesh: &mut Mesh, seed: u32, crown: Vec3, side: Vec3, size: f32, detail: Detail) {
    let mut dice = Dice::new(seed, 901);
    let sway = |t: f32| vec3(0.35, 0.25 * t, 0.0);
    let long = dice.range(1.15, 1.45) * size;
    let stalk = |t: f32| {
        let bow = (t * 2.6).min(1.0);
        crown + side * (0.34 * size * (bow * PI * 0.5).sin()) + Vec3::Y * (0.20 * size * (bow * PI).sin() - long * (t - 0.18).max(0.0))
    };
    let skin = |roughness| Skin { layer: BLADE, glow: 0.0, roughness };
    let ring = |centre, radius, colour, t| Ring { centre, radius, colour, open: 0.6, sway: sway(t), phase: 0.0 };
    let count = detail.pick(14, 8, 5);
    let rings: Vec<Ring> = (0..=count)
        .map(|index| {
            let t = index as f32 / count as f32;
            ring(stalk(t), size * mix(0.030, 0.014, t), vec3(0.15, 0.20, 0.06), t)
        })
        .collect();
    mesh.tube(&rings, detail.pick(7, 5, 3), vec2(0.3, 0.3), skin(0.6));

    // From the top down they get smaller.
    let hands = detail.pick(7, 7, 0);
    let ripe = dice.unit().powi(3);
    for hand in 0..hands {
        let t = mix(0.34, 0.72, hand as f32 / (hands - 1) as f32);
        let at = stalk(t);
        let reach = size * mix(0.165, 0.10, (t - 0.34) / 0.38);
        let fingers = detail.pick(13, 7, 0);
        for finger in 0..fingers {
            let turn = finger as f32 / fingers as f32 * TAU + hand as f32 * 0.7 + dice.around(0.0, 0.12);
            let out = vec3(turn.cos(), 0.0, turn.sin());
            let reach = reach * dice.range(0.9, 1.1);
            let colour = vec3(0.155, 0.245, 0.040).lerp(vec3(0.42, 0.33, 0.04), ripe) * dice.range(0.85, 1.12);
            let thick = reach * detail.pick(0.125, 0.20, 0.0);
            let bend = |s: f32| at + out * (reach * (0.10 + 0.85 * (s * 1.35).sin())) + Vec3::Y * (reach * (0.95 * s * s - 0.12));
            let steps: &[(f32, f32)] = detail.pick(&[(0.0, 0.45), (0.22, 0.95), (0.55, 1.0), (0.85, 0.75), (1.0, 0.22)], &[(0.0, 0.5), (0.5, 1.0), (1.0, 0.3)], &[]);
            let rings: Vec<Ring> = steps
                .iter()
                .map(|&(s, wide)| {
                    let shade = if s > 0.95 { vec3(0.07, 0.05, 0.03) } else { colour };
                    ring(bend(s), thick * wide, shade, t)
                })
                .collect();
            mesh.tube(&rings, detail.pick(5, 3, 3), vec2(0.2, 0.3), skin(0.45));
        }
    }
    if detail == Detail::Low {
        let rings = [(0.30, 0.03), (0.38, 0.17), (0.72, 0.11), (0.77, 0.02)].map(|(t, wide)| ring(stalk(t), wide * size, vec3(0.13, 0.20, 0.04), t));
        mesh.tube(&rings, 5, vec2(0.1, 0.1), skin(0.6));
    }
    let shape: &[(f32, f32)] = detail.pick(
        &[(-0.02, 0.016), (0.02, 0.044), (0.07, 0.058), (0.13, 0.047), (0.18, 0.022), (0.205, 0.003)],
        &[(-0.02, 0.016), (0.06, 0.058), (0.14, 0.044), (0.205, 0.003)],
        &[(-0.02, 0.016), (0.07, 0.058), (0.205, 0.003)],
    );
    let purple = vec3(0.115, 0.022, 0.040);
    let rings: Vec<Ring> = shape.iter().map(|&(down, wide)| ring(stalk(1.0) - Vec3::Y * (down * size), wide * size, purple, 1.0)).collect();
    mesh.tube(&rings, detail.pick(9, 6, 4), vec2(0.2, 0.3), skin(0.5));
}
