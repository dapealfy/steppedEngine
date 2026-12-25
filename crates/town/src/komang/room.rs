//! The three rooms to let. Two of them are shut, and nobody sees what is in them. The last one
//! is Rafael's: a bed with a thin mattress, a fan, a barred window and an empty shelf.

use std::f32::consts::{FRAC_PI_2, PI};

use glam::{Vec2, Vec3, vec2, vec3};

use super::{BLACK, CREAM, DEEP, FLOOR, HALF, HOUSE, PLANK, PLYWOOD, STEEL, THICK, WHITE};
use crate::Prop;
use crate::inside::{Coat, Daylight, Gap, Hole, Light, Partition};
use crate::lettering::Hand;
use crate::mesh::{Kit, Paint, look};
use crate::mesh::joinery;

/// The outer side of their front, and of the wall behind the last one.
const SIDE: f32 = 1.30;
const END: f32 = 21.60;
/// Where the wall between Rafael's room and the next one has its middle.
const BETWEEN: f32 = 18.38;
pub(super) const TOP: f32 = 2.78;
/// The ceiling lies below the iron, which slopes.
const CEILING: f32 = 2.60;
/// The hinge of his door on the plan, and how wide and high it is. It opens into the room.
pub const DOOR: [f32; 4] = [SIDE + 0.5 * THICK, 18.60, 0.80, 2.02];
/// His window: from where to where, and how high.
const WINDOW: [f32; 4] = [2.30, 3.30, 1.17, 2.17];

const BLUE: Paint = Paint::new(look::PLASTER, [112, 142, 148]).aged(0.32);
const PALE: Paint = Paint::new(look::PLASTER, [212, 206, 188]).aged(0.25);
const LEAF: Paint = Paint::new(look::WOOD, [74, 112, 116]).aged(0.6);

const DAY: Daylight<'static> = Daylight {
    base: 0.21,
    grain: 0.6,
    holes: &[
        Hole { middle: vec3(2.80, 1.67, 21.53), way: Vec3::NEG_Z, area: 2.0 },
        Hole { middle: vec3(1.37, 1.15, 19.00), way: Vec3::X, area: 1.1 },
    ],
};

pub(super) fn room(kit: &mut Kit<'_>) {
    let half = 0.5 * THICK;
    let right = HOUSE[2];
    let outside = |foot: f32, head: f32| Coat { low: super::TURQUOISE, edge: 1.12, high: CREAM.aged(0.6), light: Light::Open([foot, head]) };
    let inner = Coat { low: BLUE, edge: 1.24, high: PALE, light: Light::Day(DAY) };
    let dark = Coat { light: Light::Open([0.0, 0.0]), ..inner };
    let wall = Partition { from: Vec2::ZERO, to: Vec2::ZERO, low: 0.0, high: TOP, thick: THICK, outer: outside(0.62, 0.42), inner, gaps: &[] };
    let door = [Gap { along: [END - DOOR[1] - DOOR[2], END - DOOR[1]], up: [0.0, FLOOR + DOOR[3]] }];
    let window = [Gap { along: [right - WINDOW[1], right - WINDOW[0]], up: [WINDOW[2], WINDOW[3]] }];
    let behind = Coat { low: PALE.shaded(0.8).aged(1.0), edge: 0.5, high: PALE.shaded(0.92).aged(0.9), light: Light::Open([0.7, 0.8]) };
    kit.partition(&Partition { from: vec2(SIDE + half, END), to: vec2(SIDE + half, BETWEEN + half), gaps: &door, ..wall });
    kit.partition(&Partition { from: vec2(SIDE + half, BETWEEN + half), to: vec2(SIDE + half, HOUSE[3]), inner: dark, ..wall });
    kit.partition(&Partition { from: vec2(right, END - half), to: vec2(SIDE + THICK, END - half), outer: behind, gaps: &window, ..wall });
    kit.partition(&Partition { from: vec2(right - half, HOUSE[3]), to: vec2(right - half, END - THICK), outer: behind, ..wall });
    kit.partition(&Partition { from: vec2(SIDE + THICK, BETWEEN), to: vec2(right - THICK, BETWEEN), outer: dark, ..wall });
    let floor = [SIDE, BETWEEN + half, right - THICK, END - THICK];
    kit.lit_level(floor, FLOOR, false, DAY, Paint::new(look::FLOOR, [150, 120, 98]).aged(0.8));
    kit.lit_level(floor, CEILING, true, DAY, PLYWOOD.shaded(0.92).aged(0.8));
    // Nobody walks through the bed.
    kit.solid(vec3(3.72, FLOOR, 19.33), vec3(right - THICK, FLOOR + 0.42, 21.37), true);
    kit.prop_shaded(Prop::Fan, vec3(1.88, FLOOR, 21.02), 1.89, 0.5);
    if !kit.sees(0.2) {
        return;
    }
    shut(kit);
    bars(kit);
    bed(kit);
    things(&mut kit.little());
}

