//! Nirwana Culture, the one of the island: brick and carved stone below a high roof of tiles, with a porch, guardians
//! beside the door and flags at the street. Inside one looks up into the roof, and clothes hang on bamboo.

use super::*;
use crate::beach::surfboard;
use crate::carving::Masonry;
use crate::roof::{Crown, Roof, Under};

const ROOM: Room = Room { half: 4.6, deep: 8.7, high: 3.1 };
const HALF: f32 = ROOM.half + THICK;
pub(super) const DEEP: f32 = ROOM.deep + THICK;
/// How deep its porch is, where its roof has its middle, how far that reaches from there, and how high its ridge is.
const PORCH: f32 = 1.5;
const MIDDLE: f32 = 3.9;
const EAVES: Vec2 = vec2(5.75, 5.5);
const RISE: f32 = 3.7;
/// Half of the door and its height, and the windows beside it: from where to where, and from which height to which one.
const DOOR: f32 = 1.05;
const LINTEL: f32 = 2.5;
const WINDOW: [f32; 2] = [1.95, 3.85];
const PANE: [f32; 2] = [0.72, 2.5];
const COUNTER: [Vec3; 2] = [vec3(-3.5, 0.0, 5.6), vec3(-2.85, 1.02, 7.5)];
const REGISTER: Vec3 = vec3(-3.18, 1.05, 6.4);

const BRICK: Paint = Paint::new(look::BRICK, [168, 98, 74]).aged(0.3);
const STONE: Paint = Paint::new(look::PARAS, [152, 147, 134]).aged(0.3);
const TILES: Paint = Paint::new(look::TILES, [156, 92, 66]).aged(0.35);
const TEAK: Paint = Paint::new(look::WOOD, [122, 76, 44]).aged(0.15);
const PALE: Paint = Paint::new(look::WOOD, [178, 128, 78]).aged(0.15);
const TEAL: Paint = enamel([12, 88, 92], 60);
const GOLD: Paint = enamel([224, 172, 74], 150);
const BAMBOO: Paint = Paint::new(look::BAMBOO, [196, 160, 98]).aged(0.25);
const PLASTER: Paint = Paint::new(look::PLASTER, [234, 220, 190]).aged(0.15);
const MASONRY: Masonry = Masonry { body: BRICK, trim: STONE, foot: STONE };

const TOPS: [Paint; 8] = [
    cloth([122, 66, 30]).with([3, 0, 0]),
    cloth([16, 92, 104]).with([3, 0, 0]),
    cloth([238, 232, 218]),
    cloth([28, 128, 140]),
    cloth([222, 112, 60]),
    cloth([150, 34, 42]).with([3, 0, 0]),
    cloth([232, 190, 96]),
    cloth([30, 46, 92]).with([3, 0, 0]),
];
const BELOW: [Paint; 4] = [cloth([18, 112, 124]).with([3, 0, 0]), cloth([214, 202, 178]), cloth([178, 146, 102]), cloth([34, 58, 96])];
const WARE: Ware = Ware { print: "NIRWANA", board: PALE, bar: BAMBOO, thick: 0.027, tops: &TOPS, below: &BELOW };

