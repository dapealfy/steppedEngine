//! Broad-leaved trees. Their branches grow towards the light, after "Modeling
//! Trees with a Space Colonization Algorithm" (Runions et al., 2007): points of
//! light fill the crown, each pulls the nearest branch, and goes out once a
//! branch has reached it.

use std::f32::consts::TAU;

use glam::{Quat, Vec3, vec2, vec3};

use super::{GOLDEN_ANGLE, TREE_BARK};
use crate::mesh::{Corner, Detail, Dice, Mesh, Ring, Skin, mix, smoothstep};

/// What sets one kind of tree apart from another.
pub struct Habit {
    /// In metres, shortest and tallest.
    pub height: (f32, f32),
    /// Where the crown begins, as a share of the height.
    pub clear: f32,
    /// How wide the crown is, as a share of the height.
    pub spread: f32,
    /// How many domes the crown is made of.
    pub domes: u32,
    /// Radius of the trunk above its foot, as a share of the height.
    pub trunk: f32,
    /// How far roots stand out from the foot like walls, in metres.
    pub buttress: f32,
    /// How wide a bunch of leaves is, in metres.
    pub bunch: f32,
    /// Layer of the texture with leaves.
    pub leaves: u8,
    /// Tints of its leaves, in the dark and in the light.
    pub dark: Vec3,
    pub bright: Vec3,
}

struct Node {
    at: Vec3,
    parent: usize,
    radius: f32,
    children: u32,
}

pub fn tree(seed: u32, habit: &Habit, detail: Detail) -> Mesh {
    let mut dice = Dice::new(seed, 0);
    let height = dice.range(habit.height.0, habit.height.1);
    let nodes = skeleton(seed, habit, height);
    let mut mesh = Mesh::default();
    foot(&mut mesh, seed, habit, height, &nodes, detail);
    branches(&mut mesh, height, &nodes, detail);
    leaves(&mut mesh, seed, habit, height, &nodes, detail);
    mesh
}

/// Centres and radii of the domes of the crown.
fn domes(seed: u32, habit: &Habit, height: f32) -> Vec<(Vec3, Vec3)> {
    let mut dice = Dice::new(seed, 2);
    let wide = height * habit.spread * 0.5;
    let low = height * habit.clear;
    let tall = height - low;
    let size = vec3(0.52, 0.0, 0.52) * wide + Vec3::Y * tall * 0.42;
    let mut domes = vec![(Vec3::Y * (low + tall * 0.6), size)];
    for index in 1..habit.domes {
        let turn = index as f32 * GOLDEN_ANGLE + dice.around(0.0, 0.5);
        let out = wide * dice.range(0.45, 0.68);
        let up = low + tall * dice.range(0.25, 0.62);
        let centre = vec3(turn.cos() * out, up, turn.sin() * out);
        domes.push((centre, size * dice.range(0.62, 0.95)));
    }
    domes
}

