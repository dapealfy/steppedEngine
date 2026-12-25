//! The foyer: the cabin behind the ticket window, the bar where there were peanuts and ice, and
//! two ways with curtains into the hall.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use glam::{Vec2, Vec3, vec2, vec3};

use super::posters::poster;
use super::{ARCHES, BETWEEN, BRASS, CORAL, CREAM, DARK, FLOOR, FOYER_DAY, FOYER_TOP, FRONT, GLASS, HALF, IRON, ROOM, ROUND, TERRAZZO, THICK, VELVET, WHITE, WOOD, hall};
use crate::Prop;
use crate::inside::{Coat, Gap, Light, Partition};
use crate::lettering::Hand;
use crate::masks::{ball, disc};
use crate::mesh::{Kit, Paint, look};

pub(super) const FLOORING: Paint = TERRAZZO;
pub(super) const LOW: Paint = Paint::new(look::PLASTER, [142, 68, 54]).aged(0.24);
pub(super) const EDGE: f32 = 1.42;
pub(super) const HIGH: Paint = Paint::new(look::PLASTER, [188, 190, 162]).aged(0.24);
/// The cabin: half as wide as it is, how far it reaches into the foyer, how high it is, and half
/// the width of its way in.
const CABIN: [f32; 4] = [1.45, 5.55, 2.62, 0.42];
/// The bar on the plan, and how high it is. Whoever serves gets behind it at its far end.
const BAR: [f32; 4] = [-7.35, 7.30, -6.75, 10.85];
const BAR_HIGH: f32 = 1.08;

pub(super) fn foyer(kit: &mut Kit<'_>) {
    let side = HALF - ROUND;
    for (y, down, paint) in [(FLOOR, false, FLOORING), (FOYER_TOP, true, CREAM.shaded(0.9).aged(0.28))] {
        kit.lit_level([-side, FRONT, side, FRONT + ROUND], y, down, FOYER_DAY, paint);
        kit.lit_level([-ROOM, FRONT + ROUND, ROOM, BETWEEN], y, down, FOYER_DAY, paint);
        let steps = kit.round(12).min(12);
        let out = if down { Vec3::NEG_Y } else { Vec3::Y };
        for sign in [-1.0, 1.0] {
            let middle = vec3(sign * side, y, FRONT + ROUND);
            let rim = |it: usize| {
                let turn = it as f32 / steps as f32 * FRAC_PI_2;
                middle + vec3(sign * turn.sin(), 0.0, -turn.cos()) * (ROUND - 0.05)
            };
            for it in 0..steps {
                kit.tri([middle, rim(it), rim(it + 1)], out, 0.29, paint);
            }
        }
    }
    cabin(kit);
    bar(kit);
    bench(kit);
    if !kit.sees(0.2) {
        return;
    }
    curtains(kit);
    let mut kit = kit.little();
    signs(&mut kit);
    above(&mut kit);
    if kit.near() {
        rubbish(&mut kit);
    }
}

/// Where whoever sells the tickets sits.
fn cabin(kit: &mut Kit<'_>) {
    let [half, deep, high, way] = CABIN;
    let outer = Coat { low: WOOD.shaded(0.85), edge: 1.02, high: CREAM.aged(0.28), light: Light::Day(FOYER_DAY) };
    let inner = Coat { low: LOW, edge: 1.02, high: HIGH.shaded(0.9), light: Light::Open([0.24, 0.30]) };
    let near = FRONT + THICK;
    let wall = Partition { from: Vec2::ZERO, to: Vec2::ZERO, low: 0.0, high, thick: 0.08, outer, inner, gaps: &[] };
    let gap = [Gap { along: [half - way, half + way], up: [0.0, FLOOR + 2.0] }];
    kit.partition(&Partition { from: vec2(half - 0.04, near), to: vec2(half - 0.04, deep), ..wall });
    kit.partition(&Partition { from: vec2(half, deep - 0.04), to: vec2(-half, deep - 0.04), gaps: &gap, ..wall });
    kit.partition(&Partition { from: vec2(-half + 0.04, deep), to: vec2(-half + 0.04, near), ..wall });
    kit.level([-half, near, half, deep], high, 0.14, WOOD.shaded(0.7));
    kit.ceiling([-half, near, half, deep], high - 0.03, 0.12, HIGH);
    // The board on which the tickets were torn off lies on the sill of the window.
    let sill = 1.02;
    kit.block_shaded(vec3(-1.10, sill - 0.05, FRONT - 0.42), vec3(1.10, sill, near + 0.14), WOOD, [0.3, 0.4], true);
    if !kit.near() {
        return;
    }
    let mut kit = kit.little();
    for (x, colour, wide) in [(-0.62, [196, 84, 70], 0.055), (-0.48, [214, 190, 120], 0.048), (0.52, [122, 160, 150], 0.06)] {
        let roll = Paint::new(look::PAINT, colour).with([20, 0, 0]).aged(0.6);
        kit.lathe(vec3(x, sill, 3.72), &[(wide, 0.0), (wide, 0.045), (0.012, 0.046)], 14, roll);
    }
    kit.block(vec3(0.05, sill, 3.62), vec3(0.33, sill + 0.03, 3.82), Paint::new(look::CLOTH, [70, 44, 40]).aged(0.8));
    // Keys hung here, and a calendar has left its outline on the wall.
    kit.block(vec3(-half + 0.08, 1.52, 4.4), vec3(-half + 0.10, 1.72, 5.0), WOOD);
    for hook in 0..5 {
        let z = 4.46 + 0.12 * hook as f32;
        kit.tube(&[vec3(-half + 0.10, 1.60, z), vec3(-half + 0.13, 1.59, z), vec3(-half + 0.135, 1.61, z)], &[0.003], 4, BRASS);
    }
    kit.prop_shaded(Prop::Stool, vec3(-0.95, FLOOR, 4.95), 0.4, 0.14);
}

