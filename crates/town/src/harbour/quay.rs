//! The quay with its crane, the yard for trucks beside it, and the beach where the boats lie.

use std::f32::consts::{FRAC_PI_2, PI};

use glam::{Vec2, Vec3, vec2, vec3};
use studio_core::Lamp;
use studio_core::harbour::{BEACH, BED, CORNER, EAST, EDGE, KERB, PIER, PIER_HALF, QUAY, RAMP, SLOPE, TERRACES, WEST, east_wall, ground, west_wall};

use super::{market, signs};
use super::things::{BLUE_ROPE, ROPE};
use super::traces::{bays, cast_anew, wear};
use super::{CONCRETE, DAMP, GREY_STEEL, SLABS, SOIL, STONE, TAR, TIMBER, stall};
use crate::dice::Dice;
use crate::mesh::{Kit, Paint, look};
use crate::props::Prop;
use crate::roof::{Roof, Under};

/// Where people stand about by day, on which floor, and which way they look: to the right and
/// towards the sea. They wait for a boat or for noodles, or buy fish.
const PEOPLE: [(f32, f32, f32, [f32; 2]); 10] = [
    (-7.0, QUAY, 96.2, [-1.0, 0.1]),
    (-7.3, QUAY, 97.6, [-0.8, -0.6]),
    (-12.6, HALL, 97.4, [0.5, 0.9]),
    (-17.0, HALL, 94.4, [1.0, 0.2]),
    (11.3, QUAY, 100.7, [1.0, 0.0]),
    (23.4, SHED, 88.6, [0.1, 1.0]),
    (24.3, SHED, 91.4, [-0.1, -1.0]),
    (-25.2, QUAY, 116.3, [0.2, 1.0]),
    (4.6, QUAY, 110.6, [0.6, 0.8]),
    (15.4, QUAY, 56.4, [1.0, -0.2]),
];
/// The slabs of the quay without their joints.
const PLAIN: Paint = SLABS.with([0, 0, 0]);
const HALL: f32 = super::hall::FLOOR;
/// The floor below the roof where fish is sold.
pub(super) const SHED: f32 = QUAY + 0.1;
/// The bed of earth in front of the wall in the east: from where to where, and where its own low
/// wall stands.
const BANK: [f32; 2] = [49.8, 83.5];
const BANK_WALL: f32 = 28.2;

