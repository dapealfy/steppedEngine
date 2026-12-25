//! What guests do not see: the passage along the side of the house, where its pipes run, and
//! the yard behind the kitchen, which ends at the rice.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use glam::{Vec2, Vec3, vec2, vec3};
use studio_core::Lamp;

use super::walls::{Rendered, Run};
use super::{BLACK_STONE, BRASS, CONCRETE, FLAGS, FLOOR, FOYER, FRONT, HALL, HIGH, LEFT, REAR, RENDER, RIGHT, STAINED, STEEL, WALL, WARM, YARD, tail};
use crate::Prop;
use crate::dice::Dice;
use crate::lettering::Hand;
use crate::mesh::{Kit, Paint, look};
use crate::rental::{chair, stand};

const GARDEN: Paint = Paint::new(look::PLASTER, [116, 113, 103]).aged(0.4);
/// The lower part of a wall that everybody kicks and spills on is painted darker.
const BAND: Paint = Paint::new(look::PLASTER, [84, 94, 88]).aged(0.4);
const FRAME: Paint = Paint::new(look::CONCRETE, [142, 138, 130]).aged(0.5);
const LEAD: Paint = Paint::new(look::PAINT, [196, 192, 180]).with([30, 0, 0]).aged(0.8);
const PIPE: Paint = Paint::new(look::PAINT, [92, 90, 86]).with([50, 0, 0]).aged(0.9);
const DRAIN: Paint = Paint::new(look::PAINT, [150, 146, 136]).with([40, 0, 0]).aged(0.9);
const DARK: Paint = Paint::new(look::PAINT, [24, 25, 26]).with([20, 0, 0]).aged(0.6);
const WHITE: Paint = Paint::new(look::PAINT, [232, 230, 222]).with([60, 0, 0]).aged(0.35);

/// An open gutter runs along the passage: from there to there, and so deep.
const GUTTER: [f32; 3] = [20.5, 20.8, 0.13];

/// How far to the left of the middle the door of the kitchen is, half its width, and its height.
const KITCHEN: [f32; 3] = [10.0, 0.55, 2.12];
/// The windows in the wall towards the field, as one sees them from there, and what shines
/// through them: the lamps of the kitchen, and those over the dance floor.
const WINDOWS: [(f32, [u8; 3], u8); 6] = [(-15.0, VIOLET, 4), (-10.6, TEAL, 4), (-4.5, BULB, 9), (0.4, VIOLET, 3), (14.0, BULB, 9), (17.6, BULB, 7)];
const BULB: [u8; 3] = [255, 206, 130];
const VIOLET: [u8; 3] = [150, 52, 255];
const TEAL: [u8; 3] = [20, 214, 168];
const SILL: f32 = 4.05;
/// The air conditioners there, and in the passage from the street to the yard, with their heights.
const COOLERS: [(f32, f32); 4] = [(3.0, 3.0), (4.6, 3.0), (-13.0, 3.4), (-8.2, 4.6)];
const COOLERS_ASIDE: [(f32, f32); 7] = [(18.4, 3.1), (20.0, 3.1), (21.6, 4.3), (29.2, 3.2), (31.0, 3.2), (32.8, 3.2), (34.9, 4.4)];
const DRAINS_ASIDE: [f32; 4] = [17.2, 23.6, 28.0, 37.4];
/// Where the hinge of that door is on the lot.
pub(super) const HINGE: Vec2 = vec2(-KITCHEN[0] - KITCHEN[1], REAR + 0.05);
/// The third extra number of paint on what turns with that door. See `swings` in town.wgsl.
const SWINGS: u8 = 1;
/// From there on the gravel falls towards the field, by so much for every metre, and so far. A
/// car that got into the rice comes back over it.
const FALL: [f32; 3] = [53.2, 0.16, 57.0];

/// How high the passage is so far from the street.
pub(super) fn climb(z: f32) -> f32 {
    FLOOR * ((z - 6.0) / 32.0).clamp(0.0, 1.0)
}

/// How high the gravel at the end of the yard is.
pub(super) fn gravel(z: f32) -> f32 {
    FLOOR - 0.03 - FALL[1] * (z - FALL[0]).max(0.0)
}

/// The floor of the passage, which climbs to the yard, with a gutter on its far side.
pub(super) fn path(kit: &mut Kit<'_>, half: f32) {
    let fine = kit.sees(0.3);
    let [from, to, deep] = GUTTER;
    let slime = Paint::new(look::CONCRETE, [70, 68, 54]).aged(1.0);
    for part in 0..8 {
        let (a, b) = (6.0 + 4.0 * part as f32, 10.0 + 4.0 * part as f32);
        let paint = if b < 15.0 { FLAGS } else { CONCRETE };
        let mut band = |[x0, y0]: [f32; 2], [x1, y1]: [f32; 2], out: Vec3, open: f32, paint: Paint| {
            let places = [vec3(x0, climb(a) + y0, a), vec3(x1, climb(a) + y1, a), vec3(x1, climb(b) + y1, b), vec3(x0, climb(b) + y0, b)];
            kit.face(places, out, open, paint);
        };
        if !fine {
            band([RIGHT, 0.0], [half, 0.0], Vec3::Y, 0.7, paint);
            continue;
        }
        band([RIGHT, 0.0], [from, 0.0], Vec3::Y, 0.7, paint);
        band([to, 0.0], [half, 0.0], Vec3::Y, 0.65, CONCRETE);
        band([from, 0.0], [from, -deep], Vec3::X, 0.45, slime);
        band([to, -deep], [to, 0.0], Vec3::NEG_X, 0.45, slime);
        band([from, -deep], [to, -deep], Vec3::Y, 0.4, slime.shaded(0.75));
    }
    kit.level([RIGHT, 38.0, half, REAR], FLOOR, 0.75, CONCRETE);
}

/// The way to the yard, along the plain side of the house.
pub(super) fn passage(kit: &mut Kit<'_>) {
    let end = YARD - 0.4;
    let mut wall = kit.at(vec3(WALL, 0.0, end), FRAC_PI_2);
    garden_wall(&mut wall, [0.0, end - 27.0], [FLOOR, 3.1]);
    garden_wall(&mut wall, [end - 27.0, end - 0.6], [0.2, 2.7]);
    kit.block(vec3(WALL - 0.12, -0.3, 0.1), vec3(WALL + 0.4, 3.0, 0.62), BLACK_STONE);
    plain_side(&mut kit.at(vec3(RIGHT, 0.0, 0.0), -FRAC_PI_2));
    way_out(kit);
    house_side(&mut kit.at(vec3(RIGHT, 0.0, 0.0), -FRAC_PI_2));
    if !kit.sees(0.1) {
        return;
    }
    let mut dice = Dice::new(77);
    gutter_grates(kit);
    for (x, z, long, wide) in [(18.2, 15.6, 0.62, 0.42), (19.5, 22.3, 0.45, 0.30), (17.7, 28.9, 0.85, 0.40), (19.7, 34.4, 0.6, 0.45)] {
        puddle(&mut kit.little(), vec3(x, climb(z) + 0.014, z), vec2(wide, long), z, 0.7);
    }
    // Weeds grow where wall and floor meet.
    for step in 0..46 {
        let z = 3.0 + 1.1 * step as f32 + dice.range(-0.4, 0.4);
        if dice.chance(0.62) {
            let asset = dice.pick(&["weed", "grass", "fern", "weed"]);
            let at = vec3(WALL - 0.06, climb(z) - 0.02, z);
            kit.plant(asset, at, dice.range(0.22, 0.42), dice.next() % 8);
        }
    }
    let sign = [("KHUSUS KARYAWAN", 0.066, 0.045), ("Staff only", 0.056, -0.055)];
    notice(&mut kit.at(vec3(WALL + 0.14, 1.72, 0.1), 0.0), [0.46, 0.27], &sign);
}

