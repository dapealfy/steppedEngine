//! The warung of Ibu Komang in Macanraja: an eating house that is open to its lane. Behind it a
//! narrow yard, where the washing dries, ends at a low wall above the sea, and three rooms in it
//! are to let. The last one is Rafael's. One can walk through all of it.
//!
//! x runs to the right as seen from the lane, y up from it, and z away from it.

mod room;
mod stall;
mod yard;

use glam::{Vec2, Vec3, vec2, vec3};
use studio_core::Lamp;

use crate::Lot;
use crate::inside::{Coat, Daylight, Gap, Hole, Light, Partition};
use crate::lettering::Hand;
use crate::masks::ball;
use crate::mesh::{Kit, Mesh, Paint, look};
use crate::roof::{Roof, Under};

pub use room::DOOR as ROOM_DOOR;

/// Half the lot, and how deep it is.
const HALF: f32 = 5.0;
const DEEP: f32 = 24.0;
/// The house: the outer sides of its walls, how thick they are, its floor and its ceiling.
const HOUSE: [f32; 4] = [-3.40, 5.0, 4.80, 11.5];
const THICK: f32 = 0.14;
pub const FLOOR: f32 = 0.12;
const TOP: f32 = 2.95;
/// Where the two colours of its walls meet.
const BAND: f32 = 1.27;
/// The open front, and above the counter: from where to where.
const FRONT: [f32; 2] = [-3.10, 0.88];
const HATCH: [f32; 2] = [1.02, 4.50];
const LINTEL: f32 = 2.42;
/// How high the counter is, and half the width of the doorway to the yard.
const COUNTER: f32 = 0.98;
const DOORWAY: f32 = 0.55;
/// Where the terrace begins, and the edge of the iron above it.
const TERRACE: f32 = 3.0;
const AWNING: f32 = 2.62;

const TURQUOISE: Paint = Paint::new(look::PLASTER, [84, 142, 138]).aged(0.45);
const CREAM: Paint = Paint::new(look::PLASTER, [226, 214, 186]).aged(0.4);
const TILE: Paint = Paint::new(look::FLOOR, [142, 82, 62]).aged(0.5);
const CONCRETE: Paint = Paint::new(look::CONCRETE, [148, 142, 132]).aged(0.6);
const PLANK: Paint = Paint::new(look::WOOD, [128, 88, 56]).aged(0.5);
const PLYWOOD: Paint = Paint::new(look::PAINT, [204, 194, 172]).with([30, 0, 0]).aged(0.5);
const IRON: Paint = Paint::new(look::IRON, [96, 122, 104]).aged(0.8);
const GREEN: Paint = Paint::new(look::PAINT, [40, 96, 74]).with([90, 0, 0]).aged(0.5);
const STEEL: Paint = Paint::new(look::PAINT, [172, 174, 174]).with([200, 0, 0]).aged(0.2);
const WHITE: Paint = Paint::new(look::PAINT, [238, 234, 224]).with([90, 0, 0]).aged(0.25);
const BLACK: Paint = Paint::new(look::PAINT, [30, 30, 32]).with([110, 0, 0]).aged(0.2);
const RED: Paint = Paint::new(look::PAINT, [190, 36, 30]).with([90, 0, 0]).aged(0.2);
const YELLOW: Paint = Paint::new(look::PAINT, [246, 200, 48]).with([80, 0, 0]).aged(0.2);
const BULB: Paint = Paint::new(look::LAMP, [255, 206, 140]);

/// What the house sees of the daylight: through its front, over the counter, and a little past
/// the curtain. The iron over the terrace takes some of it.
const DAY: Daylight<'static> = Daylight {
    base: 0.19,
    grain: 0.7,
    holes: &[
        Hole { middle: vec3(-1.1, 1.3, 5.07), way: Vec3::Z, area: 8.5 },
        Hole { middle: vec3(2.76, 1.7, 5.07), way: Vec3::Z, area: 4.2 },
        Hole { middle: vec3(0.0, 1.2, 11.43), way: Vec3::NEG_Z, area: 1.0 },
    ],
};

pub fn komang(kit: &mut Kit<'_>, lot: &Lot) {
    kit.furnished(|kit| all_of_it(kit, lot));
}