/// The part of the quay around the hall, and the wall behind it.
pub(super) fn west_yard(kit: &mut Kit<'_>) {
    let mut dice = Dice::new(131);
    let right = RAMP[0] - KERB;
    kit.level([WEST, TERRACES[1], right, 84.0], QUAY, 0.95, SLABS);
    kit.level([WEST, 84.0, right, EDGE - 5.0], QUAY, 0.95, SLABS);
    // The wall in the west gets lower towards the sea.
    let stops = [TERRACES[1], 78.0, 93.0, 104.0, EDGE];
    for pair in stops.windows(2) {
        let heads = [west_wall(pair[0] + 0.01), west_wall(pair[1] - 0.01)];
        kit.revetment(vec2(WEST, pair[0]), vec2(WEST, pair[1]), [QUAY - 0.4; 2], heads);
        let places = [vec3(WEST - BED, heads[0] - 0.04, pair[0]), vec3(WEST, heads[0] - 0.04, pair[0]), vec3(WEST, heads[1] - 0.04, pair[1]), vec3(WEST - BED, heads[1] - 0.04, pair[1])];
        kit.face(places, Vec3::Y, 0.9, SOIL);
    }
    kit.revetment(vec2(WEST - BED, EDGE), vec2(WEST - BED, 92.0), [-1.7; 2], [west_wall(EDGE), west_wall(92.0)]);
    kit.revetment(vec2(WEST, EDGE), vec2(WEST - BED, EDGE), [-1.7; 2], [west_wall(EDGE); 2]);
    for one in 0..14 {
        let z = 65.5 + 3.6 * one as f32 + dice.range(-1.0, 1.0);
        let place = vec3(WEST - dice.range(0.6, BED - 0.4), west_wall(z) - 0.08, z);
        kit.plant(dice.pick(&["shrub", "fern", "taro", "shrub"]), place, dice.range(0.8, 1.3), dice.seed());
    }
    kit.plant("coconut_palm", vec3(WEST - 1.4, west_wall(110.0) - 0.05, 110.0), 1.05, dice.seed());
    kit.plant("coconut_palm", vec3(WEST - 1.2, west_wall(83.0) - 0.05, 83.0), 0.9, dice.seed());

    kit.prop(Prop::Bench, vec3(super::BENCH.x, QUAY, super::BENCH.y), super::BENCH_HEADING);
    kit.prop(Prop::Bench, vec3(-24.5, QUAY, 110.6), 0.12);
    // Something to eat before one sails.
    stall(kit, vec3(-21.5, QUAY, 78.6), vec2(6.4, 6.6), 58);
    for (x, z, turn) in [(-8.4, 83.5, FRAC_PI_2), (-9.0, 101.5, PI), (-29.5, 104.5, 0.6), (-28.0, 72.5, -0.8)] {
        kit.street_lamp(vec3(x, QUAY, z), turn);
    }
    for (x, z, wide, deep, tar) in [(-18.0, 71.0, 3.6, 2.4, true), (-7.4, 92.0, 2.2, 3.4, true), (-12.0, 106.0, 4.4, 1.8, false), (-26.0, 107.0, 2.6, 2.0, true)] {
        kit.patch(vec3(x, QUAY, z), vec2(wide, deep), if tar { TAR } else { CONCRETE.shaded(0.9) }, &dice);
    }
    for (x, z, wide, deep) in [(-9.6, 88.4, 1.9, 1.2), (-22.0, 103.4, 2.6, 1.5), (-13.0, 73.0, 1.6, 2.2), (-6.4, 104.6, 1.3, 0.9)] {
        kit.puddle(vec3(x, QUAY, z), vec2(wide, deep), &dice);
    }
    kit.fish(vec3(-29.9, QUAY, 84.7), 0.1, &dice);
    kit.plant("round_tree", vec3(-28.4, QUAY - 0.05, 68.6), 0.75, dice.seed());
    kerb(kit, [-29.7, 67.3, -27.1, 69.9]);
    // Somebody sells noodles beside the hall, and there are chairs for whoever eats there.
    kit.prop(Prop::FoodCart, vec3(-8.5, QUAY, 96.6), FRAC_PI_2);
    kit.register(vec3(-9.0, QUAY + 1.05, 96.6), [214, 206, 188]);
    for (x, floor, z, way) in PEOPLE {
        kit.customer(vec3(x, floor, z), Vec2::from(way));
    }
    for (x, z, turn) in [(-7.7, 98.4, -1.2), (-8.6, 99.0, -2.6), (-9.5, 98.6, 2.5)] {
        kit.extra(Prop::PlasticChair, vec3(x, QUAY, z), turn);
    }
    for (prop, x, z, turn) in [
        (Prop::ChairStack, -9.7, 94.5, -0.3),
        (Prop::GasBottles, -8.5, 94.3, 0.05),
        (Prop::WaterGallons, -9.75, 91.0, -FRAC_PI_2),
        (Prop::LitterBin, -9.8, 88.9, FRAC_PI_2),
        (Prop::WheelieBin, -31.6, 86.0, FRAC_PI_2 + 0.1),
        (Prop::WheelieBin, -31.7, 85.2, FRAC_PI_2 - 0.15),
    ] {
        kit.extra(prop, vec3(x, QUAY, z), turn);
    }
    wear(
        kit,
        QUAY,
        &[
            [WEST + 0.12, 66.6, WEST + 0.12, 116.5],
            [-30.0, 64.15, -3.2, 64.15],
            [-31.9, 86.15, -10.2, 86.15],
            [-31.9, 99.85, -10.2, 99.85],
            [-27.5, 100.4, -27.5, 117.0],
            [-33.0, 104.5, -19.0, 104.5],
            [-22.0, 66.0, -22.0, 71.0],
            [-31.0, 117.5, -11.0, 117.5],
            [-16.5, 112.6, -16.5, 117.4],
        ],
        &[
            [-16.5, 106.0, -11.4, 109.3],
            [-20.8, 104.8, -17.0, 109.8],
            [-14.6, 110.2, -11.2, 114.6],
            [-19.4, 110.3, -21.8, 115.2],
            [-9.0, 101.2, -5.8, 104.2],
            [-12.6, 88.2, -7.8, 91.0],
            [-26.0, 100.8, -23.0, 104.0],
            [-14.0, 66.6, -11.2, 71.2],
        ],
        &mut dice,
    );
    cast_anew(kit, &[(-3, 19, 1.07), (-5, 19, 0.91), (-2, 16, 0.94), (-3, 12, 1.06), (-2, 20, 0.92), (-5, 12, 0.93)]);
    kit.tracks(&[vec2(1.0, 78.0), vec2(-0.6, 84.0), vec2(-4.4, 87.0), vec2(-6.6, 92.0), vec2(-6.4, 97.0)], 0.9);
    for (x, z, wide, deep, shade) in [(-6.6, 79.0, 1.3, 1.7, 0.78), (-7.0, 88.0, 1.1, 1.6, 0.8), (-13.2, 84.4, 2.6, 1.2, 0.84), (-20.0, 74.4, 2.4, 1.5, 0.84)] {
        kit.stain(vec3(x, QUAY, z), vec2(wide, deep), (PLAIN, shade), &dice);
    }
    kit.bunting(vec3(-9.7, QUAY + 3.5, 86.2), vec3(-18.4, QUAY + 2.6, 80.8), 0.5, &mut dice);
    kit.bunting(vec3(-24.6, QUAY + 2.6, 80.8), vec3(-28.0, QUAY + 4.6, 72.5), 0.4, &mut dice);
    for (x, z, turn) in [(-14.4, 85.0, 0.12), (-13.5, 84.9, -0.05), (-12.5, 85.05, 0.02), (-11.4, 85.1, 0.22), (-17.0, 78.2, 1.77), (-16.9, 77.2, 1.5)] {
        kit.at(vec3(x, QUAY, z), turn).bay(Vec3::ZERO);
    }
    // What the fishermen left beside the bench.
    kit.nets(vec3(-21.0, QUAY, 112.9), vec3(2.3, 0.5, 1.7), [58, 112, 120], &mut dice);
    kit.coiled(vec3(-18.9, QUAY, 113.6), 0.31, BLUE_ROPE);
    kit.drums(vec3(-10.9, QUAY, 113.3), 0.5, [[54, 88, 108], [142, 58, 40], [54, 88, 108]]);
    kit.fish(vec3(-12.8, QUAY, 114.2), 0.4, &dice);
}