pub(super) fn shop(kit: &mut Kit<'_>, plot: Plot, dice: &Dice) {
    kit.hook(vec3(HALF - 0.2, 3.0, 0.2));
    kit.register(REGISTER, [14, 92, 96]);
    kit.customer(vec3(3.5, 0.0, 3.9), vec2(1.0, 0.0));
    kit.customer(vec3(-3.5, 0.0, 3.6), vec2(-1.0, 0.0));
    clothes_of(kit, |kit| inside(kit, &mut dice.fork(2)));
    lamps(kit, [-2.2, 2.2].map(|x| vec3(x, 2.85, -1.0)), Lamp::WARM, [vec3(-1.9, 2.5, 2.9), vec3(1.9, 2.5, 2.9), vec3(0.2, 2.5, 6.4)]);
    let roof = Roof {
        middle: vec2(0.0, MIDDLE),
        half: EAVES,
        eaves: 3.2,
        rise: RISE,
        cover: TILES,
        thick: 0.07,
        under: Under::Nothing,
        board: TEAK,
        ridge: TILES.shaded(0.8),
        crown: Some(Crown { paint: STONE.shaded(0.9), finial: 0.75, horns: 0.6 }),
    };
    let mut own = dice.fork(1);
    green(kit, plot, &mut own);
    // Two leaves, carved and painted, which stand half open.
    kit.hang_two(Vec3::ZERO, DOOR - 0.022, LINTEL, Door { make: Make::Carved, frame: TEAL, field: GOLD }, 0.9);
    if kit.detail == Detail::Distant {
        kit.block(vec3(-HALF, -STEP - 0.3, 0.0), vec3(HALF, 3.2, DEEP), BRICK);
        kit.hip(&Roof { crown: None, ..roof });
        return;
    }
    ROOM.stands(kit, 3.25, BRICK);
    kit.hip(&roof);
    // Boards below its edges. Over the room it is open.
    let (x, from, to) = (EAVES.x - 0.02, MIDDLE - EAVES.y + 0.02, MIDDLE + EAVES.y - 0.02);
    for strip in [[-x, from, x, 0.0], [-x, 0.0, -HALF, DEEP], [HALF, 0.0, x, DEEP], [-x, DEEP, x, to]] {
        kit.ceiling(strip, 3.18, 0.45, PALE);
    }
    // Nobody lands inside of it.
    kit.solid(vec3(-EAVES.x, 3.2, MIDDLE - EAVES.y), vec3(EAVES.x, 3.35, MIDDLE + EAVES.y), false);
    kit.solid(vec3(-0.5 * EAVES.x, 3.35, MIDDLE - 0.5 * EAVES.y), vec3(0.5 * EAVES.x, 3.2 + 0.5 * RISE, MIDDLE + 0.5 * EAVES.y), false);
    let clay = Paint::new(look::FLOOR, [138, 70, 46]).with([floor::CLAY, 46, 87]);
    ROOM.within(kit, clay, [PLASTER; 3], None, |kit| inside(kit, &mut dice.fork(2)));
    doorstep(kit, HALF, PORCH, Paint::new(look::FLOOR, [168, 92, 66]).aged(0.4), STONE);
    front(kit);
    board(kit);
    garden(kit, plot, &mut own);
}

/// Pillars and low walls of brick, the frame of the door, and the porch in front of them.
fn front(kit: &mut Kit<'_>) {
    for side in [-1.0f32, 1.0] {
        let sorted = |a: f32, b: f32| [(side * a).min(side * b), (side * a).max(side * b)];
        let mut stone = |[from, to]: [f32; 2], low: f32, high: f32, out: f32, paint: Paint| {
            kit.block_shaded(vec3(from, low, -out), vec3(to, high, THICK), paint, [0.65, 0.7], true);
        };
        stone(sorted(DOOR + 0.12, WINDOW[0]), -0.05, 3.2, 0.06, BRICK);
        stone(sorted(WINDOW[1], HALF), -0.05, 3.2, 0.06, BRICK);
        stone(sorted(WINDOW[0], WINDOW[1]), -0.05, PANE[0] - 0.08, 0.06, BRICK);
        stone(sorted(WINDOW[0] - 0.05, WINDOW[1] + 0.05), PANE[0] - 0.08, PANE[0], 0.14, STONE);
        stone(sorted(WINDOW[0], WINDOW[1]), PANE[1], 3.2, 0.06, BRICK);
        let [from, to] = sorted(DOOR + 0.12, HALF);
        kit.solid(vec3(from, -0.05, -0.1), vec3(to, 3.2, THICK), false);
        let [from, to] = sorted(WINDOW[0], WINDOW[1]);
        glazing(kit, [from, to], PANE, 3, TEAK);
        let [left, right] = sorted(DOOR + 0.12, HALF);
        if kit.sees(0.25) {
            // Carved bands at the foot and at the head of the wall.
            kit.band(vec2(left, -0.066), vec2(right, -0.066), 0.0, 0.26, 0, STONE);
            kit.band(vec2(left, -0.066), vec2(right, -0.066), 2.72, 3.02, 1, STONE);
        }
        for x in [2.3, HALF - 0.25] {
            post(kit, vec3(side * x, 0.0, 0.25 - PORCH));
        }
        // A guardian on each side of the door.
        let mut guard = kit.at(vec3(side * 1.54, 0.0, -0.42), 0.0);
        guard.guardian(1.35, &MASONRY);
        guard.solid(vec3(-0.26, 0.0, -0.26), vec3(0.26, 1.35, 0.26), true);
    }
    kit.beam(vec3(-HALF, 2.98, 0.25 - PORCH), vec3(HALF, 2.98, 0.25 - PORCH), 0.14, 0.2, TEAK);
    // The frame of the door, with gold on it.
    kit.solid(vec3(-DOOR - 0.12, LINTEL, -0.1), vec3(DOOR + 0.12, 3.2, THICK), false);
    kit.block_shaded(vec3(-DOOR - 0.12, LINTEL, -0.12), vec3(DOOR + 0.12, 3.2, THICK), TEAK, [0.6, 0.6], true);
    if kit.detail == Detail::Far {
        return;
    }
    kit.panel(vec2(-DOOR + 0.05, -0.126), vec2(DOOR - 0.05, -0.126), LINTEL + 0.08, 3.12, GOLD);
    for side in [-1.0f32, 1.0] {
        let x = side * (DOOR + 0.06);
        kit.block_shaded(vec3(x - 0.06, 0.0, -0.12), vec3(x + 0.06, LINTEL, THICK), TEAK, [0.6, 0.6], false);
    }
}

