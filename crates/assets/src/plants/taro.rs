//! Taro, also called elephant ears: huge leaves like hearts on long stalks.

use std::f32::consts::TAU;

use glam::{Vec3, vec2, vec3};

use super::{BLADE, GOLDEN_ANGLE, HEART, leaf_skin};
use crate::mesh::{Corner, Detail, Dice, Mesh, Ring, mix, smoothstep};

pub fn taro(seed: u32, detail: Detail) -> Mesh {
    let mut mesh = Mesh::default();
    let mut dice = Dice::new(seed, 0);
    let leaves = 9 + (dice.unit() * 5.0) as u32;
    let size = dice.range(0.85, 1.25);
    for index in 0..leaves {
        let mut dice = Dice::new(seed, 10 + index);
        let age = (index as f32 + 0.5) / leaves as f32;
        let turn = index as f32 * GOLDEN_ANGLE + dice.around(0.0, 0.4);
        let out = vec3(turn.cos(), 0.0, turn.sin());
        let tall = size * mix(0.92, 0.42, age) * dice.range(0.85, 1.15);
        let reach = size * mix(0.14, 0.58, age) * dice.range(0.85, 1.15);
        let phase = dice.unit();
        let fresh = vec3(0.060, 0.135, 0.028).lerp(vec3(0.105, 0.190, 0.040), dice.unit());

        // The stalk bows outwards under the weight of its leaf.
        let stalk =
            |t: f32| out * reach * t * t + Vec3::Y * (tall * (1.3 * t - 0.3 * t * t) - 0.05);
        let count = detail.pick(7, 4, 2);
        let rings: Vec<Ring> = (0..=count)
            .map(|step| {
                let t = step as f32 / count as f32;
                Ring {
                    centre: stalk(t),
                    radius: size * mix(0.014, 0.005, t),
                    colour: vec3(0.13, 0.19, 0.06) * mix(0.55, 1.0, t),
                    open: mix(0.3, 0.75, t),
                    sway: vec3(0.0, t * t, 0.0),
                    phase,
                }
            })
            .collect();
        mesh.tube(
            &rings,
            detail.pick(6, 4, 3),
            vec2(0.2, 1.0),
            leaf_skin(BLADE),
        );
        heart(
            &mut mesh,
            &mut dice,
            (stalk(1.0), out),
            (size, age, phase),
            fresh,
            detail,
        );
    }
    mesh
}

/// The leaf hangs from the end of its stalk with the point down and outwards.
fn heart(
    mesh: &mut Mesh,
    dice: &mut Dice,
    (top, out): (Vec3, Vec3),
    (size, age, phase): (f32, f32, f32),
    fresh: Vec3,
    detail: Detail,
) {
    // As long as a forearm: with its lobes it is a third longer.
    let length = size * 0.36 * mix(0.75, 1.1, smoothstep(0.0, 0.5, age)) * dice.range(0.85, 1.15);
    let dip = mix(0.35, 1.05, age) + dice.around(0.0, 0.2);
    let ahead = out * dip.cos() - Vec3::Y * dip.sin();
    let side = out.cross(Vec3::Y);
    let face = side.cross(ahead);
    let face = if face.y < 0.0 { -face } else { face };
    let (rows, columns) = detail.pick((12, 4), (6, 2), (3, 1));
    // From the two lobes behind the stalk to the point.
    let width = |s: f32| {
        let t = (s + 0.32) / 1.32;
        0.47 * length
            * (std::f32::consts::PI * t.powf(0.62))
                .sin()
                .max(0.0)
                .powf(0.72)
    };
    let ripple = dice.range(0.0, TAU);
    let first = mesh.corners.len() as u32;
    let across = 2 * columns + 1;
    for row in 0..=rows {
        let s = mix(-0.32, 1.0, row as f32 / rows as f32);
        for column in 0..across {
            let x = column as f32 / columns as f32 - 1.0;
            // The lobes are parted behind the stalk.
            let notch = smoothstep(0.02, -0.32, s) * 0.42 * length * 0.5;
            let wide = width(s);
            let lateral = x * wide + x.signum() * notch * (1.0 - x.abs()) * f32::from(x != 0.0);
            let back = if x == 0.0 { s.max(0.0) } else { s };
            let wave = 0.035 * length * (s * 9.0 + x * 2.0 + ripple).sin() * x.abs();
            let cup = 0.16 * lateral.abs() - 0.28 * s.max(0.0).powi(2) * length;
            let height = cup + wave;
            let slope = vec2(0.16 * x.signum() * f32::from(x != 0.0), -0.56 * s.max(0.0));
            mesh.add(Corner {
                position: top + ahead * (back * length) + side * lateral + face * height,
                normal: (face - side * slope.x - ahead * slope.y).normalize(),
                // Away from the edges, where the texture begins anew.
                uv: vec2(
                    mix(0.004, 0.996, x.abs()),
                    mix(0.01, 0.99, (s + 0.32) / 1.32),
                ),
                colour: fresh * mix(1.08, 0.94, x.abs()),
                open: mix(0.95, 0.7, age),
                sway: vec3(0.0, 1.0, 0.35 * (s.max(0.0) + x.abs() * 0.4)),
                phase,
                skin: leaf_skin(HEART),
            });
        }
    }
    for row in 0..rows {
        for column in 0..across - 1 {
            let a = first + row * across + column;
            let (b, c, d) = (a + 1, a + across, a + across + 1);
            mesh.solid.extend([a, b, c, b, d, c]);
        }
    }
}