/// A white board with black letters whose front looks to -z. Lines are text, size and height.
fn notice(kit: &mut Kit<'_>, [wide, high]: [f32; 2], lines: &[(&str, f32, f32)]) {
    let mut kit = kit.little();
    let half = vec2(0.5 * wide, 0.5 * high);
    kit.block(vec3(-half.x, -half.y, -0.014), vec3(half.x, half.y, 0.0), WHITE);
    for &(text, size, up) in lines {
        kit.centred(Hand::Heavy, text, [size, 0.88 * wide], &|it| vec3(it.x, up - 0.35 * size + it.y, -0.0155), Vec3::NEG_Z, DARK);
    }
}

/// A wall between two places on its x whose front looks to -z, from the ground it stands on up to
/// its edge, with piers and a coping of concrete.
fn garden_wall(wall: &mut Kit<'_>, [from, to]: [f32; 2], [foot, top]: [f32; 2]) {
    let thick = 0.25;
    let piers = ((to - from) / 3.3).round().max(1.0) as usize;
    let apart = (to - from) / piers as f32;
    wall.block(vec3(from, -0.3, 0.004), vec3(to, top, thick), GARDEN);
    if !wall.sees(0.25) {
        return;
    }
    let runs: Vec<Run> = (0..2 * piers)
        .map(|it| from + apart * (0.5 * it as f32 + 0.27 + 0.1 * (it as f32 * 2.3).sin()))
        .enumerate()
        .map(|(index, x)| Run::new(vec2(x, top), 0.5 + 0.3 * (index % 3) as f32, 0.9 + 0.5 * (index % 4) as f32, 0.55 + 0.1 * (index % 4) as f32))
        .collect();
    Rendered { paint: GARDEN, foot, top, runs: &runs }.piece(wall, [from, -0.3, to, top]);
    for pier in 0..=piers {
        let x = (from + apart * pier as f32).clamp(from + 0.14, to - 0.14);
        wall.block(vec3(x - 0.14, -0.3, -0.05), vec3(x + 0.14, top, 0.0), FRAME);
    }
    wall.block(vec3(from, top, -0.08), vec3(to, top + 0.07, thick + 0.05), FRAME);
}

/// The plain dark side of the house. Its x runs from the street to the yard, and its front looks
/// into the passage.
fn plain_side(wall: &mut Kit<'_>) {
    let coolers = COOLERS_ASIDE.map(|(along, up)| Run::new(vec2(along - 0.3, up + 0.05), 0.55, up, 0.85));
    let drains = DRAINS_ASIDE.map(|along| Run::new(vec2(along, HALL), 0.5, 5.5, 0.55));
    let pipes = [19.0, 25.2, 30.6, 33.8, 36.2].map(|along| Run::new(vec2(along, 5.8), 0.9, 2.2, 0.5));
    let runs: Vec<Run> = coolers.into_iter().chain(drains).chain(pipes).collect();
    let bend = FRONT + 4.4;
    // The black edge of the roof goes on above it.
    let top = HIGH - 0.5;
    let foyer = Rendered { paint: RENDER, foot: 0.25, top, runs: &runs };
    foyer.piece(wall, [bend, -0.3, FOYER, top]);
    Rendered { top: HALL + 0.5, ..foyer }.piece(wall, [FOYER, -0.3, REAR, HALL + 0.5]);
}

/// A hood of enamelled steel with a bulb in it, on an arm that begins at a wall.
fn hooded(kit: &mut Kit<'_>, hood: Vec3, wall: Vec3) {
    if !kit.sees(0.38) {
        return;
    }
    let sides = kit.sides(18);
    kit.lathe(hood, &[(0.19, 0.0), (0.185, 0.03), (0.09, 0.12), (0.045, 0.2), (0.0, 0.21)], sides, STEEL);
    kit.lathe(hood - Vec3::Y * 0.05, &[(0.0, 0.0), (0.045, 0.02), (0.05, 0.05)], sides, WARM);
    if kit.sees(0.2) {
        let bend = vec3(hood.x, hood.y + 0.32, hood.z);
        kit.little().tube(&[hood + Vec3::Y * 0.19, bend, vec3(wall.x, bend.y, wall.z)], &[0.014], 8, STEEL);
    }
}

/// Three lamps in a row lead through the passage: a good one near the street, the one over the
/// fire door, and one on the corner of the house, which one sees from everywhere in the yard.
fn way_out(kit: &mut Kit<'_>) {
    let brass = vec3(RIGHT + 0.16, 2.75, 13.4);
    kit.shine(brass - Vec3::Y * 0.1, Lamp::WARM * 6.0, 9.0, vec3(0.45, -1.0, 0.0), 1.1);
    let corner = vec3(RIGHT + 0.34, 3.25, REAR + 0.34);
    kit.shine(corner - Vec3::Y * 0.06, Lamp::WARM * 8.0, 12.0, vec3(0.2, -1.0, 0.2), 1.2);
    hooded(kit, corner, vec3(RIGHT, 0.0, REAR));
    if kit.sees(0.3) {
        kit.tube(&[brass, brass + Vec3::Y * 0.42], &[0.06], 14, BRASS);
        kit.tube(&[brass + Vec3::Y * 0.01, brass + Vec3::Y * 0.012], &[0.055, 0.0], 14, WARM);
        kit.block(vec3(RIGHT, brass.y + 0.15, brass.z - 0.03), vec3(brass.x, brass.y + 0.21, brass.z + 0.03), BRASS);
    }
}

/// Everything that hangs on that side of the house, in the same frame.
fn house_side(wall: &mut Kit<'_>) {
    fire_door(wall);
    for (index, (along, up)) in COOLERS_ASIDE.into_iter().enumerate() {
        wall.cooler(vec3(along, up, 0.0));
        if wall.sees(0.3) {
            let end = 5.9 + 0.12 * index as f32;
            let line = [vec3(along + 0.36, up + 0.3, -0.08), vec3(along + 0.5, up + 0.45, -0.05), vec3(along + 0.5, end, -0.05)];
            wall.little().tube(&line, &[0.03], 6, LEAD);
            // The water that drips from it runs down the wall.
            let drip = [vec3(along - 0.3, up, -0.12), vec3(along - 0.31, up - 0.3, -0.04), vec3(along - 0.3, 0.35, -0.03)];
            wall.little().tube(&drip, &[0.011], 5, LEAD);
        }
    }
    if !wall.sees(0.1) {
        return;
    }
    let mut wall = wall.little();
    for along in DRAINS_ASIDE {
        wall.tube(&[vec3(along, climb(along) + 0.05, -0.1), vec3(along, HALL + 0.1, -0.1)], &[0.055], 10, DRAIN);
        for up in [1.0, 2.6, 4.2, 5.7] {
            wall.lathe(vec3(along, up, -0.1), &[(0.055, 0.0), (0.066, 0.01), (0.066, 0.05), (0.055, 0.06)], 10, DRAIN);
            wall.block(vec3(along - 0.09, up + 0.015, -0.05), vec3(along + 0.09, up + 0.045, 0.0), STEEL);
        }
    }
    for (up, radius) in [(5.9, 0.05), (6.05, 0.035), (6.22, 0.07)] {
        wall.tube(&[vec3(16.6, up, -0.12), vec3(39.8, up, -0.12)], &[radius], 10, PIPE);
    }
    for step in 0..12 {
        let along = 17.0 + 2.0 * step as f32;
        wall.beam(vec3(along, 5.82, -0.12), vec3(along, 6.32, -0.12), 0.04, 0.02, STEEL);
        wall.block(vec3(along - 0.02, 5.80, -0.2), vec3(along + 0.02, 5.83, 0.0), STEEL);
    }
    meters(&mut wall.at(vec3(19.1, 0.0, 0.0), 0.0));
    vent(&mut wall.at(vec3(30.1, 1.9, 0.0), 0.0));
    hose_box(&mut wall.at(vec3(24.35, climb(24.4) + 0.75, 0.0), 0.0));
}