fn skeleton(seed: u32, habit: &Habit, height: f32) -> Vec<Node> {
    const LIGHTS: usize = 900;
    const STEP: f32 = 0.5;
    let mut dice = Dice::new(seed, 1);
    let node = |at, parent| Node {
        at,
        parent,
        radius: 0.0,
        children: 0,
    };

    // The trunk, up to where the crown begins.
    let mut nodes = vec![node(Vec3::Y * -0.5, 0)];
    let mut way = Vec3::Y;
    while nodes[nodes.len() - 1].at.y < height * habit.clear {
        way += vec3(dice.around(0.0, 0.09), 0.0, dice.around(0.0, 0.09));
        way = (way + Vec3::Y * 0.25).normalize();
        let last = nodes.len() - 1;
        nodes.push(node(nodes[last].at + way * STEP, last));
    }

    let domes = domes(seed, habit, height);
    let mut lights: Vec<(Vec3, usize, f32)> = Vec::with_capacity(LIGHTS);
    while lights.len() < LIGHTS {
        let (centre, size) = domes[(dice.unit() * domes.len() as f32) as usize];
        let p = vec3(
            dice.range(-1.0, 1.0),
            dice.range(-0.5, 1.0),
            dice.range(-1.0, 1.0),
        );
        let length = p.length();
        if (1e-3..1.0).contains(&length) {
            // Most leaves are on the outside, where the light is.
            let p = p * length.powf(-0.55);
            lights.push((centre + p * size, 0, f32::MAX));
        }
    }

    let mut new = 0;
    for _ in 0..90 {
        for (light, nearest, distance) in &mut lights {
            for (index, node) in nodes.iter().enumerate().skip(new) {
                let d = node.at.distance_squared(*light);
                if d < *distance {
                    (*nearest, *distance) = (index, d);
                }
            }
        }
        new = nodes.len();
        lights.retain(|(.., distance)| *distance > 0.9 * 0.9);
        let mut pulls = vec![(Vec3::ZERO, 0_u32); nodes.len()];
        for (light, nearest, _) in &lights {
            let (pull, count) = &mut pulls[*nearest];
            *pull += (*light - nodes[*nearest].at).normalize_or_zero();
            *count += 1;
        }
        for (index, (pull, count)) in pulls.into_iter().enumerate() {
            if count == 0 {
                continue;
            }
            let before = nodes[index].at - nodes[nodes[index].parent].at;
            let wander = vec3(
                dice.around(0.0, 0.35),
                dice.around(0.0, 0.25),
                dice.around(0.0, 0.35),
            );
            // Wood does not bend at once, so part of the old direction stays.
            let way = pull / count as f32 + before.normalize_or_zero() * 0.55 + wander;
            let at = nodes[index].at + way.normalize_or(Vec3::Y) * STEP;
            nodes.push(node(at, index));
        }
        if nodes.len() == new || nodes.len() > 6000 {
            break;
        }
    }

    // A branch carries as much sap as all of those it splits into.
    const SAP: f32 = 2.2;
    for index in (1..nodes.len()).rev() {
        if nodes[index].children == 0 {
            nodes[index].radius = 1.0;
        }
        let own = nodes[index].radius;
        nodes[index].radius = own.powf(1.0 / SAP);
        let parent = nodes[index].parent;
        nodes[parent].radius += own;
        nodes[parent].children += 1;
    }
    nodes[0].radius = nodes[1].radius;
    let scale = habit.trunk * height / nodes[1].radius;
    for node in &mut nodes {
        node.radius = (node.radius * scale).max(0.006);
    }
    nodes
}

fn bark() -> Skin {
    Skin {
        layer: TREE_BARK,
        glow: 0.0,
        roughness: 0.92,
    }
}