/// A low border around the foot of a tree.
fn kerb(kit: &mut Kit<'_>, [x0, z0, x1, z1]: [f32; 4]) {
    kit.level([x0 + 0.1, z0 + 0.1, x1 - 0.1, z1 - 0.1], QUAY + 0.16, 0.9, Paint::new(look::EARTH, [104, 84, 64]));
    for (low, high) in [([x0, z0], [x1, z0 + 0.18]), ([x0, z1 - 0.18], [x1, z1]), ([x0, z0], [x0 + 0.18, z1]), ([x1 - 0.18, z0], [x1, z1])] {
        kit.block(vec3(low[0], QUAY - 0.1, low[1]), vec3(high[0], QUAY + 0.24, high[1]), super::WHITE);
    }
}

/// The yard in the east, where trucks wait and the fish is sorted.
pub(super) fn east_yard(kit: &mut Kit<'_>) {
    let mut dice = Dice::new(211);
    let left = RAMP[2] + KERB;
    kit.level([left, SLOPE, EAST, 68.0], QUAY, 0.95, SLABS);
    kit.level([left, 68.0, EAST, BEACH], QUAY, 0.95, SLABS);
    kit.level([left, SLOPE - 0.4, EAST + BED, SLOPE], QUAY + 0.14, 0.95, CONCRETE);
    kit.revetment(vec2(EAST, 86.0), vec2(EAST, SLOPE), [QUAY - 0.4; 2], [east_wall(80.0); 2]);
    kit.revetment(vec2(EAST, BEACH), vec2(EAST, 86.0), [QUAY - 0.6; 2], [east_wall(BEACH), east_wall(86.0)]);
    for (from, to) in [(SLOPE, 86.0), (86.0, BEACH)] {
        let heads = [east_wall(from) - 0.04, east_wall(to) - 0.04];
        let places = [vec3(EAST, heads[0], from), vec3(EAST + BED, heads[0], from), vec3(EAST + BED, heads[1], to), vec3(EAST, heads[1], to)];
        kit.face(places, Vec3::Y, 0.9, SOIL);
    }
    // One step leads down to the sand.
    kit.upright(vec2(EAST + BED, BEACH), vec2(CORNER, BEACH), QUAY - 0.9, QUAY, [0.6, 0.9], CONCRETE);
    kit.block(vec3(CORNER, QUAY - 0.8, BEACH), vec3(EAST + BED, QUAY - 0.16, BEACH + 0.45), CONCRETE.shaded(0.9));
    for one in 0..9 {
        let z = SLOPE + 4.0 + 5.6 * one as f32 + dice.range(-1.4, 1.4);
        let place = vec3(EAST + dice.range(0.6, BED - 0.4), east_wall(z) - 0.08, z);
        kit.plant(dice.pick(&["shrub", "banana", "taro", "shrub", "fern"]), place, dice.range(0.8, 1.2), dice.seed());
    }
    fish_shed(kit, &mut dice);
    bank(kit);
    for (x, z, turn) in [(8.3, 47.0, PI - 0.9), (29.7, 60.0, -FRAC_PI_2), (29.7, 80.5, -FRAC_PI_2), (14.8, 96.6, 0.7)] {
        kit.street_lamp(vec3(x, QUAY, z), turn);
    }
    for (x, z, wide, deep, tar) in [(16.0, 58.0, 5.0, 3.0, true), (24.0, 70.0, 3.0, 4.6, true), (11.0, 76.0, 2.6, 5.2, true), (20.0, 47.0, 4.4, 2.2, false)] {
        kit.patch(vec3(x, QUAY, z), vec2(wide, deep), if tar { TAR } else { CONCRETE.shaded(0.88) }, &dice);
    }
    for (x, z, wide, deep) in [(19.0, 52.0, 3.4, 2.0), (12.6, 67.4, 1.8, 2.8), (26.0, 77.0, 2.6, 1.4), (15.0, 90.4, 2.0, 1.5), (10.0, 88.0, 1.2, 0.8)] {
        kit.puddle(vec3(x, QUAY, z), vec2(wide, deep), &dice);
    }
    goods(kit, &mut dice);
    bays(kit);
    kit.at(vec3(16.0, QUAY, 81.0), 1.6).bay(Vec3::ZERO);
    cast_anew(kit, &[(2, 9, 1.06), (3, 10, 0.9), (4, 12, 1.07), (2, 14, 0.91), (3, 13, 0.95), (4, 8, 0.93), (2, 16, 1.05)]);
    kit.tracks(&[vec2(3.6, 75.0), vec2(6.0, 81.0), vec2(11.4, 81.4), vec2(15.4, 75.0), vec2(13.2, 66.0), vec2(13.0, 57.0)], 0.89);
    kit.tracks(&[vec2(14.4, 61.8), vec2(10.6, 65.4), vec2(8.6, 73.0), vec2(5.2, 84.0), vec2(3.0, 97.0)], 0.9);
    kit.tracks(&[vec2(9.8, 77.6), vec2(14.0, 73.0), vec2(20.6, 72.0), vec2(21.4, 78.6)], 0.91);
    for (x, z, wide, deep, shade) in [
        (18.0, 54.6, 2.2, 1.4, 0.74),
        (18.4, 58.3, 1.6, 1.2, 0.8),
        (18.8, 61.7, 2.0, 1.3, 0.76),
        (21.4, 79.2, 1.4, 1.8, 0.78),
        (25.6, 80.2, 1.2, 1.5, 0.8),
        (29.2, 41.9, 2.6, 2.0, 0.78),
        (15.9, 89.0, 2.4, 4.6, 0.84),
        (22.6, 83.0, 5.4, 1.8, 0.86),
    ] {
        kit.stain(vec3(x, QUAY, z), vec2(wide, deep), (PLAIN, shade), &dice);
    }
    wear(
        kit,
        QUAY,
        &[
            [EAST - 0.12, 39.0, EAST - 0.12, BANK[0] - 0.1],
            [BANK_WALL - 0.1, BANK[0], BANK_WALL - 0.1, BANK[1]],
            [left + 0.15, 39.0, left + 0.15, 73.0],
            [27.5, 38.6, 27.5, 42.8],
            [22.0, 38.4, 22.0, 52.0],
            [11.0, 38.4, 11.0, 47.0],
            [23.0, 77.0, 28.0, 77.0],
            [16.6, 83.4, 28.0, 83.4],
            [16.4, 97.7, 30.6, 97.7],
        ],
        &[[12.0, 50.0, 16.2, 53.6], [23.0, 71.8, 26.8, 76.0], [17.4, 77.6, 20.6, 81.8], [11.4, 60.4, 8.6, 65.2], [27.6, 49.9, 24.8, 53.8], [15.8, 71.8, 12.2, 76.4]],
        &mut dice,
    );
    for (x, z, turn) in [(30.0, 41.2, 0.2), (30.1, 42.6, 2.3)] {
        kit.drums(vec3(x, QUAY, z), turn, [[38, 84, 140], [150, 60, 42], [60, 104, 84]]);
    }
}

