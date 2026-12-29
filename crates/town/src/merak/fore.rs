//! Where the guests arrive: polished stone, basins of black water, bowls of fire, a rope and a
//! runner up to the doors.

use std::f32::consts::TAU;

use glam::{Vec2, Vec3, vec2, vec3};
use studio_core::Lamp;

use super::{AXIS, BLACK_STONE, BRASS, BRONZE, CENTRE, FLOOR, FRONT, HALF, LEFT, RIGHT, STEEL, WARM, tail};
use crate::dice::Dice;
use crate::lettering::Hand;
use crate::mesh::{Kit, Paint, look};

/// Where the steps begin, one behind the other, and the platform before the doors.
pub(super) const STEPS: [f32; 3] = [7.2, 7.6, 8.0];

pub(super) fn forecourt(kit: &mut Kit<'_>) {
    steps(kit);
    for side in [-1.0, 1.0] {
        bowl(kit, vec3(AXIS + side * 7.45, FLOOR, 8.55));
    }
    for [from, to] in [[LEFT, AXIS - HALF - 0.3], [AXIS + HALF + 0.3, RIGHT]] {
        planter(kit, from, to);
        basin(kit, [from + 0.5, 5.9, to - 0.5, 8.7]);
    }
    if kit.sees(0.3) {
        for side in [-1.0, 1.0] {
            rope(kit, AXIS + side * 1.9);
        }
        runner(kit);
        valet(&mut kit.at(vec3(9.4, 0.0, 4.35), 0.0));
        bay(kit);
    }
}

fn steps(kit: &mut Kit<'_>) {
    let stone = BLACK_STONE.shaded(1.25);
    for (step, z) in STEPS.into_iter().enumerate() {
        let top = FLOOR * (step + 1) as f32 / 3.0;
        let (half, back) = if step == 2 { (HALF, CENTRE) } else { (6.9, STEPS[2]) };
        kit.block(vec3(AXIS - half, -0.3, z), vec3(AXIS + half, top, back), stone);
        if kit.sees(0.3) {
            // A line of light lies below the edge of every step.
            let half = half - 0.05;
            kit.little().block_shaded(vec3(AXIS - half, top - 0.05, z - 0.012), vec3(AXIS + half, top - 0.035, z), WARM, [1.0; 2], true);
        }
    }
}

/// The cloth that leads to the doors, in the blue of a peacock's neck.
fn runner(kit: &mut Kit<'_>) {
    let cloth = Paint::new(look::CLOTH, [12, 58, 74]).aged(0.1);
    let mut kit = kit.little();
    let half = 1.25;
    let lift = 0.014;
    let ends = [2.2, STEPS[0], STEPS[1], STEPS[2], CENTRE - 0.02];
    for part in 0..4 {
        let y = FLOOR * part as f32 / 3.0 + lift;
        let front = ends[part] - if part > 0 { lift } else { 0.0 };
        kit.level([AXIS - half, front, AXIS + half, ends[part + 1]], y, 0.9, cloth);
        if part > 0 {
            kit.upright(vec2(AXIS - half, front), vec2(AXIS + half, front), y - FLOOR / 3.0, y, [0.7, 0.9], cloth.shaded(0.85));
            // Rods of brass hold it down.
            let rod = vec3(AXIS, y - FLOOR / 3.0 + 0.012, front - 0.012);
            kit.tube(&[rod - Vec3::X * (half + 0.08), rod + Vec3::X * (half + 0.08)], &[0.012], 8, BRASS);
        }
    }
    for x in [-half + 0.07, half - 0.07] {
        kit.level([AXIS + x - 0.02, ends[0], AXIS + x + 0.02, ends[1] - lift], lift + 0.003, 0.9, BRASS);
    }
}

/// Black water that shows the front once more.
fn basin(kit: &mut Kit<'_>, [x0, z0, x1, z1]: [f32; 4]) {
    let (rim, high, deep) = (0.24, 0.40, 0.33);
    let water = Paint::new(look::WATER, [6, 9, 9]).with([1, 0, 0]);
    kit.level([x0 + rim, z0 + rim, x1 - rim, z1 - rim], deep, 0.95, water);
    for [a, b, c, d] in [[x0, z0, x1, z0 + rim], [x0, z1 - rim, x1, z1], [x0, z0 + rim, x0 + rim, z1 - rim], [x1 - rim, z0 + rim, x1, z1 - rim]] {
        kit.block(vec3(a, -0.3, b), vec3(c, high, d), BLACK_STONE);
    }
    if kit.sees(0.3) {
        let mut kit = kit.little();
        kit.block_shaded(vec3(x0 + 0.05, 0.035, z0 - 0.012), vec3(x1 - 0.05, 0.05, z0), WARM, [1.0; 2], true);
        kit.block(vec3(x0 - 0.01, high - 0.035, z0 - 0.012), vec3(x1 + 0.01, high - 0.015, z0), BRASS);
    }
}