/// The door, and what holds it. It hangs at the side towards the lane.
pub(super) fn door(kit: &mut Kit<'_>, open: f32) {
    let [x, z, wide, high] = DOOR;
    // Shut it lies along the wall, and open it stands in the room.
    let mut kit = kit.at(vec3(x, FLOOR, z), -FRAC_PI_2 + open.clamp(0.0, 1.0) * 1.52);
    leaf(&mut kit, [wide, high], 3, 0.45);
}

/// A door of planks, whose hinge is at the origin and which lies along x. People enter through
/// it along z.
fn leaf(kit: &mut Kit<'_>, [wide, high]: [f32; 2], number: u8, open: f32) {
    let mut kit = kit.in_shade(open);
    let thick = 0.018;
    kit.block_shaded(vec3(0.012, 0.012, -thick), vec3(wide - 0.008, high - 0.012, thick), LEAF, [1.0, 1.0], false);
    for side in [-1.0, 1.0] {
        let (a, b) = (side * thick, side * (thick + 0.012));
        let (front, back) = (a.min(b), a.max(b));
        for (low, up) in [(0.02, 0.17), (0.92, 1.05), (high - 0.14, high - 0.02)] {
            kit.block(vec3(0.02, low, front), vec3(wide - 0.016, up, back), LEAF.shaded(0.88));
        }
        for from in [0.02, wide - 0.116] {
            kit.block(vec3(from, 0.17, front), vec3(from + 0.10, high - 0.14, back), LEAF.shaded(0.94));
        }
        // Its handle and the bolt.
        kit.block(vec3(wide - 0.085, 0.94, back.min(front) - 0.004), vec3(wide - 0.045, 1.10, back.max(front) + 0.004), STEEL);
        kit.tube(&[vec3(wide - 0.065, 1.02, side * 0.03), vec3(wide - 0.065, 1.02, side * 0.075), vec3(wide - 0.16, 1.02, side * 0.075)], &[0.008], 6, STEEL);
    }
    let paint = WHITE;
    kit.centred(Hand::Marker, &number.to_string(), [0.22, 0.2], &|it| vec3(0.5 * wide - it.x, 1.55 + it.y, 0.0195), Vec3::Z, paint);
    kit.centred(Hand::Marker, &number.to_string(), [0.22, 0.2], &|it| vec3(0.5 * wide + it.x, 1.55 + it.y, -0.0195), Vec3::NEG_Z, paint);
}

/// The doors and windows of the other two, with sandals in front of them.
fn shut(kit: &mut Kit<'_>) {
    for (z, number) in [(12.35, 1), (15.55, 2)] {
        let mut kit = kit.at(vec3(SIDE - 0.012, FLOOR, z), -FRAC_PI_2);
        leaf(&mut kit, [0.80, 2.02], number, 0.5);
        frame(&mut kit, [0.80, 2.02]);
        let louvres = Paint::new(look::JOINERY, [196, 190, 174]).with([50, 50, joinery::LOUVRES]).aged(0.5);
        kit.picture(vec2(2.10, 0.0), vec2(1.10, 0.0), 0.98, 1.98, [0.0, 0.0, 1.0, 1.0], louvres);
        for [x0, y0, x1, y1] in [[1.05, 0.93, 2.15, 0.98], [1.05, 1.98, 2.15, 2.03], [1.05, 0.98, 1.10, 1.98], [2.10, 0.98, 2.15, 1.98]] {
            kit.block_shaded(vec3(x0, y0, -0.02), vec3(x1, y1, 0.02), PLANK.shaded(0.9), [0.6, 0.6], true);
        }
    }
    let [x, z, wide, high] = DOOR;
    frame(&mut kit.at(vec3(x - 0.5 * THICK, FLOOR, z), -FRAC_PI_2), [wide, high]);
}

