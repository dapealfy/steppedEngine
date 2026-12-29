//! 60second, the loud one: a black box with a red board, and a stopwatch that hangs out over the street. Inside all is
//! white, red and bright, and stands in straight lines.

use super::*;
use crate::masks::{disc, ribbon};
use crate::merak::tail::ALWAYS;

const ROOM: Room = Room { half: 4.85, deep: 9.85, high: 3.3 };
const HALF: f32 = ROOM.half + THICK;
pub(super) const DEEP: f32 = ROOM.deep + THICK;
/// How high its walls are, and the black front over the glass: from where to where, and how far it sticks out.
const ROOF: f32 = 4.3;
const FRONT: [f32; 2] = [3.3, 5.7];
const OUT: f32 = 0.6;
/// Half of the opening for the glass, and half of the door in it with its height.
const OPEN: f32 = 4.45;
const DOOR: f32 = 1.05;
const LINTEL: f32 = 2.5;
/// The counter on the left, from its lowest corner to its highest one, and the register on it.
const COUNTER: [Vec3; 2] = [vec3(-3.62, 0.0, 5.9), vec3(-2.98, 1.02, 7.9)];
const REGISTER: Vec3 = vec3(-3.3, 1.05, 6.7);

const BLACK: Paint = enamel([26, 27, 30], 120);
const RED: Paint = enamel([198, 18, 26], 100);
const WHITE: Paint = enamel([214, 212, 208], 70);
const STEEL: Paint = enamel([170, 172, 176], 170);
/// Its lines of light.
const LINE: Paint = Paint::new(look::NEON, [255, 252, 246]).with([0, 24, ALWAYS]);

const TOPS: [Paint; 7] = [
    cloth([238, 238, 236]),
    cloth([30, 31, 34]),
    cloth([196, 24, 30]),
    cloth([40, 52, 92]).with([4, 0, 0]),
    cloth([128, 130, 134]),
    cloth([28, 38, 74]),
    cloth([244, 244, 242]),
];
const BELOW: [Paint; 4] = [cloth([58, 82, 122]), cloth([32, 33, 36]), cloth([112, 138, 170]), cloth([120, 122, 126])];
const WARE: Ware = Ware { print: "60", board: WHITE, bar: STEEL, thick: 0.014, tops: &TOPS, below: &BELOW };

pub(super) fn shop(kit: &mut Kit<'_>, plot: Plot, dice: &Dice) {
    kit.hook(vec3(HALF - 0.3, 5.2, 0.35));
    kit.register(REGISTER, [186, 20, 28]);
    kit.customer(vec3(3.75, 0.0, 3.9), vec2(1.0, 0.0));
    kit.customer(vec3(-3.8, 0.0, 4.6), vec2(-1.0, 0.0));
    clothes_of(kit, |kit| inside(kit, &mut dice.fork(2)));
    lamps(kit, [-2.4, 2.4].map(|x| vec3(x, 3.1, -1.0)), Lamp::WHITE, [vec3(-1.9, 3.0, 2.7), vec3(2.3, 3.0, 2.7), vec3(0.2, 3.0, 7.6)]);
    let mut own = dice.fork(1);
    for side in [-1.0, 1.0] {
        let x = side * 0.5 * (HALF + plot.half);
        kit.pots(vec3(x, -STEP, 0.4), vec3(x, -STEP, DEEP - 0.5), 5, &mut own);
    }
    kit.hang_two(Vec3::ZERO, DOOR - 0.025, LINTEL, Door::new(Make::Bare, STEEL), 0.0);
    if kit.detail == Detail::Distant {
        kit.block(vec3(-HALF, -STEP - 0.3, 0.0), vec3(HALF, ROOF, DEEP), BLACK);
        return kit.block(vec3(-HALF, FRONT[0], -OUT), vec3(HALF, FRONT[1], 0.3), RED);
    }
    ROOM.stands(kit, ROOF, BLACK);
    kit.flat([-HALF, 0.0, HALF, DEEP], ROOF, 0.35, Paint::new(look::CONCRETE, [140, 140, 138]).aged(0.7), BLACK);
    kit.cooler(vec3(HALF - 1.3, ROOF, DEEP - 1.5));
    doorstep(kit, HALF, 1.6, Paint::new(look::CONCRETE, [150, 150, 150]).aged(0.25), Paint::new(look::CONCRETE, [96, 96, 98]));
    // Its floor mirrors the lamps, whose three rows the numbers tell it: see `ceiling_mirrored` in rooms.wgsl.
    let (stone, panels) = (Paint::new(look::FLOOR, [168, 166, 162]).aged(0.1), WHITE.with([70, room::GROOVED, 0]));
    ROOM.within(kit, stone.with([floor::GRANITE + 3, 48, 98]), [panels, RED.with([100, room::ROLLED, 0]), panels], Some(BLACK), |kit| inside(kit, &mut dice.fork(2)));
    front(kit);
    board(kit);
}