/// The bar, its shelves, and what it cost then.
fn bar(kit: &mut Kit<'_>) {
    let [x0, z0, x1, z1] = BAR;
    let top = FLOOR + BAR_HIGH;
    kit.block_shaded(vec3(x0, FLOOR, z0), vec3(x1, top - 0.05, z1), WOOD, [0.29, 0.32], false);
    kit.block_shaded(vec3(-ROOM, FLOOR, z0), vec3(x0, top - 0.05, z0 + 0.55), WOOD, [0.29, 0.32], false);
    kit.block_shaded(vec3(x0 - 0.06, top - 0.05, z0 - 0.06), vec3(x1 + 0.08, top, z1 + 0.06), TERRAZZO.shaded(1.15), [0.30, 0.32], true);
    kit.block_shaded(vec3(-ROOM, top - 0.05, z0 - 0.06), vec3(x0 - 0.06, top, z0 + 0.61), TERRAZZO.shaded(1.15), [0.30, 0.32], true);
    let shelf = -ROOM + 0.30;
    kit.block_shaded(vec3(-ROOM, FLOOR, z0 + 0.61), vec3(shelf + 0.10, FLOOR + 0.90, z1 - 0.3), WOOD.shaded(0.8), [0.24, 0.29], false);
    if !kit.sees(0.2) {
        return;
    }
    let mut kit = kit.little();
    for y in [FLOOR + 1.42, FLOOR + 1.80, FLOOR + 2.18] {
        kit.block_shaded(vec3(-ROOM, y, z0 + 0.7), vec3(shelf, y + 0.03, z1 - 0.4), WOOD, [0.26, 0.30], true);
    }
    // Strips of brass on its front, and a rail for tired feet.
    for y in [0.30, 0.55, 0.80] {
        kit.block_shaded(vec3(x1, FLOOR + y, z0), vec3(x1 + 0.012, FLOOR + y + 0.03, z1), BRASS, [0.32; 2], true);
        kit.block_shaded(vec3(-ROOM, FLOOR + y, z0 - 0.012), vec3(x1, FLOOR + y + 0.03, z0), BRASS, [0.32; 2], true);
    }
    // What it cost, on a board above the shelves.
    let wall = -ROOM + 0.02;
    kit.block_shaded(vec3(wall, 2.62, 7.95), vec3(wall + 0.03, 3.62, 10.35), Paint::new(look::PAINT, [40, 66, 60]).with([30, 0, 0]).aged(0.8), [0.32; 2], true);
    let out = wall + 0.033;
    let mut write = |text: &str, size: f32, z: f32, y: f32, paint: Paint| {
        // Whoever reads it has the street on the left.
        kit.centred(Hand::Brush, text, [size, 2.2], &|it| vec3(out, y + it.y, z + it.x), Vec3::X, paint);
    };
    write("ES LILIN  KACANG  JAGUNG", 0.19, 9.15, 3.30, CREAM);
    write("limun dingin", 0.22, 9.15, 3.02, Paint { colour: [214, 170, 84], ..CREAM });
    write("dilarang merokok di dalam", 0.10, 9.15, 2.78, CREAM);
    if !kit.near() {
        return;
    }
    kit.prop_shaded(Prop::CashRegister, vec3(-7.05, top, 8.05), FRAC_PI_2 + PI, 0.18);
    let glass = Paint::new(look::PAINT, [74, 92, 70]).with([190, 0, 0]).aged(0.7);
    for (index, (z, y)) in [(8.25, 1.45), (8.36, 1.45), (8.62, 1.45), (9.60, 1.45), (8.90, 1.83), (9.02, 1.83), (9.95, 1.83), (9.30, 2.21)].into_iter().enumerate() {
        let colour = [[74, 92, 70], [104, 72, 46], [142, 150, 140]][index % 3];
        let bottle = [(0.036, 0.0), (0.038, 0.02), (0.038, 0.15), (0.015, 0.20), (0.013, 0.26), (0.0, 0.262)];
        kit.lathe(vec3(-ROOM + 0.15, FLOOR + y, z), &bottle, 10, Paint { colour, ..glass });
    }
    // The case for the peanuts, empty.
    let (a, b) = (vec3(-7.28, top, 9.55), vec3(-6.84, top + 0.52, 10.35));
    for (x, z) in [(a.x, a.z), (b.x, a.z), (b.x, b.z), (a.x, b.z)] {
        kit.block(vec3(x - 0.012, a.y, z - 0.012), vec3(x + 0.012, b.y, z + 0.012), BRASS.shaded(0.8));
    }
    kit.block_shaded(vec3(a.x - 0.02, b.y, a.z - 0.02), vec3(b.x + 0.02, b.y + 0.03, b.z + 0.02), CORAL, [0.32; 2], true);
    let around = [vec2(a.x, a.z), vec2(b.x, a.z), vec2(b.x, b.z), vec2(a.x, b.z)];
    for side in 0..4 {
        kit.pane(around[side], around[(side + 1) % 4], a.y, b.y, 0.2, GLASS);
    }
}