/// A door that opens only from inside, with a lamp over it.
fn fire_door(wall: &mut Kit<'_>) {
    let red = Paint::new(look::PAINT, [122, 38, 30]).with([70, 0, 0]).aged(0.7);
    let frame = Paint::new(look::PAINT, [60, 58, 54]).with([40, 0, 0]);
    let (middle, floor) = (26.0, climb(26.0) + 0.02);
    wall.shine(vec3(middle, 2.95, -0.3), Lamp::WARM * 7.0, 9.0, vec3(0.0, -1.0, -0.4), 1.15);
    if !wall.sees(0.8) {
        return;
    }
    wall.block(vec3(middle - 0.6, floor - 0.2, -0.07), vec3(middle + 0.6, floor + 2.2, 0.1), frame);
    wall.block(vec3(middle - 0.54, floor, -0.1), vec3(middle + 0.54, floor + 2.12, 0.0), red);
    hooded(wall, vec3(middle, 3.02, -0.3), vec3(middle, 0.0, 0.0));
    if !wall.sees(0.1) {
        return;
    }
    let mut wall = wall.little();
    // Steel plate at the foot, hinges, and letters somebody sprayed through a stencil.
    wall.block(vec3(middle - 0.5, floor + 0.02, -0.104), vec3(middle + 0.5, floor + 0.3, -0.1), STEEL.shaded(2.0));
    for up in [0.3, 1.1, 1.85] {
        wall.tube(&[vec3(middle - 0.55, floor + up, -0.11), vec3(middle - 0.55, floor + up + 0.12, -0.11)], &[0.014], 8, STEEL);
    }
    for (text, size, up) in [("JANGAN  DIBLOKIR", 0.105, 1.52), ("KEEP CLEAR", 0.09, 1.38)] {
        wall.centred(Hand::Heavy, text, [size, 0.94], &|it| vec3(middle + it.x, floor + up + it.y, -0.1025), Vec3::NEG_Z, WHITE);
    }
}

/// Meters for the electricity in grey boxes, with their cables.
fn meters(wall: &mut Kit<'_>) {
    let grey = Paint::new(look::PAINT, [158, 160, 156]).with([70, 0, 0]).aged(0.6);
    for (x, wide, high) in [(-0.62, 0.3, 0.44), (-0.22, 0.3, 0.44), (0.32, 0.5, 0.7)] {
        wall.block_shaded(vec3(x - 0.5 * wide, 1.35, -0.17), vec3(x + 0.5 * wide, 1.35 + high, 0.0), grey, [0.8, 1.0], true);
        wall.block(vec3(x - 0.5 * wide + 0.02, 1.37, -0.174), vec3(x + 0.5 * wide - 0.02, 1.33 + high, -0.17), grey.shaded(1.08));
        wall.tube(&[vec3(x, 1.35 + high, -0.06), vec3(x, 5.86, -0.06)], &[0.014], 6, DARK);
        wall.tube(&[vec3(x, 1.35, -0.06), vec3(x, 0.12, -0.05)], &[0.012], 6, DARK);
    }
    for x in [-0.62, -0.22] {
        let glass = Paint::new(look::PAINT, [40, 46, 48]).with([235, 0, 0]).aged(0.0);
        let rim: Vec<Vec3> = (0..16).map(|it| Vec2::from_angle(it as f32 / 16.0 * TAU) * 0.075).map(|it| vec3(x + it.x, 1.62 + it.y, -0.1755)).collect();
        wall.fan(&rim, Vec3::NEG_Z, 0.9, glass);
    }
    let yellow = Paint::new(look::PAINT, [236, 190, 40]).with([60, 0, 0]);
    let places = [vec3(0.2, 1.74, -0.176), vec3(0.44, 1.74, -0.176), vec3(0.32, 1.95, -0.176)];
    wall.tri(places, Vec3::NEG_Z, 0.95, yellow);
    wall.centred(Hand::Heavy, "AWAS LISTRIK", [0.05, 0.4], &|it| vec3(0.32 + it.x, 1.62 + it.y, -0.1755), Vec3::NEG_Z, DARK);
}

/// Louvres that the air of the toilets comes out of.
fn vent(wall: &mut Kit<'_>) {
    let frame = Paint::new(look::PAINT, [120, 118, 110]).with([50, 0, 0]).aged(0.9);
    wall.block(vec3(-0.5, -0.4, -0.03), vec3(0.5, 0.4, 0.0), DARK);
    for [x0, y0, x1, y1] in [[-0.54, -0.44, 0.54, -0.38], [-0.54, 0.38, 0.54, 0.44], [-0.54, -0.38, -0.48, 0.38], [0.48, -0.38, 0.54, 0.38]] {
        wall.block(vec3(x0, y0, -0.07), vec3(x1, y1, 0.0), frame);
    }
    for slat in 0..8 {
        let y = -0.33 + 0.095 * slat as f32;
        wall.face([vec3(-0.48, y, -0.065), vec3(0.48, y, -0.065), vec3(0.48, y + 0.06, -0.032), vec3(-0.48, y + 0.06, -0.032)], vec3(0.0, 0.5, -1.0), 0.7, frame);
    }
}

fn hose_box(wall: &mut Kit<'_>) {
    let red = Paint::new(look::PAINT, [176, 30, 24]).with([130, 0, 0]).aged(0.45);
    wall.block_shaded(vec3(-0.34, 0.0, -0.2), vec3(0.34, 0.95, 0.0), red, [0.8, 1.0], true);
    wall.block(vec3(-0.30, 0.04, -0.204), vec3(0.30, 0.91, -0.2), red.shaded(1.12));
    wall.centred(Hand::Heavy, "HYDRANT", [0.12, 0.5], &|it| vec3(it.x, 0.66 + it.y, -0.2055), Vec3::NEG_Z, WHITE);
    wall.block(vec3(0.2, 0.38, -0.225), vec3(0.23, 0.52, -0.2), STEEL);
}

fn gutter_grates(kit: &mut Kit<'_>) {
    let mut kit = kit.little();
    let [from, to, _] = GUTTER;
    let iron = Paint::new(look::PAINT, [70, 62, 54]).with([60, 0, 0]).aged(0.9);
    for z in [9.0, 17.5, 26.0, 34.5] {
        for bar in 0..12 {
            let at = z - 0.44 + 0.08 * bar as f32;
            kit.block(vec3(from - 0.03, climb(at) - 0.02, at - 0.012), vec3(to + 0.03, climb(at) + 0.006, at + 0.012), iron);
        }
        for x in [from - 0.02, to + 0.02] {
            kit.beam(vec3(x, climb(z - 0.5), z - 0.5), vec3(x, climb(z + 0.5), z + 0.5), 0.03, 0.02, iron);
        }
    }
}