/// The black front around the glass, with a line of light along its inner edge.
fn front(kit: &mut Kit<'_>) {
    kit.block_shaded(vec3(-HALF, FRONT[0], -OUT), vec3(HALF, FRONT[1], 0.3), BLACK, [0.8, 1.0], true);
    kit.solid(vec3(-HALF, FRONT[0], -OUT), vec3(HALF, FRONT[1], 0.3), false);
    for side in [-1.0f32, 1.0] {
        let [a, b] = [side * OPEN, side * (HALF - 0.005)];
        kit.block_shaded(vec3(a.min(b), -STEP, -OUT), vec3(a.max(b), FRONT[0], THICK), BLACK, [0.7, 0.6], false);
        kit.solid(vec3(a.min(b), -STEP, -OUT), vec3(a.max(b), FRONT[0], THICK), false);
        kit.little().block(vec3(a - 0.03, 0.0, -OUT - 0.02), vec3(a + 0.03, FRONT[0], 0.02 - OUT), LINE);
    }
    kit.little().block_shaded(vec3(-OPEN, FRONT[0] - 0.03, -OUT - 0.02), vec3(OPEN, FRONT[0] + 0.03, 0.02 - OUT), LINE, [1.0, 1.0], true);
    for side in [-1.0f32, 1.0] {
        let ends = [side * DOOR, side * OPEN];
        glazing(kit, [ends[0].min(ends[1]), ends[0].max(ends[1])], [0.12, FRONT[0]], 2, BLACK);
        kit.block_shaded(vec3(ends[0].min(ends[1]), 0.0, -0.06), vec3(ends[0].max(ends[1]), 0.12, 0.06), BLACK, [0.6, 0.7], true);
    }
    glazing(kit, [-DOOR, DOOR], [LINTEL, FRONT[0]], 1, BLACK);
    if kit.detail < Detail::Far {
        kit.little().block(vec3(-0.95, 0.0, -1.15), vec3(0.95, 0.012, -0.12), cloth([40, 40, 42]).aged(0.4));
    }
}

/// The red board with the name, and the stopwatch beside it.
fn board(kit: &mut Kit<'_>) {
    kit.block_shaded(vec3(-3.3, 3.82, -OUT - 0.16), vec3(4.78, 5.24, -OUT), RED, [0.9, 1.0], true);
    kit.centred(Hand::Heavy, "60second", [1.5, 6.3], &|it| vec3(1.38 + it.x, 4.12 + it.y, -OUT - 0.166), Vec3::NEG_Z, LIT);
    stopwatch(&mut kit.at(vec3(-3.42, 4.50, -OUT - 0.18), 0.0), 1.12, LIT);
    if kit.sees(0.3) {
        kit.little().centred(Hand::Print, "NEW CLOTHES EVERY MINUTE", [0.21, 5.0], &|it| vec3(1.38 + it.x, 3.51 + it.y, -OUT - 0.006), Vec3::NEG_Z, WHITE);
    }
}

