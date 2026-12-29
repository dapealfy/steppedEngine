//! The counter of the fish market, below the roof of the shed in the east yard. What the boats have
//! brought lies there on ice, with a scale beside it, and fishing rods stand in a drum next to it.
//! Whoever stands in front of the counter buys a rod there, or sells what they have caught.
//!
//! Customers come from the west, so that is the front of it all. In the kit of the counter x runs
//! along it to the south, from the rods to the board with the prices, and z from its front to its back.

use std::f32::consts::{FRAC_PI_2, TAU};

use glam::{Vec2, Vec3, vec2, vec3};

use super::{GREY_STEEL, signs};
use crate::dice::Dice;
use crate::fish::{DRAWN, PUSHED, Rod};
use crate::mesh::{Kit, Paint, look};
use crate::props::Prop;

/// The middle of the front of the counter, in the plan of the harbour.
const FRONT: Vec2 = vec2(18.5, 87.2);
/// Half its length, how deep it is, and how high its front is above the floor.
const HALF: f32 = 1.5;
const DEEP: f32 = 0.86;
const HIGH: f32 = 0.84;
/// The bed of ice on it: from where to where, and how much higher it gets with every metre to the back.
const ICE: [f32; 2] = [-1.42, 0.92];
const RISES: f32 = 0.24;
/// The colour of the shirt of whoever sells there.
const SHIRT: [u8; 3] = [40, 104, 132];

const TILE: Paint = Paint::new(look::FLOOR, [206, 216, 218]).aged(0.45);
const EDGE: Paint = Paint::new(look::FLOOR, [58, 118, 156]).aged(0.4);
const STEEL: Paint = Paint::new(look::PAINT, [178, 182, 184]).with([190, 0, 0]).aged(0.2);
const RED: Paint = Paint::new(look::PAINT, [176, 36, 30]).with([140, 0, 0]).aged(0.3);
const DRUM: Paint = Paint::new(look::PAINT, [36, 88, 152]).with([90, 0, 0]).aged(0.45);
const FROST: Paint = Paint::new(look::PAINT, [222, 234, 240]).with([150, 0, 0]).aged(0.05);

/// What lies on the ice, from the rods to the scale: how many of each, how far apart, and how far from
/// the middle of the bed to the back every second one lies.
const LAID: [(Prop, usize, f32, f32); 5] =
    [(Prop::Mackerel, 6, 0.074, 0.15), (Prop::Snapper, 3, 0.155, 0.03), (Prop::Skipjack, 2, 0.175, 0.02), (Prop::Trevally, 1, 0.24, 0.0), (Prop::Tilapia, 4, 0.100, 0.16)];

pub(super) fn market(kit: &mut Kit<'_>, floor: f32) {
    // Known from everywhere, whatever of it can be seen from there.
    kit.keeper(vec3(FRONT.x + DEEP + 0.55, floor, FRONT.y), Vec2::NEG_X, SHIRT);
    kit.market(vec3(FRONT.x - 0.55, floor, FRONT.y));
    kit.firm_box(vec3(FRONT.x, floor, FRONT.y - HALF), vec3(FRONT.x + DEEP, floor + HIGH + 0.2, FRONT.y + HALF), true);
    let drum = vec2(FRONT.x - 0.02, FRONT.y + HALF + 0.36);
    kit.firm_box(vec3(drum.x - 0.2, floor, drum.y - 0.2), vec3(drum.x + 0.2, floor + 0.6, drum.y + 0.2), true);
    if !kit.sees(0.8) {
        return;
    }
    let mut kit = kit.at(vec3(FRONT.x, floor, FRONT.y), FRAC_PI_2);
    counter(&mut kit);
    if !kit.sees(0.25) {
        return;
    }
    let mut dice = Dice::new(411);
    fish(&mut kit, &mut dice);
    scale(&mut kit.at(vec3(1.13, HIGH + 0.03, 0.40), 0.12));
    let mut board = kit.at(vec3(HALF + 0.62, 0.0, 0.02), -0.14);
    signs::catch(&mut board.at(Vec3::Y * 0.62, 0.0));
    for x in [-0.36, 0.36] {
        board.tube(&[vec3(x, 0.0, 0.024), vec3(x, 1.86, 0.024)], &[0.022], 6, GREY_STEEL);
    }
    rods(&mut kit.at(vec3(-HALF - 0.36, 0.0, -0.02), 0.0), &mut dice);
    signs::rods(&mut kit.at(vec3(-HALF - 0.36, 2.14, -0.10), 0.0));
}