fn all_of_it(kit: &mut Kit<'_>, lot: &Lot) {
    kit.hook(vec3(HOUSE[0], TOP - 0.1, HOUSE[1]));
    kit.ramp(lot, -HALF + 0.1, HALF - 0.1);
    kit.bay(vec3(4.25, 0.0, 2.1));
    // Two narrow ones, for no pole stands in front of those.
    kit.way_in(-HALF + 0.4, -0.4);
    kit.way_in(0.4, HALF - 0.4);
    lamps(kit);
    forecourt(kit);
    house(kit);
    terrace(kit);
    yard::yard(kit);
    room::room(kit);
    if kit.sees(0.2) {
        stall::stall(kit);
    }
}

/// The door of Rafael's room: `open` goes from 0 for shut to 1. It moves, so it is no part of
/// the building.
pub fn room_door(mesh: &mut Mesh, lot: &Lot, open: f32) {
    let mut kit = Kit::new(mesh, crate::Detail::Near, vec3(lot.front.x, lot.level, lot.front.y), lot.into);
    room::door(&mut kit, open);
}

/// Bulbs, and a tube over the stove that is on by day as well.
fn lamps(kit: &mut Kit<'_>) {
    let bulbs = [(vec3(-1.2, 2.18, 3.9), 3.6, 4.8), (vec3(-1.6, 2.30, 7.0), 5.0, 5.4), (vec3(-1.6, 2.30, 9.8), 4.4, 5.0), (vec3(0.65, 2.30, 13.6), 3.2, 4.6), (vec3(0.65, 2.30, 17.9), 3.2, 4.4), (vec3(2.95, 2.22, 19.95), 6.0, 4.6)];
    for (place, power, reach) in bulbs {
        kit.lamp(place, Lamp::WARM * power, reach);
        if kit.sees(0.2) {
            bulb(&mut kit.little(), place);
        }
    }
    kit.lamp(vec3(2.45, 1.56, 5.34), Lamp::WARM * 1.2, 1.7);
    let tube = vec3(2.6, 2.72, 7.6);
    kit.lamp_inside(tube - Vec3::Y * 0.1, Lamp::WHITE * 6.0, 6.0);
    if kit.sees(0.2) {
        let mut kit = kit.little();
        kit.block_shaded(tube + vec3(-0.03, 0.03, -0.62), tube + vec3(0.03, 0.08, 0.62), WHITE, [0.5, 0.5], true);
        kit.tube(&[tube - Vec3::Z * 0.58, tube + Vec3::Z * 0.58], &[0.015], 8, Paint::new(look::LAMP, [236, 246, 255]).with([1, 0, 0]));
    }
}

/// A bulb in its socket on a wire.
fn bulb(kit: &mut Kit<'_>, place: Vec3) {
    kit.tube(&[place + Vec3::Y * 0.60, place + Vec3::Y * 0.10], &[0.005], 4, BLACK);
    kit.tube(&[place + Vec3::Y * 0.10, place + Vec3::Y * 0.03], &[0.017], 8, BLACK);
    ball(kit, place, 0.036, BULB);
}

/// Where cars and scooters stop.
fn forecourt(kit: &mut Kit<'_>) {
    kit.level([-HALF, 0.0, HALF, TERRACE], 0.012, 0.95, CONCRETE);
    kit.level([-HALF, TERRACE, HOUSE[0], 11.5], 0.012, 0.75, CONCRETE.shaded(0.94));
    if !kit.near() {
        return;
    }
    let mut kit = kit.little();
    let oil = Paint::new(look::PAINT, [116, 108, 96]).with([40, 0, 0]).aged(0.5);
    for (x, z, size, own) in [(0.5, 1.5, 0.34, 1.0), (0.9, 1.1, 0.13, 2.0), (4.1, 1.9, 0.20, 4.0), (-2.6, 0.9, 0.16, 7.0)] {
        let turn = |it: usize| it as f32 * 0.31416;
        let edge = |it: usize| Vec2::from_angle(turn(it)) * size * (1.0 + 0.16 * (2.0 * turn(it) + own).sin() + 0.09 * (5.0 * turn(it) + 2.0 * own).sin());
        let line: Vec<Vec3> = (0..20).map(edge).map(|it| vec3(x + it.x, 0.015, z + 0.7 * it.y)).collect();
        kit.fan(&line, Vec3::Y, 0.95, oil);
    }
    // Cracks that somebody has filled.
    for line in [&[(-4.9, 1.7), (-3.4, 1.9), (-2.2, 1.6), (-0.9, 2.1)][..], &[(1.9, 0.1), (2.2, 1.0), (1.8, 1.9), (2.3, 2.9)]] {
        for pair in line.windows(2) {
            let [a, b] = [pair[0], pair[1]].map(|(x, z)| vec3(x, 0.006, z));
            kit.beam(a, b, 0.018, 0.02, CONCRETE.shaded(0.62));
        }
    }
}