/// The wood around a door that lies along x.
fn frame(kit: &mut Kit<'_>, [wide, high]: [f32; 2]) {
    let mut kit = kit.in_shade(0.6);
    // It reaches a little into the hole, before the sides of the wall.
    for middle in [-0.027, wide + 0.027] {
        kit.stave(vec3(middle, 0.0, -0.005), vec3(0.06, high + 0.06, 0.03), PLANK.shaded(0.85));
    }
    kit.block_shaded(vec3(0.0, high - 0.003, -0.02), vec3(wide, high + 0.06, 0.01), PLANK.shaded(0.85), [1.0, 1.0], true);
}

/// Iron in front of his window, and its frame.
fn bars(kit: &mut Kit<'_>) {
    let [x0, x1, low, high] = WINDOW;
    let z = END - 0.5 * THICK;
    let mut kit = kit.in_shade(0.7);
    for (a, b) in [(vec3(x0, low, z - 0.03), vec3(x1, low + 0.05, z + 0.03)), (vec3(x0, high - 0.05, z - 0.03), vec3(x1, high, z + 0.03)), (vec3(x0, low, z - 0.03), vec3(x0 + 0.05, high, z + 0.03)), (vec3(x1 - 0.05, low, z - 0.03), vec3(x1, high, z + 0.03))] {
        kit.block_shaded(a, b, PLANK, [1.0, 1.0], true);
    }
    let rust = Paint::new(look::PAINT, [86, 62, 50]).with([40, 0, 0]).aged(0.8);
    for bar in 1..8 {
        let x = x0 + (x1 - x0) * bar as f32 / 8.0;
        kit.tube(&[vec3(x, low + 0.03, z), vec3(x, high - 0.03, z)], &[0.0075], 6, rust);
    }
    kit.beam(vec3(x0, 0.5 * (low + high), z), vec3(x1, 0.5 * (low + high), z), 0.012, 0.03, rust);
}

/// Low, of planks, with a mattress that is as thick as a hand is wide. One lies with the head
/// towards the lane.
fn bed(kit: &mut Kit<'_>) {
    let (x0, x1, z0, z1) = (3.75, HOUSE[2] - THICK - 0.01, 19.35, 21.35);
    let mut kit = kit.at(Vec3::Y * FLOOR, 0.0);
    let mut kit = kit.in_shade(0.45);
    for (x, z) in [(x0 + 0.04, z0 + 0.05), (x1 - 0.04, z0 + 0.05), (x0 + 0.04, z1 - 0.05), (x1 - 0.04, z1 - 0.05)] {
        kit.stave(vec3(x, 0.0, z), vec3(0.07, 0.30, 0.07), PLANK);
    }
    kit.block_shaded(vec3(x0, 0.22, z0), vec3(x1, 0.32, z1), PLANK, [0.8, 1.0], true);
    kit.block(vec3(x0, 0.30, z0 - 0.03), vec3(x1, 0.72, z0), PLANK);
    // It sags a little where people have slept.
    let ticking = Paint::new(look::CLOTH, [176, 184, 196]).with([2, 0, 0]).aged(0.6);
    let top = |u: f32, v: f32| {
        let edge = (4.0 * u * (1.0 - u)).min(1.0).powf(0.25) * (6.0 * v * (1.0 - v)).min(1.0).powf(0.25);
        vec3(x0 + 0.02 + (x1 - x0 - 0.04) * u, 0.32 + 0.125 * edge - 0.012 * (3.1 * v).sin() * edge, z0 + 0.02 + (z1 - z0 - 0.04) * v)
    };
    let fine = if kit.near() { [12, 20] } else { [4, 5] };
    kit.surface(fine, vec2(0.9, 2.0), &top, &|_| Vec3::Y, 1.0, ticking);
    kit.block(vec3(x0 + 0.02, 0.32, z0 + 0.02), vec3(x1 - 0.02, 0.37, z1 - 0.02), Paint::new(look::CLOTH, [158, 164, 172]).aged(0.6));
    if !kit.near() {
        return;
    }
    let pillow = |u: f32, v: f32| {
        let edge = (4.0 * u * (1.0 - u)).powf(0.45) * (4.0 * v * (1.0 - v)).powf(0.45);
        vec3(x0 + 0.16 + 0.58 * u, 0.425 + 0.10 * edge - 0.03 * edge * (PI * u).sin() * (PI * v).sin(), z0 + 0.06 + 0.36 * v)
    };
    kit.surface([14, 10], vec2(0.58, 0.36), &pillow, &|_| Vec3::Y, 1.0, Paint::new(look::CLOTH, [206, 200, 184]).aged(0.5));
    // A sarong, folded at its end.
    let batik = Paint::new(look::CLOTH, [112, 62, 44]).aged(0.3);
    kit.block(vec3(x0 + 0.20, 0.43, z1 - 0.42), vec3(x1 - 0.22, 0.475, z1 - 0.12), batik);
    kit.block(vec3(x0 + 0.21, 0.475, z1 - 0.41), vec3(x1 - 0.23, 0.50, z1 - 0.13), batik.shaded(1.25));
}