/// What waits there for its boat, and where fish dries in the sun.
fn goods(kit: &mut Kit<'_>, dice: &mut Dice) {
    let at = |x: f32, z: f32| vec3(x, QUAY, z);
    kit.container(at(25.6, 45.0), 0.03, [146, 64, 46]);
    kit.container(at(25.0, 48.2), -0.02, [46, 86, 112]);
    for (x, z, turn, layers, colour) in [(20.0, 45.6, 0.1, 6, [206, 198, 176]), (19.8, 47.2, -0.05, 5, [212, 206, 188]), (18.4, 46.2, 0.02, 3, [186, 170, 138])] {
        kit.sacks(at(x, z), turn, layers, colour, dice);
    }
    kit.covered(at(26.0, 55.4), 0.05, vec3(3.0, 1.45, 2.1), [38, 88, 148], dice);
    kit.covered(at(10.6, 96.6), 0.3, vec3(2.5, 1.2, 1.8), [186, 98, 42], dice);
    kit.timber(at(27.0, 64.6), FRAC_PI_2 + 0.02, 4.4, 5, dice);
    kit.timber(at(25.2, 65.0), FRAC_PI_2 - 0.03, 3.8, 3, dice);
    kit.bamboo(at(27.6, 72.0), FRAC_PI_2, 5.2, dice);
    for (x, z, turn) in [(13.4, 84.6, 0.05), (13.6, 86.3, -0.04), (13.2, 88.1, 0.02), (13.5, 92.6, -0.03)] {
        kit.drying(at(x, z), turn, dice);
    }
    kit.thing(Prop::Handcart, at(16.0, 94.8), 0.7, |kit| kit.cart(Vec3::ZERO, 0.0));
    // Drinks, cigarettes and credit for the telephone, for whoever has to wait.
    kit.kiosk(at(12.8, 100.6), -FRAC_PI_2 + 0.04, [62, 122, 128], dice);
    for (prop, x, z, turn) in [
        (Prop::PlasticChair, 11.0, 99.6, 1.9),
        (Prop::PlasticChair, 10.8, 101.6, 1.2),
        (Prop::IceChest, 12.6, 98.7, -FRAC_PI_2),
        (Prop::BeerCrates, 12.9, 102.1, 0.05),
    ] {
        kit.extra(prop, at(x, z), turn);
    }
}