/// A carved post on a stone, with brackets below the beam.
fn post(kit: &mut Kit<'_>, foot: Vec3) {
    let tall = 2.9;
    kit.solid(foot - vec3(0.13, 0.0, 0.13), foot + vec3(0.13, tall, 0.13), false);
    kit.post(foot, vec3(0.32, 0.26, 0.32), STONE);
    kit.post(foot + Vec3::Y * 0.26, vec3(0.15, tall - 0.26, 0.15), TEAK);
    if !kit.sees(0.15) {
        return;
    }
    let mut kit = kit.little();
    for (y, wide, high) in [(0.26, 0.21, 0.07), (1.62, 0.20, 0.05), (1.67, 0.23, 0.12), (1.79, 0.20, 0.05), (tall - 0.12, 0.24, 0.12)] {
        kit.post(foot + Vec3::Y * y, vec3(wide, high, wide), if high > 0.1 { GOLD } else { TEAL });
    }
    let top = foot + Vec3::Y * (tall - 0.06);
    for way in [Vec3::X, Vec3::NEG_X] {
        kit.beam(top - Vec3::Y * 0.46, top + way * 0.5, 0.08, 0.09, TEAK);
    }
}

/// A long board of teak over the edge of the roof, with the name in gold on teal.
fn board(kit: &mut Kit<'_>) {
    let (wide, low, high, z) = (3.05, 3.28, 4.42, MIDDLE - EAVES.y - 0.12);
    kit.block_shaded(vec3(-wide, low, z), vec3(wide, high, z + 0.10), TEAK, [0.9, 1.0], true);
    kit.block_shaded(vec3(0.12 - wide, low + 0.12, z - 0.02), vec3(wide - 0.12, high - 0.12, z), TEAL, [0.9, 1.0], true);
    kit.centred(Hand::Brush, "Nirwana Culture", [1.02, 5.3], &|it| vec3(it.x, low + 0.40 + it.y, z - 0.026), Vec3::NEG_Z, GOLD);
    if !kit.sees(0.3) {
        return;
    }
    let mut kit = kit.little();
    for (from, to) in [(low + 0.03, low + 0.11), (high - 0.11, high - 0.03)] {
        kit.band(vec2(-wide, z - 0.004), vec2(wide, z - 0.004), from, to, 2, GOLD);
    }
    // What holds it, down to the beam of the porch and back to the tiles.
    for side in [-1.0f32, 1.0] {
        kit.beam(vec3(side * 2.3, 2.95, 0.25 - PORCH), vec3(side * 2.3, high - 0.1, z + 0.12), 0.09, 0.09, TEAK);
        kit.finial(vec3(side * (wide - 0.05), high, z + 0.05), 0.42, GOLD);
    }
}