/// Water that stands in a hollow and mirrors whatever shines, and the damp floor around it, which
/// sees as much of the sky as the rest of the floor. `size` is how far the water reaches.
fn puddle(kit: &mut Kit<'_>, middle: Vec3, size: Vec2, own: f32, open: f32) {
    const WAVES: [(f32, f32, f32); 4] = [(3.0, 1.0, 0.22), (5.0, 2.0, 0.12), (9.0, 3.0, 0.05), (14.0, 5.0, 0.03)];
    let count = kit.round(60);
    let around = |grow: f32| {
        (0..count).map(move |it| it as f32 / count as f32 * TAU).map(move |angle| {
            let uneven: f32 = WAVES.iter().map(|(often, turn, high)| high * (often * angle + turn * own).sin()).sum();
            Vec2::from_angle(angle) * (size * (1.0 + uneven) + grow)
        })
    };
    for (grow, lift, shade) in [(0.10, -0.005, 0.80), (0.035, -0.003, 0.60)] {
        // The floor may climb, but water does not.
        let floor = |it: Vec2| vec3(it.x, climb(middle.z + it.y) - climb(middle.z) + lift, it.y);
        let damp: Vec<Vec3> = around(grow).map(|it| middle + floor(it)).collect();
        kit.fan(&damp, Vec3::Y, open, CONCRETE.shaded(shade));
    }
    let water: Vec<Vec3> = around(0.0).map(|it| middle + vec3(it.x, 0.0, it.y)).collect();
    kit.fan(&water, Vec3::Y, 0.9, Paint::new(look::WATER, [62, 60, 55]).with([1, 0, 0]));
}

/// Where the kitchen puts what it does not need any more, and where the cars of those stand
/// who do not come in by the front.
pub(super) fn yard(kit: &mut Kit<'_>, half: f32) {
    floor(kit, half);
    garden_wall(&mut kit.at(vec3(-21.2, 0.0, 0.0), -FRAC_PI_2), [REAR, YARD - 0.4], [FLOOR, 3.1]);
    kit.block(vec3(-21.45, -0.3, FRONT), vec3(-21.2, 3.1, REAR), GARDEN);
    kit.level([-21.45, FRONT, LEFT, REAR], 0.6, 0.5, CONCRETE);
    back_wall(kit);
    let mut wall = kit.at(vec3(0.0, FLOOR, REAR), PI);
    kitchen(&mut wall);
    lamp_for_smokers(&mut wall);
    on_the_wall(&mut wall);
    things(&mut kit.at(Vec3::Y * FLOOR, 0.0));
}

/// Another lamp hangs where people stand and talk when they have left by the back. It has to
/// light the wall below it as well as faces some four metres away.
fn lamp_for_smokers(wall: &mut Kit<'_>) {
    let hood = vec3(-6.3, 3.0, -0.34);
    wall.shine(hood - Vec3::Y * 0.06, Lamp::WARM * 5.5, 14.0, vec3(0.0, -1.0, -0.7), 1.45);
    hooded(wall, hood, vec3(hood.x, 0.0, 0.0));
}

/// The wall towards the field, with a hole in it for the door of the kitchen: rendered between
/// posts and a beam of concrete, and with a painted band at its foot.
fn back_wall(kit: &mut Kit<'_>) {
    let [middle, half, high] = KITCHEN;
    let (from, to, top) = (-RIGHT, -LEFT, HALL + 0.5);
    let mut wall = kit.at(Vec3::Z * REAR, PI);
    if !wall.sees(0.8) {
        wall.upright(vec2(from, 0.0), vec2(to, 0.0), -0.3, top, [0.7, 1.0], STAINED);
        return;
    }
    let sills = WINDOWS.into_iter().flat_map(|(x, ..)| {
        let sill = |aside: f32, long: f32, dark: f32| Run::new(vec2(x + aside, FLOOR + SILL), 0.55, long, dark);
        [sill(-0.62, 2.3 + 0.05 * x, 0.8), sill(0.66, 1.9 - 0.05 * x, 0.65)]
    });
    let coolers = COOLERS.map(|(x, up)| Run::new(vec2(x - 0.3, FLOOR + up + 0.05), 0.6, up, 0.9));
    let edge = [(-12.6, 1.2, 3.0), (-6.0, 0.7, 2.2), (2.3, 1.5, 3.4), (8.4, 0.6, 5.0), (12.4, 1.3, 2.6), (19.6, 0.7, 5.5)];
    let edge = edge.map(|(x, wide, long)| Run::new(vec2(x, top), wide, long, 0.75));
    let grease = Run::new(vec2(6.6, FLOOR + 3.3), 1.5, 2.9, 1.0);
    let runs: Vec<Run> = sills.chain(coolers).chain(edge).chain([grease]).collect();
    let plain = Rendered { paint: STAINED, foot: FLOOR, top, runs: &runs };
    let band = Rendered { paint: BAND, ..plain };
    let (left, right, line) = (middle - half, middle + half, FLOOR + 1.15);
    for (a, b) in [(from, left), (right, to)] {
        band.piece(&mut wall, [a, -0.3, b, line]);
        plain.piece(&mut wall, [a, line, b, top]);
    }
    band.piece(&mut wall, [left, -0.3, right, FLOOR]);
    plain.piece(&mut wall, [left, FLOOR + high, right, top]);
    for x in [-16.44, -11.95, -6.6, -2.6, 2.0, 7.7, 12.1, 15.8, 20.84] {
        wall.block(vec3(x - 0.16, -0.3, -0.018), vec3(x + 0.16, top, 0.0), FRAME);
    }
    wall.block(vec3(from, FLOOR + 3.08, -0.016), vec3(to, FLOOR + 3.4, 0.0), FRAME);
    wall.block(vec3(from - 0.05, top - 0.09, -0.08), vec3(to + 0.05, top + 0.02, 0.06), FRAME);
}