/// A long seat of red velvet along the right wall, and the door to the projector.
fn bench(kit: &mut Kit<'_>) {
    let (z0, z1, wall) = (6.55, 9.55, ROOM);
    kit.block_shaded(vec3(wall - 0.62, FLOOR, z0), vec3(wall, FLOOR + 0.30, z1), WOOD.shaded(0.8), [0.24, 0.27], false);
    kit.block_shaded(vec3(wall - 0.66, FLOOR + 0.30, z0), vec3(wall, FLOOR + 0.45, z1), VELVET, [0.27, 0.30], true);
    kit.block_shaded(vec3(wall - 0.14, FLOOR + 0.45, z0), vec3(wall, FLOOR + 0.98, z1), VELVET.shaded(0.9), [0.27, 0.30], false);
    if !kit.near() {
        return;
    }
    let mut kit = kit.little();
    for button in 0..12 {
        for y in [0.60, 0.80] {
            let at = vec3(wall - 0.142, FLOOR + y, z0 + 0.125 + 0.25 * button as f32);
            ball(&mut kit, at, 0.012, BRASS);
        }
    }
    // Where it is torn one sees the stuffing.
    let stuffing = Paint::new(look::CLOTH, [188, 172, 130]).aged(0.8);
    let y = FLOOR + 0.452;
    kit.fan(&[vec3(8.75, y, 7.6), vec3(8.95, y, 7.55), vec3(9.02, y, 7.8), vec3(8.9, y, 8.05), vec3(8.78, y, 7.9)], Vec3::Y, 0.16, stuffing);
}