/// What grows around it: in pots along its sides, and a tree if there is room for one.
fn green(kit: &mut Kit<'_>, plot: Plot, dice: &mut Dice) {
    for side in [-1.0, 1.0] {
        let x = side * 0.5 * (HALF + plot.half);
        kit.pots(vec3(x, -STEP, 0.4), vec3(x, -STEP, DEEP - 0.5), 5, dice);
    }
    if plot.front > 5.5 && plot.half > 7.0 {
        kit.plant("frangipani", vec3(1.4 - plot.half, -STEP, 2.6 - plot.front), 0.8, dice.seed());
    }
}

/// What stands around it: flags at the street, and boards for the waves.
fn garden(kit: &mut Kit<'_>, plot: Plot, dice: &mut Dice) {
    let street = 0.9 - plot.front;
    for (side, colours) in [(-1.0, [[14, 116, 122], [240, 200, 96]]), (1.0, [[224, 104, 48], [244, 236, 214]])] {
        kit.umbul(vec3(side * (plot.half - 0.55), -STEP, street), 6.4, colours, dice);
    }
    for (x, long, colour) in [(-4.12, 2.25, [232, 198, 70]), (4.12, 2.35, [28, 128, 140])] {
        surfboard(kit, vec3(x, -0.05, -0.48), 0.13, long, colour);
        kit.solid(vec3(x - 0.24, 0.0, -0.5), vec3(x + 0.24, 2.0, -0.1), true);
    }
}

/// A shade of woven bamboo with a bulb in it, that hangs so far down from there.
fn lantern(kit: &mut Kit<'_>, from: Vec3, down: f32) {
    let foot = from - Vec3::Y * (down + 0.5);
    let round = kit.round(24);
    let bell = [(0.40, 0.0), (0.41, 0.05), (0.36, 0.22), (0.22, 0.38), (0.10, 0.47), (0.04, 0.50)];
    kit.lathe(foot, &bell, round, BAMBOO.shaded(1.1));
    kit.lathe(foot, &[(0.03, 0.49), (0.20, 0.37), (0.34, 0.21), (0.39, 0.05), (0.40, 0.0)], round, BAMBOO.shaded(1.25));
    kit.tube(&[from, foot + Vec3::Y * 0.48], &[0.008], 5, TEAK);
    crate::masks::ball(&mut kit.little(), foot + Vec3::Y * 0.17, 0.075, BULB);
}

