//! Arigon, the calm one, for those who travel: a tall slab of concrete with its name on the left, and to the right of
//! it glass below a deep roof of wood. Inside there is a tent, and everything is made of oak, concrete and black steel.

use super::*;
use crate::masks::{disc, ribbon};

const ROOM: Room = Room { half: 5.0, deep: 8.6, high: 3.0 };
const HALF: f32 = ROOM.half + THICK;
pub(super) const DEEP: f32 = ROOM.deep + THICK;
const ROOF: f32 = 3.3;
/// The slab: its left and its right side, and how high it is.
const SLAB: [f32; 2] = [-5.45, -2.5];
const TALL: f32 = 5.1;
/// How far the wooden roof reaches over the deck, and its right end.
const OVER: f32 = 1.95;
const END: f32 = 5.5;
/// The middle of the door, half of it, and its height.
const DOOR: [f32; 3] = [0.25, 0.95, 2.45];
/// Where the glass ends on the right, and a wall behind slats begins.
const SLATS: f32 = 4.0;
const COUNTER: [Vec3; 2] = [vec3(-3.75, 0.0, 1.25), vec3(-3.1, 1.02, 3.25)];
const REGISTER: Vec3 = vec3(-3.42, 1.05, 2.2);

const CONCRETE: Paint = Paint::new(look::PLASTER, [170, 167, 160]).aged(0.35);
const OAK: Paint = Paint::new(look::WOOD, [196, 154, 106]).aged(0.12);
const BOARDS: Paint = Paint::new(look::WOOD, [150, 104, 66]).aged(0.2);
const STEEL: Paint = enamel([32, 33, 34], 90);
const OLIVE: Paint = cloth([86, 94, 62]);
const ORANGE: Paint = cloth([206, 104, 42]);
const CANVAS: Paint = cloth([206, 194, 168]);

const TOPS: [Paint; 7] = [
    cloth([96, 104, 70]),
    cloth([198, 172, 130]),
    cloth([158, 80, 48]),
    cloth([62, 66, 68]),
    cloth([214, 208, 192]),
    cloth([54, 76, 62]),
    cloth([196, 146, 74]),
];
const BELOW: [Paint; 4] = [cloth([164, 138, 96]), cloth([92, 98, 68]), cloth([58, 62, 64]), cloth([122, 104, 78])];
const WARE: Ware = Ware { print: "ARIGON", board: OAK, bar: STEEL, thick: 0.016, tops: &TOPS, below: &BELOW };

pub(super) fn shop(kit: &mut Kit<'_>, plot: Plot, dice: &Dice) {
    kit.hook(vec3(HALF - 0.4, ROOF + 0.3, 0.4));
    kit.register(REGISTER, [84, 92, 62]);
    kit.customer(vec3(3.9, 0.0, 4.4), vec2(1.0, 0.0));
    kit.customer(vec3(-1.95, 0.0, 4.55), vec2(0.0, -1.0));
    clothes_of(kit, |kit| inside(kit, &mut dice.fork(2)));
    lamps(kit, [vec3(-3.9, 0.9, -1.0), vec3(2.4, 2.8, -1.2)], Lamp::WARM, [vec3(-1.9, 2.8, 2.7), vec3(2.3, 2.8, 2.7), vec3(0.2, 2.8, 7.0)]);
    green(kit, plot, &mut dice.fork(1));
    let [middle, half, lintel] = DOOR;
    kit.hang_two(Vec3::X * middle, half - 0.025, lintel, Door::new(Make::Framed, STEEL), 0.0);
    if kit.detail == Detail::Distant {
        kit.block(vec3(-HALF, -STEP - 0.3, 0.0), vec3(HALF, ROOF + 0.35, DEEP), CONCRETE);
        kit.block(vec3(SLAB[0], -STEP - 0.3, -0.35), vec3(SLAB[1], TALL, 0.05), CONCRETE.shaded(1.06));
        return kit.block(vec3(SLAB[1], ROOM.high, -OVER), vec3(END, ROOF, 0.0), BOARDS);
    }
    ROOM.stands(kit, ROOF, CONCRETE);
    kit.flat([-HALF, 0.0, HALF, DEEP], ROOF, 0.35, Paint::new(look::CONCRETE, [150, 148, 142]).aged(0.7), CONCRETE);
    kit.cooler(vec3(HALF - 1.3, ROOF, DEEP - 1.5));
    let planks = Paint::new(look::FLOOR, OAK.colour).with([floor::PLANKS, 50, 86]);
    ROOM.within(kit, planks, [CONCRETE.shaded(1.1), BOARDS, CONCRETE.shaded(1.1)], Some(BOARDS.shaded(0.7)), |kit| inside(kit, &mut dice.fork(2)));
    slab(kit);
    canopy(kit);
    front(kit);
}