/// White tiles with a blue row on top, as everywhere where floors are washed with a hose.
fn counter(kit: &mut Kit<'_>) {
    kit.block(vec3(-HALF, 0.0, 0.0), vec3(HALF, HIGH - 0.12, DEEP), TILE);
    kit.block(vec3(-HALF - 0.012, HIGH - 0.12, -0.012), vec3(HALF + 0.012, HIGH, DEEP + 0.012), EDGE);
    // A tray of steel around the ice, higher in the back.
    let [from, to] = ICE;
    let back = HIGH + 0.06 + RISES * (DEEP - 0.08);
    kit.block(vec3(from - 0.02, HIGH, 0.02), vec3(to + 0.02, HIGH + 0.055, 0.04), STEEL);
    kit.block(vec3(from - 0.02, HIGH, DEEP - 0.05), vec3(to + 0.02, back + 0.02, DEEP - 0.03), STEEL);
    for x in [from - 0.02, to] {
        let side = |z: f32, y: f32| [vec3(x, y, z), vec3(x + 0.02, y, z)];
        let ([a, b], [c, d]) = (side(0.03, HIGH + 0.055), side(DEEP - 0.04, back + 0.02));
        kit.face([a, b, d, c], Vec3::Y, 0.8, STEEL);
        for (x, out) in [(x, Vec3::NEG_X), (x + 0.02, Vec3::X)] {
            let at = |y: f32, z: f32| vec3(x, y, z);
            kit.face([at(HIGH, 0.03), at(HIGH, DEEP - 0.04), at(back + 0.02, DEEP - 0.04), at(HIGH + 0.055, 0.03)], out, 0.75, STEEL);
        }
    }
}

/// How high the ice is.
fn ice(x: f32, z: f32) -> f32 {
    let lumps = (31.0 * x + 4.0 * (9.0 * z).sin()).sin() * (37.0 * z + 3.0 * (7.0 * x).cos()).sin() + 0.6 * (83.0 * x + 71.0 * z).sin();
    HIGH + 0.045 + RISES * z + 0.009 * lumps
}

/// Crushed ice, and the fish that lie on it with their heads to the customers.
fn fish(kit: &mut Kit<'_>, dice: &mut Dice) {
    let [from, to] = ICE;
    let (across, along) = if kit.near() { (96, 36) } else { (16, 6) };
    let at = |u: f32, v: f32| {
        let (x, z) = (from + (to - from) * u, 0.03 + (DEEP - 0.08) * v);
        vec3(x, ice(x, z), z)
    };
    kit.little().surface([across, along], vec2(0.6, 0.25), &at, &|_| Vec3::Y, 0.75, FROST);
    if kit.near() {
        // Splinters of it that stick out.
        for _ in 0..460 {
            let (x, z) = (dice.range(from + 0.03, to - 0.03), dice.range(0.06, DEEP - 0.1));
            let (size, turn) = (dice.range(0.007, 0.017), dice.range(0.0, TAU));
            let at = |angle: f32, far: f32, up: f32| {
                let it = Vec2::from_angle(turn + angle) * far * size;
                vec3(x + it.x, ice(x, z) + up * size, z + it.y)
            };
            let (a, b, c, top) = (at(0.0, 1.0, -0.2), at(2.2, 0.9, -0.2), at(4.1, 1.0, -0.2), at(0.6, 0.35, 0.75));
            for [one, two] in [[a, b], [b, c], [c, a]] {
                let out = (0.5 * (one + two) - vec3(x, ice(x, z), z)).with_y(0.4 * size);
                kit.little().tri([one, two, top], out, 0.8, FROST);
            }
        }
    }
    let mut x = from + 0.07;
    for (prop, count, apart, shift) in LAID {
        x += 0.20 * apart;
        for one in 0..count {
            let z = 0.41 + if one % 2 == 0 { -shift } else { shift } + dice.range(-0.012, 0.012);
            // Its snout looks to the front, which is half a turn from how it was made.
            let turn = std::f32::consts::PI + dice.range(-0.10, 0.10);
            let size = dice.range(0.88, 1.0);
            // The next one lies on the edge of the last.
            let up = ice(x, z) - 0.010 + 0.004 * (one % 2) as f32;
            kit.lies(prop, vec3(x, up, z), turn, RISES, size, 0.75);
            x += apart;
        }
        x += 0.26 * apart;
    }
}