/// A stopwatch around the origin of this frame, with so large a face, which it shows along -z.
fn stopwatch(kit: &mut Kit<'_>, large: f32, face: Paint) {
    disc(kit, Vec2::ZERO, Vec2::splat(1.17 * large), [-0.15 * large, 0.3 * large], [RED, RED.shaded(0.8)]);
    disc(kit, Vec2::ZERO, Vec2::splat(large), [-0.16 * large, 0.02 * large], [face, RED]);
    let front = -0.16 * large;
    let mut kit = kit.little();
    let kit = &mut kit;
    // What starts it, on its top.
    ribbon(kit, &[vec2(0.0, 1.12 * large), vec2(0.0, 1.42 * large)], &[0.18 * large, 0.30 * large], [-0.09 * large, 0.16 * large], [BLACK, BLACK]);
    for turn in [-0.66f32, 0.66] {
        let way = Vec2::from_angle(FRAC_PI_2 + turn);
        ribbon(kit, &[way * 1.14 * large, way * 1.34 * large], &[0.2 * large], [-0.07 * large, 0.12 * large], [BLACK, BLACK]);
    }
    let every = if kit.near() { 1 } else { 5 };
    for tick in (0..60).step_by(every) {
        let way = Vec2::from_angle(tick as f32 / 60.0 * TAU);
        let (long, wide) = if tick % 5 == 0 { (0.17, 0.045) } else { (0.08, 0.018) };
        let (aside, from) = (way.perp() * wide * 0.5 * large, (0.92 - long) * large);
        let corners = [way * from - aside, way * 0.92 * large - aside, way * 0.92 * large + aside, way * from + aside];
        kit.face(corners.map(|it| it.extend(front - 0.004)), Vec3::NEG_Z, 0.95, BLACK);
    }
    kit.centred(Hand::Heavy, "60", [0.62 * large, 1.2 * large], &|it| vec3(it.x, it.y - 0.58 * large, front - 0.004), Vec3::NEG_Z, BLACK);
    // Its hand has almost come round.
    let hand = Vec2::from_angle(FRAC_PI_2 + 0.36);
    ribbon(kit, &[hand * -0.2 * large, hand * 0.82 * large], &[0.075 * large, 0.03 * large], [front - 0.022 * large, 0.012 * large], [RED, RED]);
    disc(kit, Vec2::ZERO, Vec2::splat(0.075 * large), [front - 0.03 * large, 0.02 * large], [RED, RED]);
}