/// Earth that is heaped up against the wall in the east, with whatever grows there. It covers the foot
/// of the street corner above, which reaches through that wall.
fn bank(kit: &mut Kit<'_>) {
    const ROWS: usize = 12;
    let [from, to] = BANK;
    let (low, inner) = (QUAY + 0.42, BANK_WALL + 0.25);
    let smooth = |t: f32| t.clamp(0.0, 1.0).powi(2) * (3.0 - 2.0 * t.clamp(0.0, 1.0));
    // A place on it: how far along, and how far from the low wall to the high one.
    let at = |z: f32, share: f32| {
        let behind = QUAY + 0.35 + 2.15 * smooth((z - from) / 14.0).min(1.0 - smooth((z - 75.0) / 8.5));
        let heap = 0.14 * (share * PI).sin() * (1.3 + (0.5 * z).sin());
        vec3(inner + (EAST - inner) * share, low + (behind - low) * share + heap, z)
    };
    let mut dice = Dice::new(223);
    for row in 0..ROWS {
        let [a, b] = [row, row + 1].map(|it| from + (to - from) * it as f32 / ROWS as f32);
        for part in 0..3 {
            let [near, far] = [part, part + 1].map(|it| it as f32 / 3.0);
            kit.face([at(a, near), at(a, far), at(b, far), at(b, near)], Vec3::Y, 0.92, SOIL);
        }
        for share in [0.1, 0.33, 0.67] {
            kit.weeds(at(a, share), at(b, share), 1.4, &mut dice);
        }
    }
    for (low, high) in [([BANK_WALL, from], [inner, to]), ([inner, from], [EAST, from + 0.25]), ([inner, to - 0.25], [EAST, to])] {
        kit.block(vec3(low[0], QUAY - 0.1, low[1]), vec3(high[0], QUAY + 0.4, high[1]), STONE);
        kit.block_shaded(vec3(low[0] - 0.04, QUAY + 0.4, low[1] - 0.04), vec3(high[0] + 0.04, QUAY + 0.5, high[1] + 0.04), CONCRETE, [0.8, 1.0], false);
    }
    for one in 0..17 {
        let z = from + 1.3 + 1.9 * one as f32 + dice.range(-0.6, 0.6);
        let place = at(z, dice.range(0.22, 0.9)) - Vec3::Y * 0.08;
        kit.plant(dice.pick(&["shrub", "taro", "fern", "shrub", "banana"]), place, dice.range(0.7, 1.15), dice.seed());
    }
    for (asset, z, share, scale) in [("frangipani", 55.6, 0.5, 0.8), ("coconut_palm", 67.4, 0.55, 1.0), ("frangipani", 77.0, 0.45, 0.7)] {
        kit.plant(asset, at(z, share) - Vec3::Y * 0.08, scale, dice.seed());
    }
}