/// The shelf, which waits for four phones, the nail in the wall, and what the last one who
/// lived here has left behind.
fn things(kit: &mut Kit<'_>) {
    let mut kit = kit.at(Vec3::Y * FLOOR, 0.0);
    let wall = SIDE + THICK;
    let mut kit = kit.in_shade(0.5);
    kit.block_shaded(vec3(wall, 1.525, 19.70), vec3(wall + 0.21, 1.55, 20.90), PLANK, [1.0, 1.0], true);
    for z in [19.88, 20.72] {
        kit.block_shaded(vec3(wall, 1.36, z - 0.012), vec3(wall + 0.02, 1.525, z + 0.012), PLANK.shaded(0.8), [1.0, 1.0], true);
        kit.beam(vec3(wall + 0.01, 1.38, z), vec3(wall + 0.17, 1.52, z), 0.02, 0.02, PLANK.shaded(0.8));
    }
    if !kit.near() {
        return;
    }
    let between = BETWEEN + 0.5 * THICK;
    kit.tube(&[vec3(2.90, 1.70, between), vec3(2.90, 1.712, between + 0.035)], &[0.0022], 6, STEEL);
    kit.tube(&[vec3(2.90, 1.712, between + 0.034), vec3(2.90, 1.712, between + 0.036)], &[0.0045], 6, STEEL);
    // The switch beside the door, with a wire that runs up the wall, and a socket at the bed.
    kit.block(vec3(wall, 1.20, 19.52), vec3(wall + 0.012, 1.28, 19.59), WHITE.shaded(0.85));
    kit.tube(&[vec3(wall + 0.006, 1.28, 19.555), vec3(wall + 0.006, CEILING - FLOOR, 19.555)], &[0.005], 4, WHITE.shaded(0.7));
    kit.block(vec3(3.45, 0.42, between), vec3(3.53, 0.50, between + 0.03), WHITE.shaded(0.85));
    // A page of a calendar from some year, and hooks for clothes.
    let paper = Paint::new(look::PAINT, [196, 186, 158]).with([10, 0, 0]).aged(0.6);
    let back = HOUSE[2] - THICK - 0.003;
    kit.face([vec3(back, 1.30, 20.62), vec3(back, 1.30, 20.20), vec3(back, 1.86, 20.20), vec3(back, 1.86, 20.62)], Vec3::NEG_X, 1.0, paper);
    kit.face([vec3(back - 0.001, 1.52, 20.59), vec3(back - 0.001, 1.52, 20.23), vec3(back - 0.001, 1.83, 20.23), vec3(back - 0.001, 1.83, 20.59)], Vec3::NEG_X, 1.0, Paint { colour: [92, 124, 132], ..paper });
    kit.block(vec3(3.55, 1.64, between), vec3(4.45, 1.70, between + 0.018), PLANK);
    for hook in 0..5 {
        let x = 3.65 + 0.175 * hook as f32;
        kit.tube(&[vec3(x, 1.67, between + 0.018), vec3(x, 1.655, between + 0.06), vec3(x, 1.685, between + 0.07)], &[0.004], 5, BLACK);
    }
    kit.prop_shaded(Prop::PlasticCrate, vec3(4.32, 0.0, 18.80), 0.06, 0.6);
}

/// What the wall behind them looks at.
pub(super) const GARDEN: [f32; 4] = [SIDE + 0.2, END + 0.35, HALF - 0.4, DEEP - 0.5];