/// A long bed with palms before the black wall, with lamps in it that shine up the stems.
fn planter(kit: &mut Kit<'_>, from: f32, to: f32) {
    let soil = Paint::new(look::EARTH, [66, 50, 38]);
    let (front, rim, high) = (9.2, 0.22, 0.62);
    kit.block(vec3(from, -0.3, front), vec3(to, high, front + rim), BLACK_STONE);
    for x in [from, to - rim] {
        kit.block(vec3(x, -0.3, front + rim), vec3(x + rim, high, FRONT), BLACK_STONE);
    }
    kit.level([from + rim, front + rim, to - rim, FRONT], high - 0.08, 0.8, soil);
    let mut dice = Dice::new(from.to_bits());
    for (index, share) in [0.2, 0.53, 0.86].into_iter().enumerate() {
        let at = vec3(from + (to - from) * share, high - 0.1, front + 1.1 + 0.35 * (index % 2) as f32);
        kit.plant("coconut_palm", at, dice.range(0.62, 0.8), dice.next() % 8);
        let spot = at + vec3(0.55, 0.12, -0.35);
        kit.shine(spot, Lamp::WARM * 7.0, 8.0, vec3(-0.2, 1.0, 0.25), 0.55);
        if kit.sees(0.1) {
            let mut kit = kit.little();
            kit.tube(&[spot - Vec3::Y * 0.12, spot], &[0.045], 10, STEEL);
            kit.tube(&[spot - Vec3::Y * 0.004, spot + Vec3::Y * 0.004], &[0.04, 0.0], 10, WARM);
        }
    }
    let count = ((to - from) / 0.75) as usize;
    for index in 0..count {
        let x = from + 0.55 + (to - from - 1.1) * index as f32 / (count - 1) as f32;
        let at = vec3(x, high - 0.12, front + dice.range(0.55, 2.2));
        kit.plant("shrub", at, dice.range(0.55, 0.85), [0, 1, 2, 6, 7][dice.below(5)]);
    }
}

fn bowl(kit: &mut Kit<'_>, foot: Vec3) {
    kit.post(foot, vec3(0.95, 0.72, 0.95), BLACK_STONE);
    let iron = Paint::new(look::PAINT, [40, 34, 30]).with([90, 0, 0]);
    let sides = kit.round(28);
    let profile = [(0.16, 0.0), (0.22, 0.05), (0.52, 0.22), (0.66, 0.42), (0.62, 0.43), (0.48, 0.3)];
    kit.lathe(foot + Vec3::Y * 0.72, &profile, sides, iron);
    let coals = Paint::new(look::NEON, [255, 74, 14]).with([0, 6, tail::ALWAYS]);
    let rim: Vec<Vec3> = (0..12).map(|it| Vec2::from_angle(it as f32 / 12.0 * TAU) * 0.55).map(|it| foot + vec3(it.x, 1.05, it.y)).collect();
    kit.fan(&rim, Vec3::Y, 1.0, coals);
    kit.lamp(foot + Vec3::Y * 1.7, vec3(1.0, 0.42, 0.13) * 11.2, 18.0);
    if kit.sees(1.1) {
        fire(&mut kit.little(), foot + Vec3::Y * 1.0, 1.0);
    }
}