/// Where the catch is sorted and sold: a roof of iron sheets on pipes, tables of concrete, and the
/// counter of the market in the west.
fn fish_shed(kit: &mut Kit<'_>, dice: &mut Dice) {
    const AREA: [f32; 4] = [17.6, 84.0, 30.0, 96.0];
    let [x0, z0, x1, z1] = AREA;
    let floor = SHED;
    let eaves = floor + 2.9;
    kit.block(vec3(x0 - 0.3, QUAY - 0.2, z0 - 0.3), vec3(x1 + 0.3, floor, z1 + 0.3), CONCRETE.shaded(0.92));
    for x in [x0 + 0.4, 0.5 * (x0 + x1), x1 - 0.4] {
        for z in [z0 + 0.4, 0.5 * (z0 + z1), z1 - 0.4] {
            let foot = vec3(x, floor, z);
            kit.firm_box(foot - vec3(0.1, 0.0, 0.1), foot + vec3(0.1, 2.9, 0.1), true);
            if kit.sees(1.2) {
                kit.post(foot, vec3(0.3, 0.7, 0.3), CONCRETE);
                let sides = kit.sides(8);
                kit.tube(&[foot, foot + Vec3::Y * 2.9], &[0.06], sides, GREY_STEEL);
            }
        }
    }
    let rust = Paint::new(look::IRON, [132, 112, 96]).aged(0.8);
    let wall = Paint::new(look::IRON, [112, 124, 128]).aged(0.7);
    kit.gable(
        &Roof {
            middle: 0.5 * vec2(x0 + x1, z0 + z1),
            half: 0.5 * vec2(x1 - x0, z1 - z0) + 0.7,
            eaves,
            rise: 1.5,
            cover: rust,
            thick: 0.03,
            under: Under::Rafters(TIMBER.shaded(0.8)),
            board: TIMBER,
            ridge: rust.shaded(0.85),
            crown: None,
        },
        wall,
    );
    // What is solid and what shines has to be there from afar as well.
    let tables = [87.2, 90.0, 92.8].map(|z| (vec3(x0 + 4.4, floor, z - 0.45), vec3(x1 - 2.4, floor + 0.82, z + 0.45)));
    for (low, high) in tables {
        kit.firm_box(low, high, true);
    }
    for (x, z, turn) in [(20.3, 85.3, 0.05), (22.0, 85.5, -0.1), (28.7, 88.8, FRAC_PI_2 + 0.07), (24.8, 95.0, 0.02)] {
        kit.fish(vec3(x, floor, z), turn, dice);
    }
    market::market(kit, floor);
    let lights = [20.6, 26.8].map(|x| vec3(x, eaves + 0.1, 90.0));
    for light in lights {
        kit.lamp(light - Vec3::Y * 0.15, Lamp::WHITE * 4.0, 7.0);
    }
    if !kit.sees(0.6) {
        return;
    }
    signs::name(&mut kit.at(vec3(x0 - 0.12, eaves - 0.62, 0.5 * (z0 + z1)), FRAC_PI_2), "TEMPAT PELELANGAN IKAN", [5.2, 0.5]);
    for (low, high) in tables {
        let z = 0.5 * (low.z + high.z);
        for x in [low.x + 0.3, 0.5 * (low.x + high.x), high.x - 0.3] {
            kit.block(vec3(x - 0.12, floor, z - 0.35), vec3(x + 0.12, floor + 0.72, z + 0.35), CONCRETE);
        }
        kit.block_shaded(vec3(low.x, floor + 0.72, low.z), high, Paint::new(look::FLOOR, [172, 176, 172]).aged(0.6), [0.6, 0.8], true);
    }
    for light in lights {
        kit.little().tube(&[light - Vec3::Z * 0.6, light + Vec3::Z * 0.6], &[0.02], 6, Paint::new(look::LAMP, [226, 236, 255]));
    }
}