/// The lowest part of the trunk, where roots stand out like walls.
fn foot(mesh: &mut Mesh, seed: u32, habit: &Habit, height: f32, nodes: &[Node], detail: Detail) {
    let mut dice = Dice::new(seed, 3);
    let radius = habit.trunk * height;
    let walls: Vec<(f32, f32)> = (0..5 + (dice.unit() * 3.0) as u32)
        .map(|index| {
            let turn = index as f32 * TAU / 6.0 + dice.around(0.0, 0.4);
            (turn, habit.buttress * dice.range(0.5, 1.15))
        })
        .collect();
    let top = (habit.buttress * 1.7).max(radius * 4.0);
    let (rows, sides) = detail.pick((9, 42), (5, 20), (2, 8));
    let first = mesh.corners.len() as u32;
    let axis = |y: f32| {
        let at = nodes.iter().position(|node| node.at.y >= y).unwrap_or(0);
        nodes[at].at * vec3(1.0, 0.0, 1.0)
    };
    for row in 0..=rows {
        let t = row as f32 / rows as f32;
        let y = mix(-0.5, top, t);
        for side in 0..=sides {
            let angle = side as f32 / sides as f32 * TAU;
            let mut reach = radius * (1.0 + 0.25 * (1.0 - t).powi(2));
            for &(turn, wall) in &walls {
                let off = (angle - turn + TAU * 1.5).rem_euclid(TAU) - TAU * 0.5;
                // Thin at the far end and merging into the trunk higher up.
                let thin = mix(0.10, 0.5, t);
                reach += wall * (1.0 - t).powf(2.2) * (-(off / thin).powi(2)).exp();
            }
            let out = vec3(angle.cos(), 0.0, angle.sin());
            mesh.add(Corner {
                position: axis(y) + out * reach + Vec3::Y * y,
                normal: out,
                uv: vec2(
                    side as f32 / sides as f32 * (radius * TAU / 1.2).max(1.0).round(),
                    y / 1.2,
                ),
                colour: Vec3::splat(mix(0.42, 0.55, t)),
                open: mix(0.4, 0.65, t),
                sway: Vec3::ZERO,
                phase: 0.0,
                skin: bark(),
            });
        }
    }
    let width = sides + 1;
    let start = mesh.solid.len();
    for row in 0..rows {
        for side in 0..sides {
            let a = first + row * width + side;
            let (b, c, d) = (a + 1, a + width, a + width + 1);
            mesh.solid.extend([a, c, b, b, c, d]);
        }
    }
    smooth_normals(mesh, start, first as usize);
}

/// Works out normals from the triangles that were added last.
fn smooth_normals(mesh: &mut Mesh, start: usize, first: usize) {
    let mut sums = vec![Vec3::ZERO; mesh.corners.len() - first];
    for triangle in mesh.solid[start..].chunks(3) {
        let [a, b, c] = [0, 1, 2].map(|i| mesh.corners[triangle[i] as usize].position);
        let facing = (b - a).cross(c - a);
        for &corner in triangle {
            sums[corner as usize - first] += facing;
        }
    }
    for (corner, sum) in mesh.corners[first..].iter_mut().zip(sums) {
        corner.normal = sum.normalize_or(corner.normal);
    }
}

fn branches(mesh: &mut Mesh, height: f32, nodes: &[Node], detail: Detail) {
    let thinnest = detail.pick(0.011, 0.034, 0.085);
    // Each branch goes on with its thickest child. The others begin anew.
    let mut heir = vec![0; nodes.len()];
    for (index, node) in nodes.iter().enumerate().skip(1) {
        let best = heir[node.parent];
        if best == 0 || nodes[best].radius < node.radius {
            heir[node.parent] = index;
        }
    }
    let trunk = nodes[1].radius;
    let ring = |index: usize, radius: f32| {
        let node = &nodes[index];
        let tall = (node.at.y / height).clamp(0.0, 1.0);
        let thin = 1.0 - (node.radius / trunk).clamp(0.0, 1.0);
        Ring {
            centre: node.at,
            radius,
            colour: Vec3::splat(mix(0.5, 0.62, tall)),
            open: mix(0.6, 0.45, smoothstep(0.4, 0.8, tall)),
            sway: vec3(0.6 * tall * tall, 0.55 * thin.powi(3), 0.0),
            phase: (node.at.x * 0.13 + node.at.z * 0.17).fract(),
        }
    };
    for start in 1..nodes.len() {
        let parent = nodes[start].parent;
        let begins = start == 1 || heir[parent] != start;
        if !begins || nodes[start].radius < thinnest {
            continue;
        }
        let mut rings = vec![ring(parent, nodes[start].radius * 1.15)];
        let mut at = start;
        let mut steps = 0;
        while at != 0 && nodes[at].radius >= thinnest {
            let last = heir[at] == 0 || nodes[heir[at]].radius < thinnest;
            if last || steps % detail.pick(1, 2, 4) == 0 {
                rings.push(ring(at, nodes[at].radius));
            }
            steps += 1;
            at = heir[at];
        }
        let thick = nodes[start].radius;
        let sides = match thick {
            0.2.. => detail.pick(12, 8, 5),
            0.07.. => detail.pick(8, 5, 4),
            0.025.. => detail.pick(5, 4, 3),
            _ => 3,
        };
        mesh.tube(&rings, sides, vec2(1.2, 1.2), bark());
    }
}