/// What grows around it: in pots along its sides, in the trough at the foot of the slab, and along the edge of the roof.
fn green(kit: &mut Kit<'_>, plot: Plot, dice: &mut Dice) {
    for side in [-1.0, 1.0] {
        let x = side * 0.5 * (HALF + plot.half);
        kit.pots(vec3(x, -STEP, 0.6), vec3(x, -STEP, DEEP - 0.5), 5, dice);
    }
    for (index, plant) in ["fern", "taro", "fern", "calathea", "fern", "taro"].into_iter().enumerate() {
        let x = SLAB[0] + 0.35 + 0.42 * index as f32;
        kit.plant(plant, vec3(x, 0.40, -0.72 + dice.range(-0.12, 0.12)), dice.range(0.55, 0.75), dice.seed());
    }
    for index in 0..9 {
        let x = SLAB[1] + 0.5 + 0.86 * index as f32;
        kit.plant(["fern", "fern", "calathea"][index % 3], vec3(x, ROOF + 0.02, 0.3 - OVER), dice.range(0.5, 0.7), dice.seed());
    }
}

/// Its sign: two mountains, which are an A as well, and the sun beside them. In this frame it shows its face along -z,
/// begins at the origin in its middle, and is so high.
fn mark(kit: &mut Kit<'_>, high: f32, thick: f32, paint: Paint) {
    let line = |places: &[[f32; 2]]| -> Vec<Vec2> { places.iter().map(|it| Vec2::from(*it) * high).collect() };
    let depth = [-thick, thick];
    ribbon(kit, &line(&[[-0.78, 0.0], [-0.12, 1.0], [0.24, 0.46]]), &[0.15 * high], depth, [paint, paint]);
    ribbon(kit, &line(&[[0.02, 0.0], [0.42, 0.62], [0.82, 0.0]]), &[0.15 * high], depth, [paint, paint]);
    disc(kit, vec2(0.52, 0.96) * high, Vec2::splat(0.11 * high), depth, [paint, paint]);
}

/// The slab with the name, and a trough for plants at its foot.
fn slab(kit: &mut Kit<'_>) {
    let (low, high) = (vec3(SLAB[0], -STEP - 0.3, -0.35), vec3(SLAB[1], TALL, 0.05));
    kit.block_shaded(low, high, CONCRETE.shaded(1.06), [0.75, 1.0], false);
    kit.solid(low, high, false);
    let middle = 0.5 * (SLAB[0] + SLAB[1]);
    mark(&mut kit.at(vec3(middle, 2.72, -0.352), 0.0), 1.25, 0.05, STEEL);
    kit.centred(Hand::Heavy, "ARIGON", [0.80, 2.4], &|it| vec3(middle + it.x, 1.98 + it.y, -0.356), Vec3::NEG_Z, STEEL);
    let trough = [vec3(SLAB[0], -STEP - 0.2, -1.15), vec3(SLAB[1] - 0.15, 0.42, -0.35)];
    kit.block(trough[0], trough[1], CONCRETE.shaded(0.86));
    kit.solid(trough[0], trough[1], true);
    kit.level([SLAB[0] + 0.07, -1.08, SLAB[1] - 0.22, -0.36], 0.424, 0.7, Paint::new(look::EARTH, [92, 74, 56]));
    if kit.sees(0.3) {
        kit.little().centred(Hand::Print, "TRAVEL  CLOTHES", [0.21, 2.0], &|it| vec3(middle + it.x, 1.62 + it.y, -0.356), Vec3::NEG_Z, STEEL);
    }
}