/// Heavy stones at both corners of the quay, which keep the sea from washing the sand away there.
fn boulders(kit: &mut Kit<'_>, dice: &mut Dice) {
    for one in 0..34 {
        let place = if one < 20 {
            vec2(WEST - BED - dice.range(0.5, 3.4), dice.range(103.0, 121.5))
        } else {
            vec2(CORNER + dice.range(0.7, 3.0), dice.range(109.5, 121.0))
        };
        let scale = dice.range(0.55, 1.25) + 0.045 * (place.y - 108.0).max(0.0);
        let foot = vec3(place.x, ground(place).0 - 0.22 * scale, place.y);
        kit.plant("boulder", foot, scale, dice.seed());
        kit.firm_box(foot - vec3(0.42, 0.0, 0.42) * scale, foot + vec3(0.42, 0.7, 0.42) * scale, true);
    }
}

/// The edge of the quay towards the sea, with everything that ships need.
pub(super) fn edge(kit: &mut Kit<'_>) {
    let mut dice = Dice::new(307);
    let (left, right) = (RAMP[0] - KERB, RAMP[2] + KERB);
    kit.level([left, RAMP[3], right, EDGE - 5.0], QUAY, 0.95, SLABS);
    kit.level([right, BEACH, CORNER, EDGE - 5.0], QUAY, 0.95, SLABS);
    kit.level([WEST, EDGE - 5.0, CORNER, EDGE], QUAY, 0.95, SLABS);
    for (from, to) in [(vec2(CORNER, EDGE), vec2(WEST, EDGE)), (vec2(CORNER, BEACH), vec2(CORNER, EDGE))] {
        // It is stained as far up as the water comes, and weed grows below that.
        for (low, high, paint) in [(-1.7, 0.35, Paint::new(look::ROCK, [52, 58, 44]).aged(1.0)), (0.35, 0.95, DAMP), (0.95, QUAY, CONCRETE)] {
            kit.upright(from, to, low, high, [0.7, 0.85], paint);
        }
    }
    boulders(kit, &mut dice);
    // A raised rim keeps trucks from rolling into the sea. It is open where the pier begins.
    let yellow = Paint::new(look::PAINT, [196, 154, 44]).aged(0.7).with([30, 0, 0]);
    let black = Paint::new(look::PAINT, [40, 40, 40]).aged(0.7).with([30, 0, 0]);
    let gate = [PIER - PIER_HALF - 0.4, PIER + PIER_HALF + 0.4];
    let mut one = 0;
    for (from, to) in [(WEST, gate[0]), (gate[1], CORNER)] {
        let count = ((to - from) / 1.5).round() as usize;
        for step in 0..count {
            let x = from + (to - from) * step as f32 / count as f32;
            let wide = (to - from) / count as f32;
            kit.block(vec3(x, QUAY - 0.05, EDGE - 0.32), vec3(x + wide, QUAY + 0.2, EDGE + 0.03), if one % 2 == 0 { yellow } else { black });
            one += 1;
        }
    }
    for x in [-30.0, -23.0, -16.0, 0.0, 6.0, 13.6] {
        kit.bollard(vec3(x, QUAY, EDGE - 0.95));
    }
    for step in 0..14 {
        let x = -31.5 + 3.5 * step as f32 + dice.range(-0.4, 0.4);
        if !(gate[0] - 0.4..gate[1] + 0.4).contains(&x) {
            kit.tyre(vec3(x, dice.range(0.85, 1.2), EDGE), PI, 0.8);
        }
    }
    // Its hook hangs over the water, where a boat can lie below it.
    kit.prop(Prop::Crane, vec3(7.3, QUAY, 116.05), -0.25);
    for (x, z, turn) in [(11.9, 108.3, 0.3), (12.8, 109.6, 1.6)] {
        kit.drums(vec3(x, QUAY, z), turn, [[40, 88, 146], [142, 58, 40], [196, 150, 48]]);
    }
    for (x, z, turn) in [(2.8, 114.2, 0.15), (1.0, 113.4, 1.4)] {
        kit.fish(vec3(x, QUAY, z), turn, &dice);
    }
    for (x, z, turn, layers) in [(9.2, 106.6, 0.2, 5), (10.7, 106.2, 0.1, 4)] {
        kit.sacks(vec3(x, QUAY, z), turn, layers, [204, 196, 172], &mut dice);
    }
    kit.nets(vec3(13.2, QUAY, 104.0), vec3(3.0, 0.8, 2.4), [66, 128, 122], &mut dice);
    kit.nets(vec3(-27.4, QUAY, 114.6), vec3(2.6, 0.65, 1.8), [96, 124, 82], &mut dice);
    for (x, z, wide, paint) in [(1.4, 115.9, 0.34, ROPE), (-14.8, 116.2, 0.3, BLUE_ROPE), (10.6, 115.9, 0.38, ROPE)] {
        kit.coiled(vec3(x, QUAY, z), wide, paint);
    }
    wear(
        kit,
        QUAY,
        &[[-2.0, 117.5, 15.6, 117.5], [11.0, 99.0, 11.0, 104.0]],
        &[[2.2, 104.6, 5.6, 108.8], [-4.2, 98.4, -1.2, 103.0], [9.4, 110.2, 14.6, 112.0], [-3.8, 111.4, 0.8, 114.8], [4.8, 86.0, 1.6, 90.6]],
        &mut dice,
    );
    cast_anew(kit, &[(0, 16, 0.93), (1, 19, 1.06), (0, 20, 0.92), (1, 15, 1.05)]);
    kit.tracks(&[vec2(2.2, 74.6), vec2(2.4, 84.0), vec2(1.8, 96.0), vec2(1.6, 107.0)], 0.89);
    kit.tracks(&[vec2(1.4, 101.0), vec2(2.6, 107.4), vec2(8.0, 109.0), vec2(9.0, 103.0), vec2(6.4, 94.0), vec2(4.6, 82.0), vec2(4.4, 75.0)], 0.9);
    for (x, z, wide, deep, shade) in [(1.6, 104.4, 1.3, 1.9, 0.78), (12.2, 108.4, 2.6, 2.4, 0.78), (7.4, 111.4, 2.0, 1.4, 0.8)] {
        kit.stain(vec3(x, QUAY, z), vec2(wide, deep), (PLAIN, shade), &dice);
    }
    // Rain from the drive runs into a gutter before it reaches the quay.
    kit.grating(vec2(RAMP[0], RAMP[3] + 0.1), vec2(RAMP[2], RAMP[3] + 0.45), QUAY);
    for (x, z, wide, deep, tar) in [(1.0, 82.0, 3.2, 6.0, true), (-1.4, 97.0, 4.6, 3.0, true), (4.6, 101.0, 2.4, 2.2, false), (-20.0, 114.8, 3.0, 1.6, true)] {
        kit.patch(vec3(x, QUAY, z), vec2(wide, deep), if tar { TAR } else { CONCRETE.shaded(0.88) }, &dice);
    }
    for (x, z, wide, deep) in [(3.4, 92.0, 2.8, 1.7), (-3.2, 107.4, 2.2, 1.3), (9.4, 100.4, 1.7, 2.3), (-17.6, 115.2, 1.6, 0.9)] {
        kit.puddle(vec3(x, QUAY, z), vec2(wide, deep), &dice);
    }
    for (x, z, turn) in [(-1.8, 115.6, PI + 0.5), (14.6, 113.6, PI + 0.8), (-20.6, 116.0, PI)] {
        kit.street_lamp(vec3(x, QUAY, z), turn);
    }
}