fn inside(kit: &mut Kit<'_>, dice: &mut Dice) {
    use Hung::{Shirt, Shorts, Trousers};
    let Room { half, deep, high } = ROOM;
    // Lamps in a black ceiling, in the rows that the floor mirrors.
    kit.lit_ceiling([-half, 0.0, half, deep], high - 0.004, &[], BLACK.with([24, 0, 0]));
    for (column, row) in (0..3).flat_map(|it| (0..5).map(move |row| (it as f32, row as f32))) {
        let (x, z) = (2.4 * (column - 1.0), 1.2 + 1.8 * row);
        kit.ceiling([x - 0.3, z - 0.6, x + 0.3, z + 0.6], high - 0.008, 1.0, BULB);
    }
    // Along the left wall x runs away from the street, along the right one towards it.
    let mut left = kit.at(vec3(-half, 0.0, 1.35), -FRAC_PI_2);
    rail(&mut left, 3.9, &[Shirt], &WARE, dice);
    titled(&mut left, 3.9, "T-SHIRTS");
    let mut right = kit.at(vec3(half, 0.0, 6.65), FRAC_PI_2);
    rail(&mut right, 5.3, &[Trousers, Shorts, Trousers], &WARE, dice);
    titled(&mut right, 5.3, "SHORTS & JEANS");
    let mut shoes = kit.at(vec3(-half, 0.0, deep), 0.0);
    shelves(&mut shoes, 3.5, &WARE, dice);
    titled(&mut shoes, 3.5, "SHOES");

    // White blocks like stairs, with something on each.
    for side in [-1.0, 1.0] {
        let mut kit = kit.at(vec3(side * 2.35, 0.0, 2.75), 0.0);
        for (x, high) in [(-0.62, 0.62), (0.0, 0.86), (0.62, 0.44)] {
            let x = side * x;
            kit.block_shaded(vec3(x - 0.29, 0.0, -0.29), vec3(x + 0.29, high, 0.29), WHITE, [0.55, 0.95], false);
            kit.clothes(vec3(x - 0.29, 0.0, -0.29), vec3(x + 0.29, high, 0.29));
            let mut kit = kit.little();
            if high < 0.5 {
                pair(&mut kit, vec3(x, high, 0.0), 0.5, 0.92, dice);
            } else {
                let (packs, paint) = (dice.below(2) + 1, dice.pick(&TOPS));
                folded(&mut kit, vec3(x, high, 0.0), packs, Shirt, paint, 0.92, dice);
            }
        }
    }
    for (x, z) in [(2.6, 4.85), (-2.15, 4.55)] {
        rack(&mut kit.at(vec3(x, 0.0, z), FRAC_PI_2), 1.4, &[Shirt], &WARE, dice);
    }
    // Four of them stand in the window, on a white step.
    for side in [-1.0f32, 1.0] {
        let (from, to) = (side * (DOOR + 0.3), side * (OPEN - 0.05));
        kit.block_shaded(vec3(from.min(to), 0.0, 0.16), vec3(from.max(to), 0.14, 1.1), WHITE, [0.6, 0.9], false);
        kit.solid(vec3(from.min(to), 0.0, 0.16), vec3(from.max(to), 0.14, 1.1), true);
        for (x, turn) in [(2.0, 0.25), (3.45, -0.2)] {
            let below = dice.pick(&[Shorts, Trousers]);
            dummy(&mut kit.at(vec3(side * x, 0.14, 0.62), side * turn), WHITE, dice.pick(&TOPS), (below, dice.pick(&BELOW)));
        }
    }

    counter(kit);
    // The great stopwatch, and two cabins beside it.
    stopwatch(&mut kit.at(vec3(0.72, 1.62, deep - 0.16), 0.0), 1.02, WHITE);
    for x in [2.55, 3.7] {
        cabin(&mut kit.at(vec3(x, 0.0, deep), 0.0), [1.15, 1.45], WHITE, cloth([188, 20, 28]), STEEL);
    }
    mirror(&mut kit.at(vec3(2.55 - 0.045, 0.0, deep - 0.75), FRAC_PI_2), BLACK);
}

/// A red band along the wall over a rail, with what hangs there, and a line of light below it.
fn titled(kit: &mut Kit<'_>, long: f32, what: &str) {
    let mut kit = kit.little();
    kit.block_shaded(vec3(0.0, 2.66, -0.03), vec3(long, 3.18, 0.0), RED, [0.8, 0.9], true);
    kit.block_shaded(vec3(0.0, 2.62, -0.05), vec3(long, 2.66, 0.0), BULB, [1.0, 1.0], true);
    kit.centred(Hand::Heavy, what, [0.42, long - 0.4], &|it| vec3(0.5 * long + it.x, 2.78 + it.y, -0.034), Vec3::NEG_Z, WHITE);
}

fn counter(kit: &mut Kit<'_>) {
    let [near, far] = COUNTER;
    kit.solid(near, far, true);
    kit.block_shaded(near, far - Vec3::Y * 0.05, RED, [0.45, 0.8], false);
    kit.block_shaded(near.with_y(far.y - 0.05) - vec3(0.03, 0.0, 0.03), far + vec3(0.03, 0.0, 0.03), BLACK, [0.7, 0.9], true);
    let mut own = kit.little();
    own.block_shaded(vec3(far.x, 0.06, near.z), vec3(far.x + 0.02, 0.10, far.z), BULB, [1.0, 1.0], true);
    let name = |it: Vec2| vec3(far.x + 0.004, 0.42 + it.y, 0.5 * (near.z + far.z) + it.x);
    own.centred(Hand::Heavy, "60second", [0.40, 1.7], &name, Vec3::X, WHITE);
    till(kit, REGISTER, far.y);
}
