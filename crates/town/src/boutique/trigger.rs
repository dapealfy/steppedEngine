//! Trigger, the rough one: a black garage of corrugated iron whose shutter is up, and on its roof, askew, a yellow
//! container with its name. Inside there are pipes, drums, reels of cable, and paint from cans on the bricks.

use super::*;
use crate::merak::tail::ALWAYS;

const ROOM: Room = Room { half: 4.75, deep: 9.85, high: 4.1 };
const HALF: f32 = ROOM.half + THICK;
pub(super) const DEEP: f32 = ROOM.deep + THICK;
const ROOF: f32 = 4.5;
/// Half of the opening in its front and how high that is, half of the door in its middle with its posts, and the height of
/// that.
const OPEN: f32 = 3.5;
const LINTEL: f32 = 3.3;
const FREE: f32 = 1.15;
const DOOR: f32 = 2.5;
/// Half of a container, and its height. Where this one stands, and how far it is turned.
const BOX: Vec3 = vec3(3.03, 2.59, 1.22);
const STANDS: Vec3 = vec3(0.75, ROOF + 0.12, 0.55);
const TURN: f32 = -0.13;
/// The counter: where the first of its three drums stands, how far away each next one is, and its top.
const DRUM: Vec3 = vec3(-3.3, 0.0, 1.45);
const NEXT: f32 = 0.72;
const TOP: f32 = 1.02;
const REGISTER: Vec3 = vec3(-3.3, 1.05, 2.0);

const BLACK: Paint = Paint::new(look::IRON, [50, 52, 56]).aged(0.35);
const STEEL: Paint = enamel([28, 29, 31], 110);
const PIPE: Paint = enamel([152, 155, 158], 150);
const YELLOW: Paint = enamel([242, 178, 18], 70);
const DARK: Paint = enamel([18, 18, 20], 60);
const FLOOR: Paint = Paint::new(look::CONCRETE, [146, 146, 144]).aged(0.3);
const PINK: Paint = Paint::new(look::NEON, [255, 28, 120]).with([0, 60, ALWAYS]);

const TOPS: [Paint; 7] = [
    cloth([26, 27, 30]),
    cloth([236, 234, 228]),
    cloth([176, 30, 46]).with([4, 0, 0]),
    cloth([92, 94, 98]),
    cloth([240, 186, 40]),
    cloth([62, 48, 96]),
    cloth([30, 31, 34]),
];
const BELOW: [Paint; 4] = [cloth([32, 33, 36]), cloth([64, 68, 60]), cloth([52, 62, 84]), cloth([28, 29, 31])];
const WARE: Ware = Ware { print: "TRIGGER", board: STEEL, bar: PIPE, thick: 0.022, tops: &TOPS, below: &BELOW };