/// The house with the tables, from its walls to its roof.
fn house(kit: &mut Kit<'_>) {
    let [x0, z0, x1, z1] = HOUSE;
    let middle = 0.5 * THICK;
    let inner = Coat { low: TURQUOISE.aged(0.25), edge: BAND, high: CREAM.aged(0.15), light: Light::Day(DAY) };
    let below = Coat { light: Light::Open([0.62, 0.42]), ..inner };
    let outer = Coat { low: CREAM.shaded(0.72).aged(0.8), edge: 0.55, high: CREAM.shaded(0.9).aged(0.75), light: Light::Open([0.6, 0.75]) };
    let front = [Gap { along: [FRONT[0] - x0, FRONT[1] - x0], up: [0.0, LINTEL] }, Gap { along: [HATCH[0] - x0, HATCH[1] - x0], up: [COUNTER - 0.04, LINTEL] }];
    let back = [Gap { along: [x1 - DOORWAY, x1 + DOORWAY], up: [0.0, FLOOR + 2.05] }];
    let wall = Partition { from: Vec2::ZERO, to: Vec2::ZERO, low: 0.0, high: TOP, thick: THICK, outer, inner, gaps: &[] };
    let (left, right, near, far) = (x0 + middle, x1 - middle, z0 + THICK, z1 - THICK);
    kit.partition(&Partition { from: vec2(x0, z0 + middle), to: vec2(x1, z0 + middle), outer: below, gaps: &front, ..wall });
    kit.partition(&Partition { from: vec2(right, near), to: vec2(right, far), ..wall });
    kit.partition(&Partition { from: vec2(x1, z1 - middle), to: vec2(x0, z1 - middle), gaps: &back, ..wall });
    kit.partition(&Partition { from: vec2(left, far), to: vec2(left, near), ..wall });
    kit.lit_level(HOUSE, FLOOR, false, DAY, TILE);
    kit.lit_level(HOUSE, TOP, true, DAY, PLYWOOD);
    if kit.near() {
        // Battens hide the joints of the ceiling, and rain has come through it once.
        let mut kit = kit.little();
        for x in [-2.18, -0.96, 0.26, 1.48, 2.70, 3.92] {
            kit.block_shaded(vec3(x - 0.02, TOP - 0.012, z0), vec3(x + 0.02, TOP, z1), PLYWOOD.shaded(0.8), [0.3, 0.3], true);
        }
        let stain = Paint { colour: [168, 142, 104], ..PLYWOOD };
        for (x, z, size) in [(3.2, 9.9, 0.42), (-2.6, 8.4, 0.26)] {
            let line: Vec<Vec3> = (0..12).map(|it| Vec2::from_angle(it as f32 * std::f32::consts::FRAC_PI_6) * size * (1.0 + 0.2 * (it as f32 * 2.3).sin())).map(|it| vec3(x + it.x, TOP - 0.002, z + it.y)).collect();
            kit.fan(&line, Vec3::NEG_Y, 0.25, stain);
        }
    }
    let cover = Paint::new(look::TILES, [156, 84, 58]).aged(0.7);
    let roof = Roof {
        middle: vec2(0.65, 0.5 * (z0 + z1)),
        half: vec2(4.35, 3.8),
        eaves: 2.78,
        rise: 1.55,
        cover,
        thick: 0.1,
        // Its gables lie a little before the walls, which reach up behind them.
        under: Under::Soffit(vec2(4.055, 3.25), PLANK.shaded(0.7)),
        board: PLANK.shaded(0.9),
        ridge: cover.shaded(0.85),
        crown: None,
    };
    kit.gable(&roof, outer.high);
}

/// The part in front with one table, below a roof of iron, and the name on its edge.
fn terrace(kit: &mut Kit<'_>) {
    let (left, right) = (HOUSE[0] - 0.1, HOUSE[2] + 0.05);
    kit.block(vec3(left, 0.0, TERRACE), vec3(right, FLOOR, HOUSE[1]), Paint::new(look::CONCRETE, [138, 104, 88]).aged(0.6));
    let (high, low) = (2.70, 2.36);
    kit.sheet([vec3(left - 0.1, high, HOUSE[1] - 0.02), vec3(right + 0.1, high, HOUSE[1] - 0.02)], [vec3(left - 0.1, low, AWNING), vec3(right + 0.1, low, AWNING)], IRON, IRON.shaded(0.6));
    let post = TERRACE + 0.12;
    for x in [left + 0.12, 0.95, right - 0.12] {
        kit.post(vec3(x, FLOOR, post), vec3(0.09, low - FLOOR, 0.09), GREEN);
    }
    if !kit.sees(0.2) {
        return;
    }
    kit.block_shaded(vec3(left, low - 0.06, post - 0.04), vec3(right, low + 0.03, post + 0.04), GREEN, [0.5, 0.5], true);
    name(kit);
    let mut kit = kit.little();
    banner(&mut kit);
}