fn inside(kit: &mut Kit<'_>, dice: &mut Dice) {
    use Hung::{Shirt, Shorts, Trousers};
    let Room { half, deep, high } = ROOM;
    // Mats of bamboo up to the ridge, on rafters.
    let ends = [vec3(-0.7, 5.5, 0.5 * deep), vec3(0.7, 5.5, 0.5 * deep)];
    let corners = [vec3(-half, high, 0.0), vec3(half, high, 0.0), vec3(half, high, deep), vec3(-half, high, deep)];
    for (side, above) in [[ends[1], ends[0]], [ends[1]; 2], [ends[0], ends[1]], [ends[0]; 2]].into_iter().enumerate() {
        let (a, b) = (corners[side], corners[(side + 1) % 4]);
        let down = (0.5 * (above[0] + above[1]) - 0.5 * (a + b)).with_y(0.0) - Vec3::Y;
        kit.face_shaded([a, b, above[0], above[1]], down, [0.6, 0.6, 0.45, 0.45], BAMBOO);
        for rafter in 0..=4 {
            let share = rafter as f32 / 4.0;
            let foot = a.lerp(b, share);
            kit.little().beam(foot - Vec3::Y * 0.04, above[1].lerp(above[0], share) - Vec3::Y * 0.05, 0.08, 0.1, TEAK);
        }
    }
    kit.little().beam(ends[0] - Vec3::Y * 0.08, ends[1] - Vec3::Y * 0.08, 0.14, 0.18, TEAK);
    for z in [2.9, 5.8] {
        kit.beam(vec3(-half, high - 0.02, z), vec3(half, high - 0.02, z), 0.14, 0.2, TEAK);
        for x in [-1.9, 1.9] {
            lantern(kit, vec3(x, high - 0.1, z), 0.1);
        }
    }
    // Brick up to one's waist, and a carved band on it.
    for (from, to) in [(vec2(-half, 0.0), vec2(-half, deep)), (vec2(-half, deep), vec2(half, deep)), (vec2(half, deep), vec2(half, 0.0))] {
        let out = crate::mesh::out_of(from, to);
        kit.upright(from + out * 0.008, to + out * 0.008, 0.0, 0.86, [0.55, 0.7], BRICK);
        kit.band(from + out * 0.02, to + out * 0.02, 0.86, 1.02, 0, STONE.shaded(1.1));
    }

    // Along the left wall x runs away from the street, along the right one towards it.
    let mut left = kit.at(vec3(-half, 0.0, 1.35), -FRAC_PI_2);
    rail(&mut left, 3.7, &[Shirt], &WARE, dice);
    shown(&mut left.at(Vec3::Y * 2.92, 0.0), 3.7, &WARE, dice);
    let mut right = kit.at(vec3(half, 0.0, 6.5), FRAC_PI_2);
    rail(&mut right, 5.1, &[Shorts, Trousers, Shirt], &WARE, dice);
    shown(&mut right.at(Vec3::Y * 2.92, 0.0), 5.1, &WARE, dice);
    for side in [-1.0, 1.0] {
        table(&mut kit.at(vec3(side * 2.1, 0.0, 2.75), 0.0), vec3(0.62, 0.76, 0.42), &Ware { board: TEAK, bar: TEAK, ..WARE }, dice);
        for (x, turn) in [(2.35, 0.2), (3.4, -0.2)] {
            let below = dice.pick(&[Shorts, Shorts, Trousers]);
            dummy(&mut kit.at(vec3(side * x, 0.0, 0.62), side * turn), PALE, dice.pick(&TOPS), (below, dice.pick(&BELOW)));
        }
    }

    // Lengths of batik hang at the back, with shoes to their left and a cabin of mats to their right.
    shelves(&mut kit.at(vec3(-half, 0.0, deep), 0.0), 3.1, &WARE, dice);
    kit.tube(&[vec3(-1.35, 2.88, deep - 0.12), vec3(2.25, 2.88, deep - 0.12)], &[0.03], 8, BAMBOO);
    for (index, paint) in [TOPS[0], cloth([236, 234, 228]).with([1, 0, 0]), TOPS[1], TOPS[5]].into_iter().enumerate() {
        let from = -1.28 + 0.89 * index as f32;
        let folds = |u: f32, v: f32| vec3(from + 0.82 * u, 2.9 - 2.35 * v, deep - 0.15 - 0.02 * (u * 9.0 + index as f32).sin() * v);
        kit.surface([12, 2], vec2(0.82, 2.35), &folds, &|_| Vec3::NEG_Z, 0.8, paint);
    }
    for x in [2.45, 3.52] {
        cabin(&mut kit.at(vec3(x, 0.0, deep), 0.0), [1.07, 1.4], BAMBOO, cloth([14, 98, 104]).with([2, 0, 0]), BAMBOO);
    }
    mirror(&mut kit.at(vec3(2.45 - 0.045, 0.0, deep - 0.7), FRAC_PI_2), GOLD);
    counter(kit);
}

/// Carved all around, with a plate of stone on it.
fn counter(kit: &mut Kit<'_>) {
    let [near, far] = COUNTER;
    kit.solid(near, far, true);
    kit.block_shaded(near + vec3(0.04, 0.0, 0.04), far - vec3(0.04, 0.07, 0.04), TEAK, [0.45, 0.8], false);
    kit.block_shaded(near.with_y(far.y - 0.07), far, STONE.shaded(1.15), [0.7, 0.9], true);
    let count = 3;
    for field in 0..count {
        let long = (far.z - near.z - 0.16) / count as f32;
        let from = near.z + 0.08 + long * field as f32;
        kit.panel(vec2(far.x - 0.036, from + 0.04), vec2(far.x - 0.036, from + long - 0.04), 0.12, 0.86, GOLD);
    }
    kit.panel(vec2(near.x + 0.08, near.z + 0.036), vec2(far.x - 0.08, near.z + 0.036), 0.12, 0.86, GOLD);
    till(kit, REGISTER, far.y);
}