/// The wooden roof over the deck.
fn canopy(kit: &mut Kit<'_>) {
    let (low, high) = (vec3(SLAB[1], ROOM.high, -OVER), vec3(END, ROOF + 0.05, 0.02));
    kit.block_shaded(low, high, BOARDS, [0.85, 1.0], true);
    kit.solid(low, high, false);
    for x in [2.0, END - 0.12] {
        kit.solid(vec3(x - 0.05, -STEP, 0.1 - OVER), vec3(x + 0.05, ROOM.high, 0.2 - OVER), false);
        kit.little().block(vec3(x - 0.04, -STEP - 0.05, 0.11 - OVER), vec3(x + 0.04, ROOM.high, 0.19 - OVER), STEEL);
    }
    // The deck below it.
    kit.level([SLAB[1], -OVER, END, 0.0], 0.0, 0.7, BOARDS.shaded(1.12).aged(0.35));
    for (from, to) in [(vec2(SLAB[1], 0.0), vec2(SLAB[1], -OVER)), (vec2(SLAB[1], -OVER), vec2(END, -OVER)), (vec2(END, -OVER), vec2(END, 0.0))] {
        kit.upright(from, to, -STEP - 0.05, 0.0, [0.6, 0.8], BOARDS.shaded(0.8));
    }
    if !kit.sees(0.15) {
        return;
    }
    let mut kit = kit.little();
    kit.block_shaded(vec3(SLAB[1], ROOF - 0.02, -OVER - 0.02), vec3(END + 0.02, ROOF + 0.09, -OVER), STEEL, [0.9, 1.0], true);
    for beam in 0..11 {
        let x = SLAB[1] + 0.3 + 0.74 * beam as f32;
        kit.block_shaded(vec3(x - 0.035, ROOM.high - 0.12, 0.08 - OVER), vec3(x + 0.035, ROOM.high, 0.0), BOARDS.shaded(0.85), [0.6, 0.6], true);
        if beam % 2 == 1 {
            let place = vec3(x + 0.37, ROOM.high - 0.004, -0.5 * OVER);
            let rim: Vec<Vec3> = (0..12).map(|it| Vec2::from_angle(it as f32 * TAU / 12.0) * 0.06).map(|it| place + vec3(it.x, 0.0, it.y)).collect();
            kit.fan(&rim, Vec3::NEG_Y, 0.6, Paint::new(look::LAMP, [255, 214, 160]));
        }
    }
    // A bench of one beam for those who wait.
    for x in [2.55, 3.95] {
        kit.block(vec3(x - 0.05, 0.0, -0.95), vec3(x + 0.05, 0.36, -0.55), STEEL);
    }
    kit.block_shaded(vec3(2.35, 0.36, -0.98), vec3(4.15, 0.46, -0.52), OAK, [0.6, 0.8], true);
    kit.solid(vec3(2.35, 0.0, -0.98), vec3(4.15, 0.46, -0.52), true);
}