fn leaves(mesh: &mut Mesh, seed: u32, habit: &Habit, height: f32, nodes: &[Node], detail: Detail) {
    let low = height * habit.clear;
    let middle = Vec3::Y * mix(low, height, 0.35);
    let wide = height * habit.spread * 0.5;
    let twigs = nodes.iter().enumerate().filter(|(index, node)| {
        let thin = node.radius < 0.02 && index % 3 == 0;
        *index > 0 && node.at.y > low * 0.9 && (node.children == 0 || thin)
    });
    for (count, (index, node)) in twigs.enumerate() {
        // Coarser versions have fewer, larger bunches.
        let (every, cards, size) = detail.pick((1, 3, 1.0), (2, 2, 1.45), (5, 2, 2.3));
        if count % every != 0 {
            continue;
        }
        let mut dice = Dice::new(seed, 100_000 + index as u32);
        let offset = node.at - middle;
        let out = (offset / vec3(wide, height - low, wide)).normalize_or(Vec3::Y);
        // How far out in the crown it is: the inside and the underside are dark.
        let depth = (offset / vec3(wide, (height - low) * 0.75, wide)).length();
        let open = mix(0.22, 1.0, smoothstep(0.35, 0.95, depth))
            * mix(0.6, 1.0, smoothstep(-0.2, 0.5, out.y));
        let tint = habit
            .dark
            .lerp(habit.bright, dice.unit() * mix(0.4, 1.0, open));
        let tall = (node.at.y / height).clamp(0.0, 1.0);
        let phase = (node.at.x * 0.13 + node.at.z * 0.17).fract();
        for card in 0..cards {
            let loose = vec3(
                dice.around(0.0, 0.9),
                dice.around(0.0, 0.5),
                dice.around(0.0, 0.9),
            );
            // Some lie flat and catch the light, others hang down the sides.
            let face = if card == 0 {
                Vec3::Y * 1.2 + out * 0.5 + loose
            } else {
                out * 1.1 + Vec3::Y * 0.25 + loose
            };
            let face = face.normalize_or(Vec3::Y);
            let size = habit.bunch * size * dice.range(0.8, 1.2);
            let centre = node.at + loose * 0.3 * habit.bunch;
            let spin = Quat::from_axis_angle(face, dice.range(0.0, TAU));
            let right = spin * face.any_orthonormal_vector();
            let up = face.cross(right);
            let soft = (out * 0.9 + face * 0.45).normalize();
            let flip = if dice.chance(0.5) { -1.0 } else { 1.0 };
            let corner = |x: f32, y: f32, lift: f32| Corner {
                position: centre + (right * x * flip + up * y) * 0.5 * size + face * lift * size,
                normal: (soft + (right * x * flip + up * y) * 0.35).normalize(),
                uv: vec2(0.5 + 0.5 * x, 0.5 - 0.5 * y),
                colour: tint,
                open,
                sway: vec3(0.6 * tall * tall, 0.6, 0.35 + 0.3 * (x * y).abs()),
                phase,
                skin: Skin {
                    layer: habit.leaves,
                    glow: 0.55,
                    roughness: 0.55,
                },
            };
            let edge = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)]
                .map(|(x, y)| mesh.add(corner(x, y, 0.0)));
            if detail == Detail::Full {
                // Bulging cards look less like paper.
                let middle = mesh.add(corner(0.0, 0.0, 0.14));
                for side in 0..4 {
                    mesh.cutout
                        .extend([edge[side], edge[(side + 1) % 4], middle]);
                }
            } else {
                let [a, b, c, d] = edge;
                mesh.cutout.extend([a, b, c, a, c, d]);
            }
        }
    }
}