/// A scale with a round face that both of them can read, and a bowl on top.
fn scale(kit: &mut Kit<'_>) {
    kit.block(vec3(-0.12, 0.0, -0.10), vec3(0.12, 0.05, 0.10), RED);
    let steps = [[0.12, 0.05, 0.10], [0.09, 0.10, 0.055], [0.075, 0.24, 0.05]];
    for pair in steps.windows(2) {
        let [low, high] = [pair[0], pair[1]];
        kit.block(vec3(-high[0], low[1], -high[2]), vec3(high[0], high[1], high[2]), RED);
    }
    let white = Paint::new(look::PAINT, [238, 236, 226]).with([120, 0, 0]).aged(0.1);
    let black = Paint::new(look::PAINT, [24, 24, 26]).with([60, 0, 0]).aged(0.0);
    for side in [-1.0, 1.0] {
        let z = side * 0.062;
        let ring = |radius: f32, z: f32| -> Vec<Vec3> { (0..24).map(|it| Vec2::from_angle(TAU * it as f32 / 24.0) * radius).map(|it| vec3(it.x, 0.165 + it.y, z)).collect() };
        kit.little().fan(&ring(0.108, z), Vec3::Z * side, 0.9, RED);
        kit.little().fan(&ring(0.096, z + 0.002 * side), Vec3::Z * side, 0.95, white);
        for mark in 0..20 {
            let way = Vec2::from_angle(TAU * mark as f32 / 20.0);
            let long = if mark % 5 == 0 { 0.022 } else { 0.012 };
            let [a, b] = [0.090 - long, 0.090].map(|far| vec3(way.x * far, 0.165 + way.y * far, z + 0.003 * side));
            let aside = vec3(-way.y, way.x, 0.0) * 0.0016;
            kit.little().face([a - aside, a + aside, b + aside, b - aside], Vec3::Z * side, 0.95, black);
        }
        let hand = Vec2::from_angle(1.75);
        let tip = vec3(hand.x * 0.078, 0.165 + hand.y * 0.078, z + 0.005 * side);
        let aside = vec3(-hand.y, hand.x, 0.0) * 0.004;
        let foot = vec3(-hand.x * 0.018, 0.165 - hand.y * 0.018, tip.z);
        kit.little().face([foot - aside, foot + aside, tip + 0.25 * aside, tip - 0.25 * aside], Vec3::Z * side, 0.95, RED);
    }
    kit.tube(&[vec3(0.0, 0.24, 0.0), vec3(0.0, 0.30, 0.0)], &[0.012], 8, STEEL);
    kit.lathe(vec3(0.0, 0.30, 0.0), &[(0.0, 0.0), (0.06, 0.002), (0.125, 0.022), (0.165, 0.055), (0.170, 0.056), (0.128, 0.018), (0.06, -0.001), (0.0, -0.002)], 22, STEEL);
}

/// Half a drum of plastic with rods for sale in it.
fn rods(kit: &mut Kit<'_>, dice: &mut Dice) {
    const TALL: f32 = 0.56;
    const WIDE: f32 = 0.185;
    let sides = kit.sides(20);
    kit.lathe(Vec3::ZERO, &[(0.0, 0.0), (WIDE - 0.02, 0.0), (WIDE, 0.02), (WIDE, 0.24), (WIDE + 0.008, 0.25), (WIDE + 0.008, 0.27), (WIDE, 0.28), (WIDE, TALL), (WIDE - 0.012, TALL), (WIDE - 0.014, 0.06), (0.0, 0.06)], sides, DRUM);
    const COLOURS: [[u8; 3]; 7] = [[166, 30, 28], [28, 62, 142], [26, 26, 30], [214, 172, 44], [30, 110, 70], [186, 188, 192], [150, 60, 132]];
    for (index, colour) in COLOURS.into_iter().enumerate() {
        let turn = TAU * index as f32 / COLOURS.len() as f32 + dice.range(-0.2, 0.2);
        let out = Vec2::from_angle(turn);
        // From one side of the bottom over the opposite rim.
        let foot = vec3(-0.45 * out.x * WIDE, 0.07, -0.45 * out.y * WIDE);
        let rim = vec3(0.84 * out.x * WIDE, TALL, 0.84 * out.y * WIDE);
        let way = (rim - foot).normalize();
        let long = if index % 3 == 0 { 0.5 * (PUSHED + DRAWN) } else { dice.range(1.1, 1.7) }.min(1.75);
        let left = way.cross(vec3(out.x, 0.0, out.y)).normalize_or(Vec3::X);
        let below = left.cross(way);
        kit.rod(&Rod { spine: &|it| foot + way * it, below, left, long, turned: dice.range(0.0, TAU), colour });
    }
}