fn front(kit: &mut Kit<'_>) {
    let [middle, half, lintel] = DOOR;
    glazing(kit, [SLAB[1], middle - half], [0.0, ROOM.high], 1, STEEL);
    glazing(kit, [middle + half, SLATS], [0.0, ROOM.high], 2, STEEL);
    glazing(kit, [middle - half, middle + half], [lintel, ROOM.high], 1, STEEL);
    // Behind the slab, and behind the slats at the other end.
    for (from, to, paint) in [(0.005 - HALF, SLAB[1], CONCRETE), (SLATS, HALF - 0.005, BOARDS.shaded(0.62))] {
        kit.block_shaded(vec3(from, -STEP - 0.3, 0.0), vec3(to, ROOM.high, THICK), paint, [0.6, 0.6], false);
        kit.solid(vec3(from, -STEP - 0.3, 0.0), vec3(to, ROOM.high, THICK), false);
    }
    if kit.detail == Detail::Far {
        return;
    }
    let mut kit = kit.little();
    let count = 9;
    for slat in 0..count {
        let x = SLATS + 0.06 + (HALF - SLATS - 0.12) * slat as f32 / (count - 1) as f32;
        kit.block_shaded(vec3(x - 0.022, 0.0, -0.13), vec3(x + 0.022, ROOM.high, -0.03), OAK, [0.7, 0.6], false);
    }
}

fn inside(kit: &mut Kit<'_>, dice: &mut Dice) {
    use Hung::{Shirt, Shorts, Trousers};
    let Room { half, deep, high } = ROOM;
    // Slats below a dark ceiling, and long lamps between them.
    kit.lit_ceiling([-half, 0.0, half, deep], high, &[], STEEL.with([20, 0, 0]));
    let mut own = kit.little();
    for slat in 0..(2.0 * half / 0.3) as usize {
        let x = 0.15 + 0.3 * slat as f32 - half;
        own.block_shaded(vec3(x - 0.03, high - 0.10, THICK), vec3(x + 0.03, high - 0.01, deep), BOARDS.shaded(1.1), [0.7, 0.7], true);
    }
    for x in [-2.55, 0.15, 2.85] {
        own.block_shaded(vec3(x - 0.05, high - 0.42, 1.2), vec3(x + 0.05, high - 0.36, 7.4), STEEL, [0.7, 0.7], false);
        own.ceiling([x - 0.045, 1.22, x + 0.045, 7.38], high - 0.422, 1.0, BULB);
        for z in [1.5, 4.3, 7.1] {
            own.beam(vec3(x, high - 0.36, z), vec3(x, high - 0.1, z), 0.008, 0.008, STEEL);
        }
    }

    // Along the left wall x runs away from the street, along the right one towards it.
    let mut left = kit.at(vec3(-half, 0.0, 4.0), -FRAC_PI_2);
    rail(&mut left, 3.7, &[Shirt], &WARE, dice);
    shown(&mut left.at(Vec3::Y * 2.86, 0.0), 3.7, &WARE, dice);
    let mut right = kit.at(vec3(half, 0.0, 6.8), FRAC_PI_2);
    rail(&mut right, 3.7, &[Trousers, Shorts], &WARE, dice);
    shown(&mut right.at(Vec3::Y * 2.86, 0.0), 3.7, &WARE, dice);
    table(&mut kit.at(vec3(-1.95, 0.0, 3.55), 0.0), vec3(0.78, 0.78, 0.44), &WARE, dice);
    camp(&mut kit.at(vec3(3.45, 0.0, 1.55), 0.0));
    for (x, turn) in [(-1.95, 0.2), (-1.15, -0.1)] {
        dummy(&mut kit.at(vec3(x, 0.0, 0.72), turn), CANVAS, dice.pick(&TOPS), (dice.pick(&[Shorts, Trousers]), dice.pick(&BELOW)));
    }

    // The name in black on the wooden wall at the back, shoes to the left of it and cabins to the right.
    shelves(&mut kit.at(vec3(-half, 0.0, deep), 0.0), 3.6, &WARE, dice);
    mark(&mut kit.at(vec3(0.35, 1.72, deep - 0.02), 0.0), 0.62, 0.03, STEEL);
    kit.little().centred(Hand::Heavy, "ARIGON", [0.44, 2.0], &|it| vec3(0.35 + it.x, 1.30 + it.y, deep - 0.012), Vec3::NEG_Z, STEEL);
    for x in [2.4, 3.7] {
        cabin(&mut kit.at(vec3(x, 0.0, deep), 0.0), [1.3, 1.4], OAK, OLIVE, STEEL);
    }
    mirror(&mut kit.at(vec3(2.4 - 0.045, 0.0, deep - 0.7), FRAC_PI_2), OAK);
    counter(kit);
}