/// The boats of the fishermen on the sand, pulled up beyond the reach of the waves.
pub(super) fn beach(kit: &mut Kit<'_>) {
    let mut dice = Dice::new(401);
    let sand = |z: f32| 1.5 - 0.093 * (z - BEACH);
    for (x, z, turn) in [(19.6, 107.6, 0.10), (24.4, 105.4, -0.06), (29.4, 106.8, 0.16), (34.4, 105.0, -0.12)] {
        // They lie on two logs, as steep as the beach.
        kit.prop(Prop::Jukung, vec3(x, sand(z) + 0.36, z), turn);
        let mut own = kit.at(vec3(x, sand(z) + 0.36, z), turn);
        for along in [-1.4, 1.4] {
            let at = vec3(0.0, -0.30, along);
            own.little().tube(&[at - Vec3::X * 0.7, at + Vec3::X * 0.7], &[0.08], 7, TIMBER);
        }
    }
    kit.nets(vec3(22.0, sand(100.8) - 0.03, 100.8), vec3(2.2, 0.5, 1.7), [70, 116, 140], &mut dice);
    kit.hung_net(vec3(17.8, sand(101.2), 101.2), 0.5, 3.6, [62, 118, 128], &mut dice);
    kit.hung_net(vec3(30.6, sand(102.6), 102.6), -0.15, 4.2, [104, 122, 84], &mut dice);
    for (asset, x, z, scale) in [("coconut_palm", 32.6, 100.4, 1.1), ("coconut_palm", 36.4, 102.6, 0.95)] {
        kit.plant(asset, vec3(x, sand(z) - 0.1, z), scale, dice.seed());
    }
    // An anchor that nobody needs any more.
    kit.extra(Prop::Anchor, vec3(27.0, sand(101.6) - 0.02, 101.6), 0.7);
}