/// The board with her name, on the edge of the iron.
fn name(kit: &mut Kit<'_>) {
    let (left, right, low, high) = (-3.0, 2.9, 2.44, 3.20);
    let z = AWNING - 0.05;
    let board = Paint::new(look::PAINT, [232, 224, 200]).with([60, 0, 0]).aged(0.45);
    kit.block_shaded(vec3(left, low, z), vec3(right, high, z + 0.03), board, [0.9, 1.0], true);
    for (a, b) in [(vec3(left, low, z), vec3(right, low, z)), (vec3(left, high, z), vec3(right, high, z)), (vec3(left, low, z), vec3(left, high, z)), (vec3(right, low, z), vec3(right, high, z))] {
        kit.beam(a, b, 0.045, 0.045, GREEN);
    }
    for x in [left + 0.6, right - 0.6] {
        kit.beam(vec3(x, high - 0.05, z + 0.05), vec3(x, 2.52, z + 1.25), 0.03, 0.03, GREEN);
    }
    let mut kit = kit.little();
    let middle = 0.5 * (left + right);
    let mut line = |hand: Hand, text: &str, size: [f32; 2], x: f32, y: f32, paint: Paint| {
        kit.centred(hand, text, size, &|it| vec3(x + it.x, y + it.y, z - 0.003), Vec3::NEG_Z, paint);
    };
    line(Hand::Brush, "WARUNG KOMANG", [0.54, 4.9], middle, 2.77, RED);
    line(Hand::Brush, "nasi campur  -  soto ayam  -  ikan bakar  -  kopi", [0.20, 4.9], middle, 2.53, GREEN);
}

/// Printed cloth below the counter, as every eating house has it, and a small board: rooms.
fn banner(kit: &mut Kit<'_>) {
    let (left, right, low, high) = (1.10, 4.42, 0.30, 0.90);
    let z = HOUSE[1] - 0.012;
    let cloth = Paint::new(look::PAINT, [238, 190, 52]).with([110, 0, 0]).aged(0.3);
    kit.face([vec3(left, low, z), vec3(right, low, z), vec3(right, high, z), vec3(left, high, z)], Vec3::NEG_Z, 0.6, cloth);
    kit.face([vec3(left, low, z - 0.001), vec3(right, low, z - 0.001), vec3(right, low + 0.10, z - 0.001), vec3(left, low + 0.10, z - 0.001)], Vec3::NEG_Z, 0.6, RED);
    if !kit.sees(0.05) {
        return;
    }
    let mut line = |hand: Hand, text: &str, size: [f32; 2], [x, y]: [f32; 2], paint: Paint| {
        kit.centred(hand, text, size, &|it| vec3(x + it.x, y + it.y, z - 0.003), Vec3::NEG_Z, paint);
    };
    line(Hand::Heavy, "MASAKAN RUMAH", [0.27, 3.0], [2.76, 0.62], RED);
    line(Hand::Heavy, "Nasi campur 15K  Soto 12K  Es teh 4K", [0.15, 3.1], [2.76, 0.46], BLACK);
    line(Hand::Heavy, "Buka jam 6 pagi", [0.085, 3.0], [2.76, 0.322], WHITE);
    // Beside the open front, where one passes on the way to the yard.
    let x = HOUSE[0] + 0.15;
    let board = z - 0.012;
    kit.block(vec3(x - 0.13, 1.35, board), vec3(x + 0.13, 1.85, z), WHITE);
    for (text, size, y) in [("TERIMA", 0.062, 1.76), ("KOS", 0.105, 1.66), ("kamar kosong", 0.036, 1.58), ("tanya di dalam", 0.036, 1.52)] {
        kit.centred(Hand::Marker, text, [size, 0.23], &|it| vec3(x + it.x, y + it.y, board - 0.002), Vec3::NEG_Z, BLACK);
    }
}

#[cfg(test)]
mod tests;