/// Velvet in folds that somebody has pushed aside, on both sides of the ways into the hall.
fn curtains(kit: &mut Kit<'_>) {
    let [away, wide, high] = ARCHES;
    let z = BETWEEN - 0.5 * THICK - 0.10;
    let fine = if kit.near() { [30, 6] } else { [10, 1] };
    for (index, middle) in [-away, away].into_iter().enumerate() {
        for side in [-1.0, 1.0] {
            // One of the four has been torn off below the rail.
            let foot = if index == 1 && side > 0.0 { FLOOR + 1.55 } else { FLOOR + 0.04 };
            let head = FLOOR + high + 0.12;
            let edge = middle + side * (0.5 * wide + 0.28);
            let at = |u: f32, v: f32| {
                // Tied together at the height of a hand.
                let tied = 1.0 - 0.45 * (-((v - 0.60) / 0.16).powi(2)).exp();
                let x = edge - side * u * 0.62 * tied;
                vec3(x, head - (head - foot) * v, z - 0.045 * (u * 5.0 * TAU).sin() * tied + 0.02 * (v * 3.0).sin())
            };
            kit.surface(fine, vec2(0.62, 2.7), &at, &|_| Vec3::NEG_Z, 0.27, VELVET);
            kit.surface(fine, vec2(0.62, 2.7), &at, &|_| Vec3::Z, 0.22, VELVET.shaded(0.7));
        }
        let rail = FLOOR + high + 0.13;
        kit.tube(&[vec3(middle - 0.5 * wide - 0.35, rail, z), vec3(middle + 0.5 * wide + 0.35, rail, z)], &[0.022], kit.sides(8), BRASS);
        // A border of the same cloth hides the rail, except where it hangs down.
        let border = |u: f32, v: f32| {
            let droop = if index == 1 { 0.35 * (u - 0.7).max(0.0) } else { 0.0 };
            vec3(middle + (u - 0.5) * (wide + 0.8), rail + 0.20 - (0.36 + 0.03 * (u * 9.0 * TAU).cos()) * v - droop * v, z - 0.07 - 0.02 * (u * 18.0 * TAU).sin() * v)
        };
        kit.surface([if kit.near() { 72 } else { 9 }, 2], vec2(3.0, 0.4), &border, &|_| Vec3::NEG_Z, 0.28, VELVET.shaded(1.15));
    }
}

/// What is written on the walls, posters, and a reel of plaster between the two ways.
fn signs(kit: &mut Kit<'_>) {
    let wall = BETWEEN - 0.5 * THICK;
    for (x, text) in [(-ARCHES[0], "PINTU 1"), (ARCHES[0], "PINTU 2")] {
        kit.block_shaded(vec3(x - 0.62, 3.22, wall - 0.05), vec3(x + 0.62, 3.58, wall), CORAL, [0.32; 2], true);
        kit.centred(Hand::Heavy, text, [0.30, 1.1], &|it| vec3(x + it.x, 3.30 + it.y, wall - 0.053), Vec3::NEG_Z, CREAM);
    }
    let gold = BRASS.shaded(0.9).aged(0.8);
    let middle = vec2(0.0, 2.35);
    disc(kit, middle, Vec2::splat(1.02), [wall - 0.07, 0.07], [gold, gold.shaded(0.7)]);
    disc(kit, middle, Vec2::splat(0.92), [wall - 0.072, 0.002], [CORAL, CORAL]);
    for hole in 0..5 {
        let at = middle + Vec2::from_angle(FRAC_PI_2 + hole as f32 * TAU / 5.0) * 0.54;
        disc(kit, at, Vec2::splat(0.26), [wall - 0.082, 0.010], [gold, gold.shaded(0.7)]);
        disc(kit, at, Vec2::splat(0.21), [wall - 0.084, 0.002], [DARK, DARK]);
    }
    disc(kit, middle, Vec2::splat(0.13), [wall - 0.090, 0.018], [gold, gold.shaded(0.7)]);
    // The door to the room above, which is locked.
    let mut right = kit.at(vec3(ROOM, 0.0, 10.75), -FRAC_PI_2 + PI);
    let leaf = WOOD.shaded(0.75);
    right.block_shaded(vec3(-0.45, FLOOR, -0.05), vec3(0.45, FLOOR + 2.05, 0.0), leaf, [0.26, 0.29], false);
    right.block_shaded(vec3(-0.30, FLOOR + 1.50, -0.056), vec3(0.30, FLOOR + 1.66, -0.05), WHITE, [0.29; 2], false);
    right.centred(Hand::Print, "KAMAR PROYEKTOR", [0.075, 0.54], &|it| vec3(it.x, FLOOR + 1.555 + it.y, -0.058), Vec3::NEG_Z, Paint { colour: [60, 40, 36], ..WHITE });
    right.tube(&[vec3(0.36, FLOOR + 1.0, -0.05), vec3(0.36, FLOOR + 1.0, -0.10), vec3(0.24, FLOOR + 1.0, -0.10)], &[0.010], 6, BRASS);
    if !kit.near() {
        return;
    }
    for (z, film, lean) in [(7.0, 4, 0.0), (8.05, 1, 0.02), (9.1, 3, -0.05)] {
        let mut kit = kit.at(vec3(ROOM - 0.012, 1.55, z), -FRAC_PI_2 + PI);
        kit.in_shade(0.3).block_shaded(vec3(-0.43, -0.06, -0.006), vec3(0.43, 1.20, 0.012), BRASS.shaded(0.7), [1.0; 2], true);
        poster(&mut kit.at(vec3(0.0, 0.0, -0.010), 0.0).in_shade(0.3), film, 0.78, lean);
    }
}