pub(super) fn shop(kit: &mut Kit<'_>, plot: Plot, dice: &Dice) {
    kit.hook(vec3(-HALF + 0.4, ROOF + 0.3, 0.3));
    kit.register(REGISTER, [30, 31, 34]);
    kit.customer(vec3(3.65, 0.0, 4.4), vec2(1.0, 0.0));
    kit.customer(vec3(-3.65, 0.0, 6.4), vec2(-1.0, 0.0));
    clothes_of(kit, |kit| inside(kit, &mut dice.fork(2)));
    lamps(kit, [vec3(-4.2, 2.2, -0.9), vec3(1.6, 3.0, -1.0)], vec3(1.0, 0.70, 0.55), [vec3(-1.9, 3.2, 2.7), vec3(2.3, 3.2, 2.7), vec3(0.2, 3.2, 7.6)]);
    let mut own = dice.fork(1);
    for side in [-1.0, 1.0] {
        let x = side * 0.5 * (HALF + plot.half);
        kit.pots(vec3(x, -STEP, 2.6), vec3(x, -STEP, DEEP - 0.5), 4, &mut own);
    }
    kit.hang_two(Vec3::ZERO, FREE - 0.085, DOOR, Door::new(Make::Barred, STEEL), 0.0);
    if kit.detail == Detail::Distant {
        kit.block(vec3(-HALF, -STEP - 0.3, 0.0), vec3(HALF, ROOF, DEEP), BLACK);
        return container(&mut kit.at(STANDS, TURN));
    }
    ROOM.stands(kit, ROOF, BLACK);
    kit.flat([-HALF, 0.0, HALF, DEEP], ROOF, 0.12, Paint::new(look::CONCRETE, [112, 112, 110]).aged(0.8), BLACK);
    kit.cooler(vec3(-HALF + 1.4, ROOF, DEEP - 1.6));
    doorstep(kit, HALF, 1.2, FLOOR, FLOOR.shaded(0.8));
    let brick = Paint::new(look::BRICK, [196, 190, 182]).aged(0.15);
    let (ground, panels) = (Paint::new(look::FLOOR, FLOOR.colour).with([floor::SEALED, 47, 98]), enamel([50, 52, 57], 30).with([30, room::GROOVED, 0]));
    ROOM.within(kit, ground, [panels, brick, panels], Some(STEEL), |kit| inside(kit, &mut dice.fork(2)));
    container(&mut kit.at(STANDS, TURN));
    // What it lies on: two girders across the front, and a post under each of their ends.
    for x in [-1.55, 3.05] {
        kit.block_shaded(vec3(x - 0.08, ROOF - 0.02, -1.05), vec3(x + 0.08, ROOF + 0.12, 2.2), STEEL, [0.7, 0.8], true);
        kit.block(vec3(x - 0.06, -STEP - 0.05, -1.02), vec3(x + 0.06, ROOF, -0.90), STEEL);
        kit.solid(vec3(x - 0.06, -STEP - 0.05, -1.02), vec3(x + 0.06, ROOF, -0.90), false);
    }
    front(kit);
    outside(kit, plot);
}

/// Black stripes on yellow, as where something could hit somebody: from a corner, so long and so high.
fn hazard(kit: &mut Kit<'_>, from: Vec3, long: f32, high: f32) {
    let at = |x: f32, y: f32, out: f32| from + vec3(x.clamp(0.0, long), y, out);
    kit.face([at(0.0, 0.0, 0.0), at(long, 0.0, 0.0), at(long, high, 0.0), at(0.0, high, 0.0)], Vec3::NEG_Z, 0.9, YELLOW);
    let wide = 0.75 * high;
    for stripe in 0..(long / (2.0 * wide)) as usize {
        let x = 2.0 * wide * stripe as f32;
        kit.face([at(x, 0.0, -0.003), at(x + wide, 0.0, -0.003), at(x + wide + high, high, -0.003), at(x + high, high, -0.003)], Vec3::NEG_Z, 0.9, DARK);
    }
}

/// A container on the origin of this frame, with its long side towards -z.
fn container(kit: &mut Kit<'_>) {
    let Vec3 { x: half, y: tall, z: deep } = BOX;
    kit.solid(vec3(-half, 0.0, -deep), vec3(half, tall, deep), false);
    if kit.detail < Detail::Distant {
        kit.centred(Hand::Heavy, "TRIGGER", [1.55, 5.3], &|it| vec3(it.x, 0.70 + it.y, -deep - 0.02), Vec3::NEG_Z, DARK);
    }
    if kit.detail >= Detail::Far {
        return kit.block(vec3(-half, 0.0, -deep), vec3(half, tall, deep), YELLOW);
    }
    let edge = YELLOW.shaded(0.82);
    kit.level([-half, -deep, half, deep], tall - 0.02, 1.0, YELLOW);
    kit.ceiling([-half, -deep, half, deep], 0.02, 0.4, edge);
    // Its frame.
    for (x, z) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0f32)] {
        let corner = vec3(x * (half - 0.07), 0.0, z * (deep - 0.07));
        kit.block_shaded(corner - vec3(0.08, 0.0, 0.08), corner + vec3(0.08, tall, 0.08), edge, [0.8, 1.0], true);
    }
    for y in [0.0, tall - 0.12] {
        for z in [-deep, deep - 0.1] {
            kit.block_shaded(vec3(-half, y, z), vec3(half, y + 0.12, z + 0.1), edge, [0.8, 1.0], true);
        }
        for x in [-half, half - 0.1] {
            kit.block_shaded(vec3(x, y, -deep), vec3(x + 0.1, y + 0.12, deep), edge, [0.8, 1.0], true);
        }
    }
    // Walls of sheet with ridges, which are 36 mm deep.
    for side in [-1.0f32, 1.0] {
        let mut line = vec![vec2(-half + 0.14, 0.0)];
        while line[line.len() - 1].x < half - 0.32 {
            let from = line[line.len() - 1].x;
            line.extend([(0.07, 0.0), (0.035, 0.036), (0.07, 0.036), (0.035, 0.0)].iter().scan(from, |x, (more, back)| {
                *x += more;
                Some(vec2(*x, *back))
            }));
        }
        for pair in line.windows(2) {
            let place = |it: Vec2| vec2(it.x, side * (deep - 0.012 - it.y));
            let (from, to) = if side < 0.0 { (place(pair[0]), place(pair[1])) } else { (place(pair[1]), place(pair[0])) };
            kit.upright(from, to, 0.12, tall - 0.12, [0.85, 1.0], YELLOW);
        }
    }
    kit.upright(vec2(-half + 0.02, deep), vec2(-half + 0.02, -deep), 0.1, tall - 0.1, [0.85, 1.0], YELLOW);
    kit.upright(vec2(half - 0.02, -deep), vec2(half - 0.02, deep), 0.1, tall - 0.1, [0.85, 1.0], YELLOW);
    let mut kit = kit.little();
    hazard(&mut kit, vec3(0.12 - half, 0.13, -deep - 0.006), 2.0 * half - 0.24, 0.24);
    // The bars that lock its doors.
    for z in [-0.75, -0.25, 0.25, 0.75] {
        kit.tube(&[vec3(half + 0.03, 0.12, z), vec3(half + 0.03, tall - 0.12, z)], &[0.02], 6, PIPE);
        kit.block(vec3(half, 1.0, z - 0.12), vec3(half + 0.05, 1.04, z + 0.12), PIPE);
    }
}