/// A tent on a low step behind the glass, with all that one takes along.
fn camp(kit: &mut Kit<'_>) {
    kit.block_shaded(vec3(-1.05, 0.0, -1.1), vec3(1.4, 0.12, 1.05), CONCRETE, [0.6, 0.9], false);
    kit.solid(vec3(-1.05, 0.0, -1.1), vec3(1.4, 1.2, 1.05), true);
    let mut own = kit.at(vec3(0.42, 0.12, 0.0), -0.12);
    let (half, top, ends) = (0.78, 1.18, [-0.92, 0.92]);
    for side in [-1.0f32, 1.0] {
        let out = vec3(side * top, half, 0.0);
        let slope = |shift: f32| {
            let shift = out.normalize() * shift;
            [vec3(side * half, 0.0, ends[0]) + shift, vec3(side * half, 0.0, ends[1]) + shift, vec3(0.0, top, ends[1]) + shift, vec3(0.0, top, ends[0]) + shift]
        };
        own.face_shaded(slope(0.0), out, [0.7, 0.7, 1.0, 1.0], ORANGE);
        own.face_shaded(slope(-0.012), -out, [0.35, 0.35, 0.5, 0.5], ORANGE.shaded(0.8));
        // Half of its front, tied to the side.
        let flap = [vec3(0.0, top, ends[0]), vec3(side * half, 0.0, ends[0]), vec3(side * 0.42, 0.0, ends[0] - 0.02)];
        own.tri(flap, Vec3::NEG_Z, 0.9, ORANGE.shaded(1.06));
        own.tri(flap.map(|it| it + Vec3::Z * 0.006), Vec3::Z, 0.4, ORANGE.shaded(0.8));
    }
    for (z, out, open) in [(ends[1], Vec3::Z, 0.8), (ends[1] - 0.01, Vec3::NEG_Z, 0.35)] {
        own.tri([vec3(-half, 0.0, z), vec3(half, 0.0, z), vec3(0.0, top, z)], out, open, ORANGE.shaded(0.9));
    }
    own.level([-half, ends[0], half, ends[1]], 0.01, 0.5, OLIVE);
    own.tube(&[vec3(0.0, top + 0.01, ends[0] - 0.08), vec3(0.0, top + 0.01, ends[1] + 0.05)], &[0.014], 6, STEEL);
    kit.prop_shaded(Prop::Rucksack, vec3(-0.72, 0.12, -0.55), 0.5, -0.9);
    kit.prop_shaded(Prop::Lantern, vec3(-0.68, 0.12, 0.05), 0.0, -0.9);
    kit.prop_shaded(Prop::Thermos, vec3(-0.45, 0.12, -0.82), 0.0, -0.9);
}

fn counter(kit: &mut Kit<'_>) {
    let [near, far] = COUNTER;
    kit.solid(near, far, true);
    kit.block_shaded(near + vec3(0.04, 0.0, 0.06), far - vec3(0.04, 0.09, 0.06), CONCRETE.shaded(0.9), [0.45, 0.8], false);
    kit.block_shaded(near.with_y(far.y - 0.09), far, OAK, [0.7, 0.9], true);
    // The wall behind whoever works there.
    let mut wall = kit.at(vec3(-ROOM.half, 0.0, 0.35), -FRAC_PI_2);
    wall.block_shaded(vec3(0.0, 0.0, -0.04), vec3(3.3, 2.6, 0.0), BOARDS, [0.6, 0.8], true);
    mark(&mut wall.at(vec3(1.85, 1.55, -0.045), 0.0), 0.7, 0.03, STEEL);
    till(kit, REGISTER, far.y);
}