/// Tongues of fire, about `size` metres high. They sway and leap: see `flickering` in town.wgsl.
pub(crate) fn fire(kit: &mut Kit<'_>, foot: Vec3, size: f32) {
    let sides = kit.sides(9);
    let rings = if kit.near() { 9 } else { 4 };
    for tongue in 0..11 {
        let away = 0.40 * size * (tongue as f32 / 11.0).sqrt();
        let middle = foot + vec3((2.4 * tongue as f32).cos(), 0.0, (2.4 * tongue as f32).sin()) * away;
        let tall = 1.25 * size - 1.9 * away;
        let paint = Paint::new(look::NEON, [255, 140, 40]).with([(100.0 * tall) as u8, 150, tail::FLAME]);
        let own = tongue as f32 * 1.7 + foot.x;
        let corners: Vec<Vec<u32>> = (0..=rings)
            .map(|ring| {
                let up = ring as f32 / rings as f32;
                // As slender as a leaf, and widest a little above its foot.
                let radius = 0.30 * size * (up + 0.10).sqrt() * (1.0 - up).powf(0.9);
                let round = |side: usize| Vec2::from_angle(side as f32 / sides as f32 * TAU);
                (0..=sides)
                    .map(|side| (round(side) * radius, vec3(round(side).x, 0.35, round(side).y)))
                    .map(|(at, out)| kit.corner(middle + vec3(at.x, up * tall, at.y), out, vec2(up, own), 1.0, paint))
                    .collect()
            })
            .collect();
        for pair in corners.windows(2) {
            for side in 0..sides {
                kit.triangle([pair[0][side], pair[0][side + 1], pair[1][side + 1]]);
                kit.triangle([pair[0][side], pair[1][side + 1], pair[1][side]]);
            }
        }
    }
}

/// Posts of brass with a rope between them, from the edge of the steps towards the street.
fn rope(kit: &mut Kit<'_>, x: f32) {
    let cord = Paint::new(look::CLOTH, [12, 52, 66]).aged(0.1);
    let posts = [2.6, 3.9, 5.2, 6.5];
    let mut kit = kit.little();
    let sides = kit.sides(14);
    for z in posts {
        let profile = [(0.0, 0.0), (0.16, 0.0), (0.16, 0.018), (0.05, 0.04), (0.025, 0.07), (0.025, 0.9), (0.042, 0.915), (0.05, 0.95), (0.035, 0.985), (0.0, 1.0)];
        kit.lathe(vec3(x, 0.0, z), &profile, sides, BRASS);
    }
    for pair in posts.windows(2) {
        let line: Vec<Vec3> = (0..=10)
            .map(|it| it as f32 / 10.0)
            .map(|t| vec3(x, 0.88 - 0.22 * 4.0 * t * (1.0 - t), pair[0] + (pair[1] - pair[0]) * t))
            .collect();
        kit.tube(&line, &[0.02], 8, cord);
        for end in [line[0], line[10]] {
            kit.lathe(end - Vec3::Y * 0.025, &[(0.0, 0.0), (0.027, 0.01), (0.027, 0.04), (0.0, 0.05)], 8, BRASS);
        }
    }
}

/// The desk of those who park the cars, with a board for the keys inside.
fn valet(kit: &mut Kit<'_>) {
    let wood = Paint::new(look::PAINT, [22, 24, 26]).with([190, 0, 0]).aged(0.0);
    kit.block(vec3(-0.36, 0.05, -0.26), vec3(0.36, 1.08, 0.26), wood);
    kit.block(vec3(-0.33, 0.0, -0.23), vec3(0.33, 0.05, 0.23), BRASS);
    kit.block_shaded(vec3(-0.41, 1.08, -0.31), vec3(0.41, 1.13, 0.31), BRONZE, [0.9, 1.0], true);
    if !kit.sees(0.1) {
        return;
    }
    let mut kit = kit.little();
    kit.centred(Hand::Print, "VALET", [0.20, 0.52], &|it| vec3(it.x, 0.70 + it.y, -0.2615), Vec3::NEG_Z, BRASS);
    kit.tube(&[vec3(0.28, 1.13, 0.1), vec3(0.28, 1.42, 0.12), vec3(0.22, 1.52, 0.06), vec3(0.12, 1.54, 0.0)], &[0.008], 6, BRASS);
    kit.tube(&[vec3(0.13, 1.545, 0.005), vec3(0.09, 1.50, -0.02)], &[0.012, 0.045], 12, BRASS);
    kit.tube(&[vec3(0.095, 1.505, -0.018), vec3(0.09, 1.498, -0.022)], &[0.03], 10, WARM);
}

/// Thin lines of brass in the paving show where the cars of the guests stand.
fn bay(kit: &mut Kit<'_>) {
    let mut kit = kit.little();
    for line in 0..5 {
        let x = -20.4 + 2.75 * line as f32;
        kit.level([x - 0.02, 0.35, x + 0.02, 5.2], 0.012, 1.0, BRASS);
    }
}