/// Slabs of concrete that end where the lorries broke them, and gravel down to the field.
fn floor(kit: &mut Kit<'_>, half: f32) {
    let stones = Paint::new(look::EARTH, [122, 112, 98]).aged(0.5);
    let [from, _, to] = FALL;
    let ends = [(-half, from), (half, from), (half, to), (-half, to)];
    kit.face(ends.map(|(x, z)| vec3(x, gravel(z), z)), Vec3::Y, 0.92, stones);
    for (x, out) in [(-half, Vec3::NEG_X), (half, Vec3::X)] {
        kit.face([vec3(x, -0.7, from), vec3(x, -0.7, to), vec3(x, gravel(to), to), vec3(x, gravel(from), from)], out, 0.7, stones);
    }
    if !kit.sees(0.3) {
        kit.level([-half, REAR, half, from], FLOOR, 0.92, CONCRETE);
        return;
    }
    let low = gravel(from);
    kit.level([-half, REAR + 7.0, half, from], low, 0.92, stones);
    let mut dice = Dice::new(4041);
    let count = 15;
    let wide = 2.0 * half / count as f32;
    let mut end = 50.0;
    for slab in 0..count {
        let (a, b) = (-half + wide * slab as f32, -half + wide * (slab + 1) as f32);
        // One in five broke off much earlier than the others.
        let next = if slab % 5 == 3 { dice.range(48.1, 48.8) } else { dice.range(49.6, 51.3) };
        let bend = vec2(a + wide * dice.range(0.3, 0.7), 0.5 * (end + next) + dice.range(-0.5, 0.5));
        let edge = [vec2(a, end), bend, vec2(b, next)];
        let up = |it: Vec2| vec3(it.x, FLOOR, it.y);
        kit.face([up(vec2(a, REAR)), up(vec2(b, REAR)), up(edge[2]), up(edge[0])], Vec3::Y, 0.92, CONCRETE);
        kit.tri([up(edge[0]), up(edge[1]), up(edge[2])], Vec3::Y, 0.92, CONCRETE);
        for pair in edge.windows(2) {
            kit.upright(pair[1], pair[0], low - 0.05, FLOOR, [0.6, 0.8], CONCRETE.shaded(0.7));
        }
        end = next;
    }
    // Pieces of it lie about, but not where the car stands and where one walks.
    let mut kit = kit.little();
    for _ in 0..90 {
        let at = vec2(dice.range(-half + 0.6, half - 0.9), dice.range(49.4, YARD - 0.3));
        let size = dice.range(0.05, 0.26);
        let turn = dice.range(0.0, PI);
        if (3.0..8.0).contains(&at.x) || (-4.4..-1.6).contains(&at.x) {
            continue;
        }
        let mut kit = kit.at(vec3(at.x, gravel(at.y) - 0.3 * size, at.y), turn);
        let tall = size * 0.62;
        let lean = dice.range(-0.25, 0.25) * size;
        let top = |x: f32, z: f32| vec3(x * size * 0.42, tall + lean * x, z * size * 0.34);
        let foot = |x: f32, z: f32| vec3(x * size * 0.55, 0.0, z * size * 0.45);
        kit.face([top(-1.0, -1.0), top(1.0, -1.0), top(1.0, 1.0), top(-1.0, 1.0)], Vec3::Y, 0.95, CONCRETE.shaded(1.05));
        for (a, b, out) in [((-1.0, -1.0), (1.0, -1.0), Vec3::NEG_Z), ((1.0, -1.0), (1.0, 1.0), Vec3::X), ((1.0, 1.0), (-1.0, 1.0), Vec3::Z), ((-1.0, 1.0), (-1.0, -1.0), Vec3::NEG_X)] {
            kit.face([foot(a.0, a.1), foot(b.0, b.1), top(b.0, b.1), top(a.0, a.1)], out, 0.8, CONCRETE.shaded(0.85));
        }
    }
    // Grass comes in from the field.
    for step in 0..110 {
        let x = -half + 0.4 + (2.0 * half - 0.8) * step as f32 / 109.0;
        let z = dice.range(53.5, 56.2);
        if !(-4.3..-1.7).contains(&x) {
            let asset = dice.pick(&["tall_grass", "grass", "weed", "tall_grass"]);
            kit.plant(asset, vec3(x + dice.range(-0.25, 0.25), gravel(z).max(0.05) - 0.02, z), dice.range(0.3, 0.5), dice.next() % 8);
        }
        if dice.chance(0.15) {
            kit.plant("weed", vec3(x, low - 0.02, dice.range(50.8, 53.0)), dice.range(0.2, 0.35), dice.next() % 8);
        }
    }
}

/// The steel door of the kitchen, and what one sees when it opens. `wall` stands on the yard and
/// its front looks to the field, so its x runs from the right of the house to the left.
fn kitchen(wall: &mut Kit<'_>) {
    let [middle, half, high] = KITCHEN;
    let light = vec3(1.0, 0.74, 0.44);
    wall.shine(vec3(middle, 2.7, -0.35), light * 9.0, 12.0, vec3(-0.1, -1.0, -0.6), 1.2);
    let steel = Paint::new(look::PAINT, [128, 130, 130]).with([115, 0, SWINGS]).aged(0.75);
    let frame = Paint::new(look::PAINT, [66, 64, 60]).with([40, 0, 0]).aged(0.7);
    if !wall.sees(0.8) {
        wall.block(vec3(middle - half, 0.0, -0.05), vec3(middle + half, high, 0.0), steel.with([115, 0, 0]));
        return;
    }
    let (left, right) = (middle - half, middle + half);
    for [x0, y0, x1, y1] in [[left - 0.07, 0.0, left, high + 0.07], [right, 0.0, right + 0.07, high + 0.07], [left, high, right, high + 0.07]] {
        wall.block_shaded(vec3(x0, y0, -0.04), vec3(x1, y1, 0.02), frame, [0.8, 1.0], true);
    }
    corridor(wall);
    // The leaf, which hangs in front of the hole.
    let (a, b) = (left + 0.012, right - 0.012);
    wall.block_shaded(vec3(a, 0.02, -0.05), vec3(b, high - 0.01, -0.008), steel, [0.8, 1.0], true);
    wall.face([vec3(a, 0.02, -0.007), vec3(b, 0.02, -0.007), vec3(b, high - 0.01, -0.007), vec3(a, high - 0.01, -0.007)], Vec3::Z, 0.7, steel);
    // A lamp over it, in a cage.
    wall.block_shaded(vec3(middle - 0.28, 2.80, -0.42), vec3(middle + 0.28, 2.86, 0.0), STEEL, [0.7, 1.0], true);
    wall.lathe(vec3(middle, 2.60, -0.26), &[(0.0, 0.0), (0.075, 0.03), (0.09, 0.12), (0.08, 0.2)], 14, WARM);
    if !wall.sees(0.1) {
        return;
    }
    let mut wall = wall.little();
    for ring in [2.62, 2.70] {
        let line: Vec<Vec3> = (0..=12).map(|it| Vec2::from_angle(it as f32 / 12.0 * TAU) * 0.105).map(|it| vec3(middle + it.x, ring, -0.26 + it.y)).collect();
        wall.tube(&line, &[0.004], 4, STEEL);
    }
    let bright = steel.shaded(1.18);
    wall.block(vec3(a + 0.03, 0.04, -0.054), vec3(b - 0.03, 0.34, -0.05), bright);
    let bar = [vec3(a + 0.12, 0.92, -0.10), vec3(a + 0.12, 1.24, -0.10)];
    wall.tube(&bar, &[0.013], 8, bright);
    for at in bar {
        wall.tube(&[at, at + Vec3::Z * 0.05], &[0.009], 6, bright);
    }
    let black = Paint { extra: [40, 0, SWINGS], ..DARK };
    wall.centred(Hand::Heavy, "DAPUR", [0.15, 0.7], &|it| vec3(middle + it.x, 1.62 + it.y, -0.0515), Vec3::NEG_Z, black);
    wall.centred(Hand::Marker, "TUTUP PINTU!!", [0.075, 0.6], &|it| vec3(middle + 0.05 + it.x, 1.44 + it.y + 0.05 * it.x, -0.0515), Vec3::NEG_Z, black);
}

/// The short way behind that door, white and bright.
fn corridor(wall: &mut Kit<'_>) {
    let [middle, half, high] = KITCHEN;
    let (left, right, back, top) = (middle - half - 0.25, middle + half + 0.25, 3.2, 2.5);
    let lit = |colour: [u8; 3], power: u8| Paint::new(look::NEON, colour).with([0, power, tail::ALWAYS]);
    wall.upright(vec2(left, 0.12), vec2(left, back), 0.0, top, [1.0; 2], lit([232, 226, 206], 4));
    wall.upright(vec2(right, back), vec2(right, 0.12), 0.0, top, [1.0; 2], lit([214, 208, 188], 4));
    wall.upright(vec2(left, back), vec2(right, back), 0.0, top, [1.0; 2], lit([226, 214, 190], 5));
    wall.level([left, 0.0, right, back], 0.005, 1.0, lit([128, 112, 92], 3));
    wall.ceiling([left, 0.0, right, back], top, 1.0, lit([240, 232, 214], 4));
    let edge = STAINED.shaded(1.1);
    // It begins behind the frame of the door.
    wall.upright(vec2(middle - half, 0.02), vec2(middle - half, 0.12), 0.0, high, [0.7; 2], edge);
    wall.upright(vec2(middle + half, 0.12), vec2(middle + half, 0.02), 0.0, high, [0.7; 2], edge);
    wall.ceiling([middle - half, 0.02, middle + half, 0.12], high, 0.5, edge);
    if wall.near() {
        let mut wall = wall.little();
        wall.block_shaded(vec3(middle - 0.45, top - 0.06, 1.0), vec3(middle + 0.45, top - 0.01, 1.12), Paint::new(look::LAMP, [255, 244, 222]), [1.0; 2], true);
        // A swing door at its end, a shelf with pots, and a crate of vegetables.
        wall.block(vec3(middle - 0.42, 0.0, back - 0.03), vec3(middle + 0.42, 2.0, back), lit([112, 122, 120], 3));
        let rim: Vec<Vec3> = (0..16).map(|it| Vec2::from_angle(it as f32 / 16.0 * TAU) * 0.14).map(|it| vec3(middle + it.x, 1.5 + it.y, back - 0.032)).collect();
        wall.fan(&rim, Vec3::NEG_Z, 1.0, lit([255, 226, 170], 14));
        for up in [1.35, 1.75] {
            wall.block_shaded(vec3(left, up, 1.5), vec3(left + 0.3, up + 0.02, 2.9), lit([150, 152, 150], 3), [1.0; 2], true);
            for pot in 0..4 {
                let foot = vec3(left + 0.15, up + 0.02, 1.65 + 0.34 * pot as f32);
                wall.lathe(foot, &[(0.10, 0.0), (0.11, 0.02), (0.11, 0.16), (0.0, 0.165)], 12, lit([150, 142, 130], 2 + (pot % 2) as u8));
            }
        }
    }
}