/// The front of iron with its opening, the shutter that is rolled up in it, and windows of many small panes beside it.
fn front(kit: &mut Kit<'_>) {
    for side in [-1.0f32, 1.0] {
        let [a, b] = [side * OPEN, side * HALF];
        let (low, high) = (vec3(a.min(b), -STEP - 0.3, -0.046), vec3(a.max(b), LINTEL, THICK));
        kit.block_shaded(low, high, BLACK, [0.7, 0.8], false);
        kit.solid(low, high, false);
        let ends = [side * FREE, side * OPEN];
        let (from, to) = (ends[0].min(ends[1]), ends[0].max(ends[1]));
        glazing(kit, [from, to], [0.0, LINTEL], 4, STEEL);
        if kit.detail < Detail::Far {
            let mut kit = kit.little();
            for y in [0.02, 0.85, 1.65, 2.45] {
                kit.block_shaded(vec3(from, y, -0.035), vec3(to, y + 0.045, 0.035), STEEL, [0.7, 0.7], true);
            }
        }
        kit.block_shaded(vec3(side * FREE - 0.08, 0.0, -0.1), vec3(side * FREE + 0.08, LINTEL, 0.1), STEEL, [0.7, 0.6], false);
    }
    kit.block_shaded(vec3(-HALF, LINTEL, -0.04), vec3(HALF, ROOF, THICK), BLACK, [0.8, 1.0], true);
    kit.solid(vec3(-HALF, LINTEL, -0.04), vec3(HALF, ROOF, THICK), false);
    glazing(kit, [0.08 - FREE, FREE - 0.08], [DOOR, LINTEL - 0.42], 4, STEEL);
    // As much of the shutter as still hangs down, and stripes above it.
    kit.block_shaded(vec3(0.08 - FREE, LINTEL - 0.42, -0.06), vec3(FREE - 0.08, LINTEL, -0.02), Paint::new(look::SHUTTER, [142, 146, 148]).aged(0.4), [0.7, 0.7], true);
    hazard(&mut kit.little(), vec3(-OPEN, LINTEL, -0.05), 2.0 * OPEN, 0.24);
}