/// Rings on the ceiling around a lamp of five balls, one of which is gone.
fn above(kit: &mut Kit<'_>) {
    let middle = vec3(0.0, FOYER_TOP, 8.5);
    let sides = kit.round(36);
    for (radius, down, paint) in [(2.35, 0.03, CORAL), (2.05, 0.05, CREAM), (1.10, 0.07, CORAL), (0.95, 0.09, CREAM)] {
        let rim: Vec<Vec3> = (0..sides).map(|it| Vec2::from_angle(it as f32 / sides as f32 * TAU) * radius).map(|it| middle + vec3(it.x, -down, it.y)).collect();
        kit.fan(&rim, Vec3::NEG_Y, 0.28, paint.shaded(0.85).aged(0.28));
    }
    let milk = Paint::new(look::PAINT, [186, 180, 160]).with([150, 0, 0]).aged(0.6);
    for arm in 0..5 {
        let way = Vec2::from_angle(arm as f32 * TAU / 5.0 + 0.3) * 0.46;
        let end = middle + vec3(way.x, -0.72, way.y);
        kit.tube(&[middle - Vec3::Y * 0.09, middle - Vec3::Y * 0.55, end], &[0.012], 6, BRASS);
        if arm != 3 {
            ball(kit, end - Vec3::Y * 0.11, 0.125, milk);
        }
    }
}

/// What has been left on its floor.
fn rubbish(kit: &mut Kit<'_>) {
    // Cans of film, one of them open.
    let tin = Paint::new(look::PAINT, [136, 134, 126]).with([150, 0, 0]).aged(0.8);
    for (index, (x, z, y)) in [(8.72, 11.35, 0.0), (8.74, 11.37, 0.045), (8.70, 11.34, 0.09), (8.73, 11.36, 0.135), (8.32, 11.55, 0.0)].into_iter().enumerate() {
        let foot = vec3(x, FLOOR + y, z);
        kit.lathe(foot, &[(0.185, 0.0), (0.19, 0.004), (0.19, 0.040), (0.0, 0.042)], 20, tin.shaded(1.0 - 0.06 * index as f32));
    }
    let paper = |colour: [u8; 3]| Paint::new(look::PAINT, colour).with([10, 0, 0]).aged(0.7);
    let mut dice = crate::dice::Dice::new(61);
    for scrap in 0..26 {
        let at = vec2(dice.range(-6.2, 8.2), dice.range(5.9, 11.6));
        let way = Vec2::from_angle(dice.range(0.0, TAU));
        let size = if scrap % 5 == 0 { 0.13 } else { 0.035 };
        let colour = dice.pick(&[[206, 198, 176], [188, 150, 96], [196, 92, 76], [168, 176, 160]]);
        let four = [vec2(-1.0, -0.6), vec2(1.0, -0.6), vec2(1.0, 0.6), vec2(-1.0, 0.6)].map(|it| at + way.rotate(it * size));
        let places = std::array::from_fn(|it| vec3(four[it].x, FLOOR + 0.004 + 0.06 * size * (it % 3) as f32, four[it].y));
        kit.face(places, Vec3::Y, 0.14, paper(colour));
    }
    // A lath and a board that have come down from the ceiling.
    kit.beam(vec3(3.2, FLOOR + 0.02, 10.9), vec3(4.6, FLOOR + 0.02, 11.4), 0.05, 0.02, WOOD);
    kit.beam(vec3(8.0, FLOOR + 0.02, 5.6), vec3(7.2, FLOOR + 0.75, 4.25), 0.12, 0.02, hall::LOW);
    for bar in 0..2 {
        let x = 8.55 + 0.34 * bar as f32;
        kit.beam(vec3(x, FLOOR, 5.80), vec3(x - 0.15, FLOOR + 2.4, 5.35), 0.035, 0.06, IRON);
    }
    for rung in 1..8 {
        let share = rung as f32 / 8.0;
        let left = vec3(8.55, FLOOR, 5.80).lerp(vec3(8.40, FLOOR + 2.4, 5.35), share);
        kit.beam(left, left + Vec3::X * 0.34, 0.03, 0.03, IRON);
    }
}