/// Coolers, windows, the duct of the kitchen, and cables on the wall towards the field.
fn on_the_wall(wall: &mut Kit<'_>) {
    for (x, up) in COOLERS {
        wall.cooler(vec3(x, up, 0.0));
    }
    let tin = Paint::new(look::PAINT, [140, 140, 138]).with([120, 0, 0]).aged(0.8);
    if wall.sees(1.0) {
        // The hood of the kitchen blows out through a square duct.
        wall.block_shaded(vec3(6.2, 3.2, -0.62), vec3(7.0, HALL + 1.5, 0.0), tin, [0.8, 1.0], true);
        wall.block_shaded(vec3(6.05, HALL + 1.5, -0.8), vec3(7.15, HALL + 1.62, 0.2), tin.shaded(0.8), [0.8, 1.0], true);
    }
    if !wall.sees(0.3) {
        return;
    }
    for (index, (x, colour, power)) in WINDOWS.into_iter().enumerate() {
        let side = if index % 2 == 0 { 1.0 } else { -1.0 };
        window(&mut wall.at(vec3(x, SILL, 0.0), 0.0).facing(side), colour, power);
    }
    let mut wall = wall.little();
    for ring in 0..6 {
        let up = 3.9 + 0.8 * ring as f32;
        wall.block(vec3(6.17, up, -0.65), vec3(7.03, up + 0.05, 0.004), tin.shaded(0.85));
    }
    if !wall.near() {
        return;
    }
    for (x, foot) in [(-16.2, 0.0), (-1.8, 0.0), (8.4, 0.0), (19.6, 0.0)] {
        wall.tube(&[vec3(x, foot, -0.09), vec3(x, HALL, -0.09)], &[0.05], 10, DRAIN);
    }
    // Cables hang between their nails.
    for (up, sag, from, to) in [(3.62, 0.05, -16.0, 19.0), (3.55, 0.09, -16.0, 9.6)] {
        let nails = 11;
        let mut line = Vec::new();
        for step in 0..=nails * 4 {
            let t = step as f32 / 4.0;
            let hang = sag * 4.0 * t.fract() * (1.0 - t.fract());
            line.push(vec3(from + (to - from) * t / nails as f32, up - hang, -0.025));
        }
        wall.tube(&line, &[0.008], 5, DARK);
    }
    wall.tube(&[vec3(10.0, 3.55, -0.025), vec3(10.0, 2.86, -0.03)], &[0.008], 5, DARK);
    wall.block(vec3(9.45, 3.48, -0.07), vec3(9.62, 3.66, 0.0), DRAIN);
    hose(&mut wall.at(vec3(8.0, 0.0, 0.0), 0.0));
}

/// A small high window with bars before it. Steam and grease made it as good as opaque.
fn window(wall: &mut Kit<'_>, colour: [u8; 3], power: u8) {
    let (half, high) = (0.7, 0.62);
    wall.block(vec3(-half - 0.07, -0.07, -0.03), vec3(half + 0.07, high + 0.07, 0.0), STAINED.shaded(0.8));
    // The lamp hangs high in the room behind it.
    let glass = Paint::new(look::NEON, colour).with([0, power, tail::ALWAYS]);
    for (row, shade) in [0.45, 0.68, 1.0, 0.84].into_iter().enumerate() {
        let (low, top) = (0.25 * high * row as f32, 0.25 * high * (row + 1) as f32);
        wall.upright(vec2(-half, -0.034), vec2(half, -0.034), low, top, [1.0; 2], glass.shaded(shade));
    }
    for x in [-half / 3.0, half / 3.0] {
        wall.block(vec3(x - 0.02, 0.0, -0.05), vec3(x + 0.02, high, 0.0), STAINED.shaded(0.6));
    }
    // Bottles and pots stand on the sill inside.
    for (x, wide, tall) in [(-0.55, 0.08, 0.25), (-0.40, 0.17, 0.12), (0.04, 0.07, 0.28), (0.15, 0.08, 0.20), (0.47, 0.24, 0.15)] {
        wall.block(vec3(x - 0.5 * wide, 0.0, -0.037), vec3(x + 0.5 * wide, tall, -0.03), DARK);
    }
    if wall.near() {
        let mut wall = wall.little();
        for bar in 0..8 {
            let x = -half + 0.1 + 0.17 * bar as f32;
            wall.tube(&[vec3(x, -0.05, -0.09), vec3(x, high + 0.05, -0.09)], &[0.009], 6, DARK);
        }
        for y in [0.05, high - 0.05] {
            wall.tube(&[vec3(-half - 0.05, y, -0.09), vec3(half + 0.05, y, -0.09)], &[0.009], 6, DARK);
        }
    }
}

/// A garden hose on its hook, whose end lies in the yard.
fn hose(wall: &mut Kit<'_>) {
    let green = Paint::new(look::PAINT, [46, 112, 62]).with([90, 0, 0]).aged(0.4);
    let mut line: Vec<Vec3> = (0..=80)
        .map(|it| it as f32 / 80.0)
        .map(|t| (t, Vec2::from_angle(-FRAC_PI_2 + t * 4.0 * TAU) * (0.24 - 0.015 * (t * 25.0).sin())))
        .map(|(t, it)| vec3(it.x, 1.25 + 1.15 * it.y, -0.05 - 0.09 * t))
        .collect();
    let last = line[line.len() - 1];
    let way = [last, vec3(0.25, 0.55, -0.22), vec3(0.45, 0.02, -0.55), vec3(0.2, 0.014, -1.2), vec3(0.9, 0.014, -1.75), vec3(1.7, 0.014, -1.6), vec3(2.0, 0.014, -2.1)];
    for part in 0..way.len() - 1 {
        let place = |index: usize| way[index.min(way.len() - 1)];
        let (a, b, c, d) = (place(part.saturating_sub(1)), place(part), place(part + 1), place(part + 2));
        for step in 1..=8 {
            let t = step as f32 / 8.0;
            let bend = (2.0 * a - 5.0 * b + 4.0 * c - d) * t * t + (3.0 * (b - c) + d - a) * t * t * t;
            line.push((0.5 * (2.0 * b + (c - a) * t + bend)).max(vec3(-9.0, 0.014, -9.0)));
        }
    }
    wall.tube(&line, &[0.0125], 7, green);
    wall.block(vec3(-0.05, 1.42, -0.16), vec3(0.05, 1.48, 0.0), STEEL);
}