/// What shines and lies about in front of it.
fn outside(kit: &mut Kit<'_>, plot: Plot) {
    // A flash of light, twice.
    if kit.sees(0.5) {
        for (size, z) in [(1.0, -0.09), (0.66, -0.10)] {
            let flash = [[0.16, 1.0], [-0.36, -0.10], [-0.02, -0.10], [-0.16, -1.0], [0.38, 0.20], [0.05, 0.20], [0.16, 1.0]];
            let line = flash.map(|[x, y]| vec3(-4.2 + size * x, 2.05 + 0.95 * size * y, z));
            kit.little().tube(&line, &[0.02], 6, PINK);
        }
    }
    let aside = (0.5 * (HALF + plot.half)).min(HALF + 0.9);
    kit.prop_there(Prop::Drums, vec3(aside, -STEP, 0.6), 0.3, 1.0, None);
    kit.prop_there(Prop::Tyre, vec3(-aside, -STEP, 0.5), 0.0, 1.0, None);
}

/// A drum of steel, painted, on its place.
fn drum(kit: &mut Kit<'_>, foot: Vec3, paint: Paint) {
    let sides = kit.round(24);
    let hoops = [(0.29, 0.0), (0.29, 0.28), (0.302, 0.295), (0.302, 0.315), (0.29, 0.33), (0.29, 0.60), (0.302, 0.615), (0.302, 0.635), (0.29, 0.65), (0.29, 0.94), (0.30, 0.95), (0.30, 0.97)];
    kit.lathe(foot, &hoops, sides, paint);
}

fn inside(kit: &mut Kit<'_>, dice: &mut Dice) {
    use Hung::{Shirt, Shorts, Trousers};
    let Room { half, deep, high } = ROOM;
    kit.lit_ceiling([-half, 0.0, half, deep], high, &[], enamel([40, 41, 44], 30));
    let mut own = kit.little();
    for z in [1.9, 4.6, 7.3] {
        own.block_shaded(vec3(-half, high - 0.32, z - 0.09), vec3(half, high - 0.28, z + 0.09), STEEL, [0.6, 0.6], true);
        own.block_shaded(vec3(-half, high - 0.28, z - 0.02), vec3(half, high, z + 0.02), STEEL, [0.6, 0.6], false);
    }
    // A duct for the air, and lamps in a zigzag.
    let duct: Vec<Vec3> = [0.3, 9.6].map(|z| vec3(2.75, 3.42, z)).to_vec();
    own.tube(&duct, &[0.2], 16, PIPE);
    for ring in 0..16 {
        let z = 0.5 + 0.6 * ring as f32;
        own.tube(&[vec3(2.75, 3.42, z), vec3(2.75, 3.42, z + 0.035)], &[0.212], 16, PIPE.shaded(0.85));
    }
    let zigzag: Vec<Vec3> = (0..7).map(|it| vec3(if it % 2 == 0 { -1.7 } else { 0.9 }, 3.45, 1.0 + 1.3 * it as f32)).collect();
    for pair in zigzag.windows(2) {
        own.beam(pair[0], pair[1], 0.05, 0.05, BULB);
    }

    // Along the left wall x runs away from the street, along the right one towards it.
    let mut left = kit.at(vec3(-half, 0.0, 4.3), -FRAC_PI_2);
    rail(&mut left, 4.0, &[Shirt], &WARE, dice);
    grid(&mut left, 4.0, dice);
    let mut right = kit.at(vec3(half, 0.0, 7.6), FRAC_PI_2);
    rail(&mut right, 6.2, &[Trousers, Shorts, Shirt], &WARE, dice);
    grid(&mut right, 6.2, dice);
    reel(&mut kit.at(vec3(2.25, 0.0, 2.95), 0.0), dice);
    reel(&mut kit.at(vec3(-1.75, 0.0, 4.3), 0.0), dice);
    for (x, turn) in [(-2.95, 0.3), (-2.15, 0.1), (2.15, -0.1), (2.95, -0.3)] {
        // Each on a stack of boards.
        let mut kit = kit.at(vec3(x, 0.0, 0.66), turn);
        for board in 0..5 {
            let at = 0.16 * board as f32 - 0.32;
            kit.block_shaded(vec3(-0.38, 0.09, at - 0.065), vec3(0.38, 0.115, at + 0.065), Paint::new(look::WOOD, [176, 142, 98]).aged(0.5), [0.6, 0.8], true);
        }
        for block in [-0.34, 0.0, 0.34] {
            kit.block(vec3(block - 0.04, 0.0, -0.38), vec3(block + 0.04, 0.09, 0.38), Paint::new(look::WOOD, [140, 108, 72]).aged(0.6));
        }
        dummy(&mut kit.at(Vec3::Y * 0.115, 0.0), DARK, dice.pick(&TOPS), (dice.pick(&[Shorts, Trousers]), dice.pick(&BELOW)));
    }

    // The name on the bricks, as somebody has sprayed it there, shoes to its left and cabins to its right.
    shelves(&mut kit.at(vec3(-half, 0.0, deep), 0.0), 2.9, &WARE, dice);
    kit.prop_shaded(Prop::Boombox, vec3(-half + 1.4, 2.055, deep - 0.2), 0.1, -0.9);
    let mut own = kit.little();
    let slope = Vec2::from_angle(0.07);
    for (shift, z, paint) in [(vec2(0.07, -0.06), -0.010, DARK), (Vec2::ZERO, -0.014, enamel([236, 36, 118], 40))] {
        let at = |it: Vec2| (slope.rotate(it) + vec2(0.22, 1.78) + shift).extend(deep + z);
        own.centred(Hand::Brush, "TRIGGER", [1.15, 3.9], &at, Vec3::NEG_Z, paint);
    }
    for x in [2.35, 3.55] {
        cabin(&mut kit.at(vec3(x, 0.0, deep), 0.0), [1.2, 1.5], enamel([242, 178, 18], 50), cloth([30, 31, 34]), PIPE);
    }
    mirror(&mut kit.at(vec3(2.35 - 0.045, 0.0, deep - 0.75), FRAC_PI_2), STEEL);
    counter(kit);
}

