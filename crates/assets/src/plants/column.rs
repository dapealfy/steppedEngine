//! The mast tree, glodokan in Indonesia: a slim column of long leaves that hang
//! down all around a straight trunk. Rows of them line parks and avenues.

use glam::{Quat, Vec3, vec2, vec3};

use super::{GOLDEN_ANGLE, LONG_LEAVES, TREE_BARK};
use crate::mesh::{Corner, Detail, Dice, Mesh, Ring, Skin, mix, smoothstep};

pub fn column_tree(seed: u32, detail: Detail) -> Mesh {
    let mut dice = Dice::new(seed, 0);
    let height = dice.range(9.0, 11.5);
    let clear = dice.range(0.9, 1.4);
    let wide = height * dice.range(0.082, 0.096);
    // It leans and bends a little.
    let bend = vec2(dice.around(0.0, 0.16), dice.around(0.0, 0.16));
    let axis = |y: f32| {
        let t = y / height;
        vec3(bend.x * (t * 2.6).sin(), y, bend.y * (t * 2.1 + 0.6).sin())
    };
    // How far its leaves reach, from where they begin up to the pointed top.
    let reach = |t: f32| {
        let foot = 0.70 + 0.30 * smoothstep(0.0, 0.22, t);
        let top = (1.0 - t.powf(2.6)).max(0.0).powf(0.85);
        wide * foot * top.max(0.05)
    };
    let mut mesh = Mesh::default();
    let rings: Vec<Ring> = (0..=detail.pick(8, 6, 3))
        .map(|it| {
            let t = it as f32 / detail.pick(8, 6, 3) as f32;
            Ring {
                centre: axis(mix(-0.4, 0.97 * height, t)),
                radius: 0.0125 * height * mix(1.0, 0.16, t) * if it == 0 { 1.35 } else { 1.0 },
                colour: Vec3::splat(mix(0.42, 0.5, t)),
                open: mix(0.75, 0.3, smoothstep(0.02, 0.2, t)),
                sway: vec3(0.45 * t * t, 0.0, 0.0),
                phase: 0.0,
            }
        })
        .collect();
    let bark = Skin { layer: TREE_BARK, glow: 0.0, roughness: 0.92 };
    mesh.tube(&rings, detail.pick(10, 7, 4), vec2(1.2, 1.2), bark);

    let tall = height - clear;
    let (dark, bright) = (vec3(0.26, 0.29, 0.27), vec3(0.62, 0.68, 0.54));
    // Leaves deep inside, then the curtain of those that hang outside. What one sees has the same
    // ones from afar, or the tree would look ragged. Only for shadows a few large cards will do.
    for (layer, (count, size)) in [detail.pick((150, 0.62), (150, 0.62), (12, 2.0)), detail.pick((470, 0.58), (470, 0.58), (44, 1.75))].into_iter().enumerate() {
        let inside = layer == 0;
        for index in 0..count {
            let mut dice = Dice::new(seed, 1000 + 10_000 * layer as u32 + index);
            // More of them where it is wide.
            let t = (index as f32 + dice.unit()) / count as f32;
            let t = t.powf(0.92) * 0.985;
            let turn = index as f32 * GOLDEN_ANGLE + dice.around(0.0, 0.5);
            let out = vec3(turn.cos(), 0.0, turn.sin());
            let far = reach(t) * if inside { dice.range(0.30, 0.62) } else { dice.range(0.72, 1.04) };
            let centre = axis(clear + t * tall) + out * far;
            // They hang down and a little outwards, and turn their face to the light.
            let down = (Vec3::NEG_Y + out * dice.range(0.10, 0.42) + vec3(dice.around(0.0, 0.22), 0.0, dice.around(0.0, 0.22))).normalize();
            let loose = Quat::from_axis_angle(down, dice.around(0.0, 0.9));
            let face = loose * (out - down * out.dot(down)).normalize_or(out);
            let right = down.cross(face);
            let size = size * dice.range(0.82, 1.2) * mix(1.0, 0.62, smoothstep(0.72, 1.0, t));
            // Bright young leaves come out at the top and at the tips.
            let young = smoothstep(0.80, 1.0, t) * 0.7 + if dice.chance(0.10) { 0.5 } else { 0.0 };
            let light = dice.unit() * mix(0.55, 1.0, t);
            let tint = if inside { dark * 0.8 } else { dark.lerp(bright, light).lerp(vec3(1.05, 1.08, 0.62), 0.6 * young) };
            let open = if inside { 0.28 } else { mix(0.55, 1.0, t) };
            let phase = dice.unit();
            let (left, top, part) = if detail == Detail::Low {
                (0.0, 0.0, 1.0)
            } else {
                (0.5 * (dice.unit() * 2.0).floor(), 0.5 * (dice.unit() * 2.0).floor(), 0.5)
            };
            let long = 1.35;
            let corner = |x: f32, y: f32, lift: f32| {
                let swing = 0.5 + 0.5 * y;
                Corner {
                    position: centre + (right * x + down * y * long) * 0.5 * size + face * lift * size,
                    normal: (out * 0.9 + face * 0.4 + right * x * 0.35 + Vec3::Y * 0.25).normalize(),
                    uv: vec2(left + part * (0.5 + 0.5 * x), top + part * (0.5 - 0.5 * y)),
                    colour: tint,
                    open,
                    sway: vec3(0.45 * (centre.y / height).powi(2), 0.25, 0.15 + 0.45 * swing),
                    phase,
                    skin: Skin { layer: LONG_LEAVES, glow: 0.5, roughness: 0.45 },
                }
            };
            // From afar the outer ones are flat, too, and lie where the bent ones are on the average.
            let bent = detail == Detail::Full && !inside;
            let lift = if bent || inside { 0.0 } else { 0.05 };
            let edge = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].map(|(x, y)| mesh.add(corner(x, y, lift)));
            if bent {
                let middle = mesh.add(corner(0.0, 0.0, 0.15));
                for side in 0..4 {
                    mesh.cutout.extend([edge[side], edge[(side + 1) % 4], middle]);
                }
            } else {
                let [a, b, c, d] = edge;
                mesh.cutout.extend([a, b, c, a, c, d]);
            }
        }
    }
    mesh
}