/// A roof of corrugated iron in the corner, for what must not get wet.
fn shed(kit: &mut Kit<'_>) {
    let (left, right) = (LEFT + 0.05, -16.0);
    let (back, front) = (REAR + 0.02, REAR + 3.3);
    let iron = Paint::new(look::IRON, [138, 128, 116]).aged(1.0);
    kit.sheet([vec3(left, 2.98, back), vec3(right, 2.98, back)], [vec3(left, 2.5, front), vec3(right, 2.5, front)], iron, iron.shaded(0.95));
    if !kit.sees(0.2) {
        return;
    }
    let steel = Paint::new(look::PAINT, [96, 72, 56]).with([40, 0, 0]).aged(0.9);
    let line = front - 0.2;
    for x in [left + 0.12, 0.5 * (left + right), right - 0.12] {
        kit.beam(vec3(x, 0.0, line), vec3(x, 2.48, line), 0.06, 0.06, steel);
        kit.beam(vec3(x, 2.90, back), vec3(x, 2.46, line), 0.05, 0.07, steel);
    }
    kit.beam(vec3(left, 2.44, line), vec3(right, 2.44, line), 0.05, 0.08, steel);
}

/// What stands about in the yard. The way from the passage to the car, around it, and out to the
/// field stays free.
fn things(kit: &mut Kit<'_>) {
    shed(kit);
    for (index, (x, z, turn)) in [(-13.2, 40.55, 0.05), (-14.1, 40.6, -0.08), (-15.0, 40.55, 0.03)].into_iter().enumerate() {
        stand(kit, Prop::WheelieBin, vec3(x, 0.0, z), turn, |kit| bin(kit, index == 1));
    }
    for (x, z, turn, count) in [(-7.45, 40.36, 0.02, 5), (12.85, 40.4, -0.03, 4)] {
        stand(kit, Prop::BeerCrates, vec3(x, 0.0, z), turn, |kit| {
            crates(&mut kit.at(vec3(-0.24, 0.0, 0.0), 0.03), count);
            crates(&mut kit.at(vec3(0.24, 0.0, 0.02), -0.04), count - 1);
        });
    }
    stand(kit, Prop::GasBottles, vec3(-5.7, 0.0, 40.4), 0.0, |_| ());
    stand(kit, Prop::PlasticChair, vec3(0.8, 0.0, 41.3), 0.5, chair);
    stand(kit, Prop::PlasticChair, vec3(1.9, 0.0, 41.5), -0.4, chair);
    if !kit.sees(0.3) {
        return;
    }
    pallet(&mut kit.at(vec3(-17.4, 0.0, 41.4), 0.12), 0.0);
    pallet(&mut kit.at(vec3(-17.35, 0.0, 41.42), 0.05), 0.15);
    boxes(&mut kit.at(vec3(-17.4, 0.30, 41.4), 0.1));
    drain(&mut kit.at(vec3(-10.0, 0.0, 42.4), 0.0));
    if kit.sees(0.1) {
        let mut kit = kit.little();
        puddle(&mut kit, vec3(-9.2, 0.008, 42.9), vec2(1.05, 0.62), 1.0, 0.92);
        puddle(&mut kit, vec3(0.6, 0.008, 45.6), vec2(0.9, 0.5), 2.4, 0.92);
        puddle(&mut kit, vec3(11.8, 0.008, 47.6), vec2(1.3, 0.55), 4.1, 0.92);
        bucket(&mut kit.at(vec3(-11.35, 0.0, 40.4), 0.0));
    }
}

/// A bin on wheels, whose front looks away from the wall.
fn bin(kit: &mut Kit<'_>, open: bool) {
    let green = Paint::new(look::PAINT, [36, 74, 52]).with([80, 0, 0]).aged(0.6);
    let ring = |y: f32, x: f32, back: f32, front: f32| [vec3(-x, y, back), vec3(x, y, back), vec3(x, y, front), vec3(-x, y, front)];
    let (low, high, rim) = (ring(0.08, 0.20, -0.16, 0.22), ring(0.96, 0.27, -0.27, 0.33), ring(1.0, 0.29, -0.29, 0.35));
    for (from, to) in [(low, high), (high, rim)] {
        for (side, out) in [Vec3::NEG_Z, Vec3::X, Vec3::Z, Vec3::NEG_X].into_iter().enumerate() {
            let next = (side + 1) % 4;
            kit.face([from[side], from[next], to[next], to[side]], out, 0.85, green);
        }
    }
    let lid = |lift: f32| [vec3(-0.3, 1.02, -0.31), vec3(0.3, 1.02, -0.31), vec3(0.3, 1.02 + lift, 0.37), vec3(-0.3, 1.02 + lift, 0.37)];
    let lift = if open { 0.22 } else { 0.0 };
    let top = lid(lift).map(|it| it + Vec3::Y * 0.045);
    kit.face(top, Vec3::Y, 1.0, green.shaded(1.1));
    kit.face(lid(lift), Vec3::NEG_Y, 0.4, green.shaded(0.7));
    for side in 0..4 {
        let next = (side + 1) % 4;
        let out = top[side] + top[next] - 2.0 * vec3(0.0, 1.06, 0.03);
        kit.face([lid(lift)[side], lid(lift)[next], top[next], top[side]], out * vec3(1.0, 0.0, 1.0), 0.9, green);
    }
    if kit.near() {
        let mut kit = kit.little();
        for x in [-0.24, 0.24] {
            wheel(&mut kit, vec3(x, 0.10, -0.2));
        }
        kit.tube(&[vec3(-0.22, 1.0, -0.36), vec3(0.22, 1.0, -0.36)], &[0.016], 8, green);
        for x in [-0.2, 0.2] {
            kit.tube(&[vec3(x, 1.0, -0.36), vec3(x, 0.98, -0.28)], &[0.014], 6, green);
        }
        if open {
            // A black bag looks out.
            let bag = Paint::new(look::PAINT, [22, 22, 24]).with([150, 0, 0]).aged(0.0);
            kit.lathe(vec3(0.02, 0.9, 0.05), &[(0.2, 0.0), (0.24, 0.08), (0.19, 0.17), (0.07, 0.22), (0.0, 0.23)], 9, bag);
        }
    }
}

fn wheel(kit: &mut Kit<'_>, middle: Vec3) {
    let tyre = Paint::new(look::PAINT, [28, 28, 29]).with([40, 0, 0]);
    let round = |x: f32| (0..14).map(|it| Vec2::from_angle(it as f32 / 14.0 * TAU) * 0.1).map(|it| middle + vec3(x, it.x, it.y)).collect::<Vec<Vec3>>();
    kit.fan(&round(-0.022), Vec3::NEG_X, 0.8, tyre);
    kit.fan(&round(0.022), Vec3::X, 0.8, tyre);
    kit.tube(&[middle - Vec3::X * 0.022, middle + Vec3::X * 0.022], &[0.1], 14, tyre);
}