/// A grid of wire over a rail, on which tops hang that show their fronts.
fn grid(kit: &mut Kit<'_>, long: f32, dice: &mut Dice) {
    let (low, high) = (2.42, 3.62);
    let mut own = kit.little();
    if own.near() {
        for wire in 0..=(long / 0.1) as usize {
            let x = 0.1 * wire as f32;
            own.beam(vec3(x, low, -0.03), vec3(x, high, -0.03), 0.006, 0.006, PIPE);
        }
        for wire in 0..=12 {
            let y = low + 0.1 * wire as f32;
            own.beam(vec3(0.0, y, -0.034), vec3(long, y, -0.034), 0.006, 0.006, PIPE);
        }
    }
    shown(&mut own.at(vec3(0.0, high - 0.12, -0.02), 0.0), long, &WARE, dice);
}

/// A reel for cable on its side, as a table.
fn reel(kit: &mut Kit<'_>, dice: &mut Dice) {
    const PLY: Paint = Paint::new(look::WOOD, [182, 144, 96]).aged(0.45);
    kit.clothes(vec3(-0.5, 0.0, -0.5), vec3(0.5, 0.74, 0.5));
    let round = kit.round(28);
    kit.lathe(Vec3::ZERO, &[(0.60, 0.0), (0.60, 0.05), (0.22, 0.051)], round, PLY.shaded(0.9));
    kit.lathe(Vec3::ZERO, &[(0.22, 0.05), (0.22, 0.69)], round, PLY.shaded(0.8));
    kit.lathe(Vec3::ZERO, &[(0.22, 0.689), (0.60, 0.69), (0.60, 0.74), (0.0, 0.741)], round, PLY);
    let mut kit = kit.little();
    for place in 0..5 {
        let way = Vec2::from_angle(place as f32 / 5.0 * TAU + 0.3) * 0.38;
        let mut kit = kit.at(vec3(way.x, 0.742, way.y), place as f32);
        let (packs, paint) = (dice.below(2) + 1, dice.pick(&TOPS));
        folded(&mut kit, Vec3::ZERO, packs, Hung::Shirt, paint, 0.9, dice);
    }
}

/// Three drums with a plate of steel on them.
fn counter(kit: &mut Kit<'_>) {
    for (index, paint) in [YELLOW, enamel([34, 35, 38], 90), YELLOW].into_iter().enumerate() {
        drum(kit, DRUM + Vec3::Z * NEXT * index as f32, paint);
    }
    let (low, high) = (DRUM + vec3(-0.36, 0.0, -0.36), DRUM + vec3(0.36, TOP, 2.0 * NEXT + 0.36));
    kit.solid(low, high, true);
    kit.block_shaded(low.with_y(0.97), high, enamel([128, 131, 134], 150), [0.7, 0.9], true);
    till(kit, REGISTER, TOP);
}