/// Crates of plastic for beer bottles, one on top of the other.
fn crates(kit: &mut Kit<'_>, count: usize) {
    let colours = [[168, 30, 26], [204, 152, 30], [34, 92, 58], [168, 30, 26], [36, 60, 120]];
    for level in 0..count {
        let paint = Paint::new(look::PAINT, colours[(level * 3 + count) % 5]).with([110, 0, 0]).aged(0.4);
        let mut kit = kit.at(vec3(0.012 * ((level * 7) % 3) as f32, 0.295 * level as f32, 0.0), 0.04 * ((level * 5) % 3) as f32 - 0.04);
        kit.block(vec3(-0.2, 0.0, -0.15), vec3(0.2, 0.265, 0.15), paint);
        kit.block_shaded(vec3(-0.207, 0.235, -0.157), vec3(0.207, 0.29, 0.157), paint, [0.8, 1.0], true);
        if !kit.near() {
            continue;
        }
        let mut kit = kit.little();
        for (side, wide) in [(0.0, 0.2), (PI, 0.2), (FRAC_PI_2, 0.15), (-FRAC_PI_2, 0.15)] {
            let mut kit = kit.at(Vec3::ZERO, side);
            let front = if wide > 0.17 { -0.1515 } else { -0.2015 };
            let mut hole = |x0: f32, y0: f32, x1: f32, y1: f32| {
                kit.face([vec3(x0, y0, front), vec3(x1, y0, front), vec3(x1, y1, front), vec3(x0, y1, front)], Vec3::NEG_Z, 0.4, DARK);
            };
            hole(-0.055, 0.185, 0.055, 0.22);
            for slot in 0..4 {
                let x = -wide + 0.04 + (2.0 * wide - 0.08) * slot as f32 / 4.0;
                hole(x + 0.008, 0.04, x + (2.0 * wide - 0.08) / 4.0 - 0.008, 0.15);
            }
        }
        if level + 1 == count {
            let glass = Paint::new(look::PAINT, [58, 40, 20]).with([235, 0, 0]).aged(0.0);
            for bottle in 0..12 {
                let at = vec3(-0.15 + 0.1 * (bottle % 4) as f32, 0.2, -0.095 + 0.095 * (bottle / 4) as f32);
                if !(bottle * 7 + count).is_multiple_of(5) {
                    kit.lathe(at, &[(0.03, 0.0), (0.026, 0.05), (0.014, 0.10), (0.014, 0.13), (0.0, 0.131)], 8, glass);
                }
            }
        }
    }
}

/// A pallet of rough boards on the ground, or `up` above it.
fn pallet(kit: &mut Kit<'_>, up: f32) {
    let wood = Paint::new(look::WOOD, [150, 122, 88]).aged(0.7);
    if !kit.sees(0.1) {
        kit.block(vec3(-0.6, up, -0.5), vec3(0.6, up + 0.144, 0.5), wood);
        return;
    }
    for (index, z) in [-0.43, -0.215, 0.0, 0.215, 0.43].into_iter().enumerate() {
        kit.block_shaded(vec3(-0.6, up + 0.122, z - 0.055), vec3(0.6, up + 0.144, z + 0.055), wood.shaded(0.9 + 0.06 * (index % 3) as f32), [0.8, 1.0], true);
    }
    for x in [-0.55, 0.0, 0.55] {
        kit.block(vec3(x - 0.05, up + 0.022, -0.5), vec3(x + 0.05, up + 0.122, 0.5), wood.shaded(0.8));
    }
    for z in [-0.43, 0.0, 0.43] {
        kit.block(vec3(-0.6, up, z - 0.05), vec3(0.6, up + 0.022, z + 0.05), wood.shaded(0.75));
    }
}

/// Cardboard boxes, one of them open.
fn boxes(kit: &mut Kit<'_>) {
    let card = Paint::new(look::PLASTER, [166, 126, 82]).aged(0.4);
    for (x, z, turn, [wide, high, deep]) in [(-0.25, -0.1, 0.1, [0.6, 0.42, 0.45]), (0.33, 0.05, -0.15, [0.42, 0.34, 0.4])] {
        let mut kit = kit.at(vec3(x, 0.0, z), turn);
        kit.post(Vec3::ZERO, vec3(wide, high, deep), card);
        if kit.near() {
            let tape = Paint::new(look::PAINT, [186, 158, 112]).with([160, 0, 0]);
            kit.little().level([-0.5 * wide, -0.025, 0.5 * wide, 0.025], high + 0.002, 1.0, tape);
        }
    }
    let mut kit = kit.at(vec3(-0.2, 0.42, -0.08), 0.3);
    kit.post(Vec3::ZERO, vec3(0.44, 0.28, 0.32), card.shaded(1.06));
}

fn drain(kit: &mut Kit<'_>) {
    let mut kit = kit.little();
    kit.level([-0.3, -0.3, 0.3, 0.3], 0.003, 0.3, Paint::new(look::INSIDE, [10, 10, 9]));
    for bar in 0..9 {
        let x = -0.28 + 0.07 * bar as f32;
        kit.block(vec3(x - 0.012, 0.0, -0.3), vec3(x + 0.012, 0.012, 0.3), STEEL);
    }
    for z in [-0.31, 0.31] {
        kit.block(vec3(-0.32, 0.0, z - 0.02), vec3(0.32, 0.014, z + 0.02), STEEL);
    }
}

/// A mop in its bucket, which leans on the wall.
fn bucket(kit: &mut Kit<'_>) {
    let blue = Paint::new(look::PAINT, [40, 88, 150]).with([110, 0, 0]).aged(0.4);
    let wood = Paint::new(look::WOOD, [168, 134, 88]).aged(0.4);
    kit.lathe(vec3(0.0, 0.0, 0.12), &[(0.0, 0.0), (0.12, 0.0), (0.155, 0.27), (0.165, 0.28), (0.15, 0.27), (0.14, 0.2), (0.0, 0.2)], 18, blue);
    kit.tube(&[vec3(0.02, 0.1, 0.12), vec3(0.06, 1.42, -0.30)], &[0.012], 8, wood);
}

/// What stands on the flat roof, black against the sky from the field.
pub(super) fn roof(kit: &mut Kit<'_>) {
    let mut dice = Dice::new(31);
    let grey = Paint::new(look::PAINT, [150, 152, 150]).with([90, 0, 0]).aged(0.6);
    for x in [-15.4, -13.9] {
        for (dx, dz) in [(-0.5, -0.5), (0.5, -0.5), (0.5, 0.5), (-0.5, 0.5)] {
            if kit.sees(1.0) {
                kit.beam(vec3(x + dx, HALL, 33.0 + dz), vec3(x + dx * 0.8, HALL + 1.5, 33.0 + dz * 0.8), 0.06, 0.06, STEEL);
            }
        }
        kit.block(vec3(x - 0.62, HALL + 1.5, 32.4), vec3(x + 0.62, HALL + 1.58, 33.6), STEEL);
        kit.water_tank(vec3(x, HALL + 1.58, 33.0), &mut dice);
    }
    for (x, z) in [(-3.6, 34.0), (-1.9, 34.0), (-0.2, 34.0), (9.8, 31.0), (11.5, 31.0)] {
        if !kit.sees(1.0) {
            continue;
        }
        kit.block(vec3(x - 0.62, HALL + 0.15, z - 0.5), vec3(x + 0.62, HALL + 1.35, z + 0.5), grey);
        if kit.near() {
            let rim: Vec<Vec3> = (0..16).map(|it| Vec2::from_angle(it as f32 / 16.0 * TAU) * 0.4).map(|it| vec3(x + it.x, HALL + 1.354, z + it.y)).collect();
            kit.little().fan(&rim, Vec3::Y, 0.6, DARK);
        }
    }
    if kit.sees(1.0) {
        let mast = vec3(14.2, HALL, 36.5);
        kit.tube(&[mast, mast + Vec3::Y * 4.4], &[0.035, 0.02], 6, STEEL);
        for (up, half) in [(4.2, 0.7), (3.8, 0.9), (3.4, 0.55)] {
            kit.tube(&[mast + vec3(-half, up, 0.0), mast + vec3(half, up, 0.0)], &[0.012], 4, STEEL);
        }
    }
}
