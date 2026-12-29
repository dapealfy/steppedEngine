//! A gas station of Suluh: a roof on four columns over two rows of pumps, a board with the
//! prices at the street, and behind it a shop.

use std::f32::consts::{FRAC_PI_2, PI};

use glam::{Vec2, Vec3, vec2, vec3};
use studio_core::Lamp;

use super::letters::Board;
use super::room::{Shop, TUBE};
use super::{KIOSK, LINES, STEEL, STEP, WHITE, enamel, part, yard};
use crate::Lot;
use crate::dice::Dice;
use crate::mesh::{Detail, Kit, Paint, look, out_of};
use crate::props::Prop;

const PAGE: u8 = 43;
const BOARD: Board = Board { sign: "suluh", page: PAGE, row: 0.0 };
const CHARCOAL: [u8; 3] = [38, 41, 46];
const AMBER: [u8; 3] = [255, 150, 16];
const RED: [u8; 3] = [186, 28, 24];

/// Parts of the page, in pixels.
const PRICES: [f32; 4] = [0.0, 320.0, 256.0, 960.0];
const AIR: [f32; 4] = [512.0, 704.0, 768.0, 832.0];
const FORBIDDEN: [f32; 4] = [768.0, 704.0, 1024.0, 832.0];
const ENTRY: [f32; 4] = [256.0, 960.0, 512.0, 1024.0];
const EXIT: [f32; 4] = [768.0, 960.0, 1024.0, 1024.0];
const EMBLEM: [f32; 4] = [256.0, 320.0, 512.0, 576.0];
const COUNTED: [f32; 4] = [256.0, 832.0, 512.0, 960.0];
const PLATE: [f32; 4] = [0.0, 960.0, 256.0, 1024.0];

/// The roof: from and to where it reaches, how high one drives under it, and how thick it is.
const ROOF: [f32; 2] = [1.3, 10.5];
const CLEAR: f32 = 4.7;
const THICK: f32 = 1.0;
/// The islands with the pumps, along the way of the cars.
const ISLAND: [f32; 2] = [2.9, 8.9];
const WIDE: f32 = 1.15;
const KERB: f32 = 0.16;
const COLUMNS: [f32; 2] = [3.6, 8.1];
const PUMPS: [f32; 2] = [4.73, 6.97];
/// Where the glass of the shop stands.
const SHOP: f32 = 13.1;

fn printed() -> Paint {
    Paint::new(look::SIGN, [255; 3]).with([PAGE, 0, 0])
}

fn number(index: usize) -> [f32; 4] {
    let (left, top) = (256.0 + 128.0 * (index % 2) as f32, 576.0 + 128.0 * (index / 2) as f32);
    [left, top, left + 128.0, top + 128.0]
}

pub fn station(kit: &mut Kit<'_>, lot: &Lot, dice: &Dice) {
    let level = yard(kit, lot, Paint::new(look::CONCRETE, [124, 124, 121]).aged(0.55).with([3, 0, 0]));
    let half = 0.5 * lot.width;
    let lane = if lot.width >= 16.0 { 3.7 } else { 3.4 };
    let shop = Shop {
        brand: &KIOSK,
        half: (half - 0.5).min(6.5),
        deep: (lot.depth - SHOP - 0.4).min(9.5),
        dice: dice.fork(5),
    };
    shop.build(&mut kit.at(vec3(0.0, STEP, SHOP), 0.0));
    canopy(kit, half - 0.35);
    for side in [-1.0, 1.0] {
        island(kit, side * lane, side);
    }
    pylon(kit, vec3(0.95 - half, 0.0, level.max(0.9)));
    lanes(kit, half, lane, level);
    let air = vec3(half - 0.75, 0.0, SHOP - 1.55);
    kit.firm_post(air, [0.5, 2.5]);
    if kit.detail < Detail::Far {
        compressor(&mut kit.at(air, 0.0));
        ways(kit, half, level);
        tanks(kit, half);
    }
    let rack = vec3(1.2 - shop.half, STEP, SHOP - 0.65);
    kit.prop(Prop::GasBottles, rack, PI);
    kit.prop(Prop::OilRack, vec3(-1.95, STEP, SHOP - 0.4), PI);
    kit.prop(Prop::LitterBin, vec3(1.75, STEP, SHOP - 0.45), PI);
    kit.prop(Prop::CashMachine, vec3(shop.half - 0.75, STEP, SHOP - 0.5), PI);
}

/// The roof over the pumps.
fn canopy(kit: &mut Kit<'_>, half: f32) {
    let ([front, back], high) = (ROOF, CLEAR + THICK);
    kit.solid(vec3(-half, CLEAR, front), vec3(half, high, back), false);
    for x in [-0.55 * half, 0.55 * half] {
        kit.lamp(vec3(x, CLEAR - 0.2, 0.5 * (front + back)), Lamp::WHITE * 10.0, 11.0);
    }
    let around = [vec2(half, front), vec2(half, back), vec2(-half, back), vec2(-half, front)];
    if kit.detail == Detail::Distant {
        kit.block(vec3(-half, CLEAR, front), vec3(half, high, back), enamel(CHARCOAL, 60));
        return;
    }
    kit.fascia(&BOARD, [vec2(-half, front), vec2(half, front)], CLEAR, high);
    for (index, pair) in around.windows(2).enumerate() {
        let [from, to] = [pair[0], pair[1]];
        kit.picture(from, to, CLEAR, high, BOARD.plain(), BOARD.paint());
        if index != 1 {
            // Its name once more on both sides, smaller.
            let (middle, along) = (0.5 * (from + to), (to - from).normalize());
            let long = 0.5 * Kit::name_wide(&BOARD, 0.72);
            let out = vec2(along.y, -along.x) * 0.015;
            let ends = [middle - along * long + out, middle + along * long + out];
            kit.printed_name(&BOARD, ends, CLEAR + 0.14, high - 0.14);
        }
    }
    // Its upper side lies a little lower than its edge.
    kit.level([-half, front, half, back], high - 0.3, 0.8, STEEL.aged(0.6));
    if kit.sees(0.3) {
        for (index, &a) in around.iter().enumerate() {
            let b = around[(index + 1) % 4];
            let out = out_of(a, b) * 0.12;
            kit.upright(b - out, a - out, high - 0.3, high, [0.6, 0.9], STEEL);
            kit.face([a, b, b - out, a - out].map(|it| vec3(it.x, high, it.y)), Vec3::Y, 1.0, enamel(CHARCOAL, 60));
        }
    }
    // The yard throws warm light up at it.
    let plates = Paint::new(look::PAINT, [214, 230, 250]).aged(0.05).with([70, 0, 0]);
    kit.ceiling([-half, front, half, back], CLEAR, 0.85, plates);
    ceiling(kit, half);
}

/// Plates with seams, and square lamps among them.
fn ceiling(kit: &mut Kit<'_>, half: f32) {
    let [front, back] = ROOF;
    let mut kit = kit.little();
    if kit.near() {
        let seam = enamel([178, 180, 182], 40);
        for index in 1..(2.0 * half / 0.9) as usize {
            let x = -half + 0.9 * index as f32;
            kit.ceiling([x - 0.012, front, x + 0.012, back], CLEAR - 0.004, 0.7, seam);
        }
    }
    for x in [-0.72, -0.24, 0.24, 0.72] {
        for z in [0.18, 0.5, 0.82] {
            let at = vec2(x * half, front + z * (back - front));
            kit.block_shaded(vec3(at.x - 0.36, CLEAR - 0.05, at.y - 0.36), vec3(at.x + 0.36, CLEAR, at.y + 0.36), STEEL, [0.6, 0.6], false);
            kit.ceiling([at.x - 0.32, at.y - 0.32, at.x + 0.32, at.y + 0.32], CLEAR - 0.052, 0.8, TUBE);
        }
    }
}

/// A raised strip with two columns and two pumps. One of these looks to each side.
fn island(kit: &mut Kit<'_>, x: f32, side: f32) {
    let ([from, to], half) = (ISLAND, 0.5 * WIDE);
    let kerb = Paint::new(look::CONCRETE, [172, 170, 163]).aged(0.5);
    kit.block_shaded(vec3(x - half, 0.0, from), vec3(x + half, KERB, to), kerb, [0.75, 0.85], false);
    kit.solid(vec3(x - half, 0.0, from), vec3(x + half, KERB, to), true);
    let ends = [from, to].map(|z| if z == from { [z - 0.006, z + 0.5] } else { [z - 0.5, z + 0.006] });
    for [a, b] in ends {
        // Its ends are striped, for whoever turns in too early.
        if kit.sees(0.3) {
            let edge = enamel(AMBER, 30).aged(0.5);
            kit.little().block(vec3(x - half - 0.006, 0.02, a), vec3(x + half + 0.006, KERB + 0.006, b), edge);
        }
    }
    let first = if side < 0.0 { 0 } else { 2 };
    for (index, z) in COLUMNS.into_iter().enumerate() {
        column(kit, vec3(x, KERB, z), first + index);
    }
    for (z, way) in PUMPS.into_iter().zip([-side, side]) {
        pump(kit, vec3(x, KERB, z), way * FRAC_PI_2);
    }
    // Oil for those who come out of the shop.
    kit.prop(Prop::OilRack, vec3(x, KERB, to - 0.32), 0.0);
    let mut kit = kit.little();
    hoop(&mut kit, vec3(x, KERB, from + 0.16));
    if kit.near() {
        extinguisher(&mut kit, vec3(x, KERB, 0.5 * (PUMPS[0] + PUMPS[1])));
    }
}

/// A pump that shows what somebody has just paid, with the name of the brand on both sides.
fn pump(kit: &mut Kit<'_>, foot: Vec3, turn: f32) {
    kit.prop(Prop::FuelPump, foot, turn);
    if !kit.sees(0.4) {
        return;
    }
    let mut kit = kit.at(foot, turn);
    let mut kit = kit.little();
    let shines = printed().with([PAGE, 2, 0]);
    kit.picture(vec2(0.441, 0.335), vec2(-0.359, 0.335), 1.305, 1.705, part(COUNTED), shines);
    kit.picture(vec2(0.374, 0.371), vec2(-0.266, 0.371), 1.82, 1.98, part(PLATE), printed());
    kit.picture(vec2(-0.266, -0.452), vec2(0.374, -0.452), 1.82, 1.98, part(PLATE), printed());
    kit.picture(vec2(-0.21, -0.408), vec2(0.31, -0.408), 1.22, 1.74, part(EMBLEM), printed());
}

fn column(kit: &mut Kit<'_>, foot: Vec3, index: usize) {
    let half = 0.2;
    let up = Vec3::Y * (CLEAR - foot.y);
    let corner = vec3(half, 0.0, half);
    kit.block_shaded(foot - corner, foot + corner + up, WHITE, [0.8, 0.6], false);
    kit.solid(foot - corner, foot + corner + up, false);
    if !kit.sees(0.4) {
        return;
    }
    let mut kit = kit.at(foot, 0.0);
    let mut kit = kit.little();
    let wide = half + 0.012;
    kit.block_shaded(vec3(-wide, 0.0, -wide), vec3(wide, 1.05, wide), enamel(CHARCOAL, 80), [0.75, 0.9], false);
    kit.block_shaded(vec3(-wide, 1.05, -wide), vec3(wide, 1.13, wide), enamel(AMBER, 80), [0.9, 0.9], false);
    // The number of the pump next to it, for the lanes and for the street.
    let (low, size) = (2.75, 0.52);
    kit.block_shaded(vec3(-0.28, low - 0.02, -0.25), vec3(0.28, low + size + 0.02, 0.25), enamel(CHARCOAL, 80), [0.7, 0.7], true);
    for turn in [0.0, PI] {
        let mut kit = kit.at(Vec3::ZERO, turn);
        kit.picture(vec2(-0.26, -0.256), vec2(0.26, -0.256), low, low + size, part(number(index)), printed());
        kit.picture(vec2(-0.19, -wide - 0.003), vec2(0.19, -wide - 0.003), 1.55, 1.74, part(FORBIDDEN), printed());
    }
}

/// A bent steel pipe that keeps cars off.
fn hoop(kit: &mut Kit<'_>, foot: Vec3) {
    if !kit.sees(0.6) {
        return;
    }
    let (half, high, bend) = (0.4, 0.72, 0.16);
    let mut line = vec![vec3(-half, 0.0, 0.0)];
    let steps = if kit.near() { 4 } else { 1 };
    for side in [-1.0f32, 1.0] {
        for step in 0..=steps {
            let angle = FRAC_PI_2 * step as f32 / steps as f32;
            let angle = if side < 0.0 { PI - angle } else { FRAC_PI_2 - angle };
            line.push(vec3(side * (half - bend) + bend * angle.cos(), high - bend + bend * angle.sin(), 0.0));
        }
    }
    line.push(vec3(half, 0.0, 0.0));
    let line: Vec<Vec3> = line.into_iter().map(|it| foot + it).collect();
    let sides = kit.sides(8);
    kit.tube(&line, &[0.04], sides, enamel(AMBER, 90).aged(0.3));
}

fn extinguisher(kit: &mut Kit<'_>, foot: Vec3) {
    let red = enamel(RED, 150);
    kit.lathe(foot, &[(0.07, 0.0), (0.08, 0.02), (0.08, 0.42), (0.06, 0.49), (0.02, 0.52)], 10, red);
    kit.lathe(foot + Vec3::Y * 0.52, &[(0.025, 0.0), (0.025, 0.05), (0.0, 0.055)], 6, enamel([30, 30, 32], 80));
    let hose = [vec3(0.02, 0.55, 0.0), vec3(0.1, 0.5, 0.02), vec3(0.11, 0.3, 0.03), vec3(0.1, 0.14, 0.03)].map(|it| foot + it);
    kit.tube(&hose, &[0.011], 5, enamel([26, 26, 28], 40));
}

/// The board at the street that says what a litre costs, under the torch.
fn pylon(kit: &mut Kit<'_>, foot: Vec3) {
    let (half, deep, low) = (0.84, 0.17, 1.15);
    let long = 4.0;
    let high = low + long;
    if !kit.sees(high) {
        return;
    }
    let mut kit = kit.at(foot, 0.0);
    kit.block_shaded(vec3(-half, -0.3, -deep), vec3(half, high + 0.08, deep), enamel(CHARCOAL, 110), [0.8, 1.0], false);
    kit.solid(vec3(-half, 0.0, -deep), vec3(half, high, deep), false);
    for turn in [0.0, PI] {
        let mut kit = kit.at(Vec3::ZERO, turn);
        let z = -deep - 0.01;
        kit.picture(vec2(-0.8, z), vec2(0.8, z), low, high, part(PRICES), printed());
    }
    if kit.sees(0.3) {
        for x in [-half - 0.02, half] {
            kit.little().block_shaded(vec3(x, low, -0.05), vec3(x + 0.02, high, 0.05), enamel(AMBER, 90), [0.8, 1.0], false);
        }
    }
}

/// Air for tyres and water for radiators, from a box on a post with a coiled hose.
fn compressor(kit: &mut Kit<'_>) {
    kit.block(vec3(-0.45, 0.0, -0.35), vec3(0.45, 0.1, 0.35), Paint::new(look::CONCRETE, [170, 168, 160]).aged(0.5));
    kit.block_shaded(vec3(-0.24, 0.1, -0.18), vec3(0.24, 1.3, 0.18), enamel(RED, 110), [0.7, 1.0], false);
    kit.block(vec3(-0.03, 1.3, -0.03), vec3(0.03, 2.55, 0.03), STEEL);
    for turn in [0.0, PI] {
        let mut kit = kit.at(Vec3::ZERO, turn);
        kit.picture(vec2(-0.55, -0.04), vec2(0.55, -0.04), 2.0, 2.55, part(AIR), printed());
    }
    if !kit.near() {
        return;
    }
    let mut kit = kit.little();
    let dial: Vec<Vec3> = (0..14).map(|it| Vec2::from_angle(it as f32 * PI / 7.0) * 0.09).map(|it| vec3(it.x, 1.12 + it.y, -0.186)).collect();
    kit.fan(&dial, Vec3::NEG_Z, 0.9, enamel([238, 238, 232], 150));
    kit.beam(vec3(0.0, 1.12, -0.19), vec3(0.05, 1.165, -0.19), 0.008, 0.008, enamel(RED, 60));
    // Three turns of hose on a hook, with its end hanging down.
    let mut hose = Vec::new();
    for step in 0..=36 {
        let angle = PI * step as f32 / 6.0;
        let wide = 0.17 + 0.004 * step as f32;
        hose.push(vec3(wide * angle.sin(), 0.78 + wide * angle.cos(), -0.2 - 0.0012 * step as f32));
    }
    hose.extend([vec3(0.24, 0.72, -0.25), vec3(0.27, 0.35, -0.26), vec3(0.3, 0.14, -0.3), vec3(0.42, 0.11, -0.33)]);
    kit.tube(&hose, &[0.012], 6, enamel([236, 170, 30], 70));
    kit.block(vec3(-0.2, 0.3, -0.19), vec3(-0.08, 0.42, -0.18), STEEL);
}

/// Small boards that say where one drives in and out.
fn ways(kit: &mut Kit<'_>, half: f32, level: f32) {
    for (x, cell) in [(2.25 - half, ENTRY), (half - 0.75, EXIT)] {
        let mut kit = kit.at(vec3(x, 0.0, level.max(0.7)), 0.0);
        let mut kit = kit.little();
        for x in [-0.42, 0.42] {
            kit.block(vec3(x - 0.02, 0.0, -0.02), vec3(x + 0.02, 1.02, 0.02), STEEL);
        }
        kit.block(vec3(-0.52, 0.72, -0.03), vec3(0.52, 0.98, 0.03), enamel(CHARCOAL, 80));
        for turn in [0.0, PI] {
            let mut kit = kit.at(Vec3::ZERO, turn);
            kit.picture(vec2(-0.5, -0.034), vec2(0.5, -0.034), 0.725, 0.975, part(cell), printed());
        }
    }
}

/// The lids over the pipes through which a truck fills the tanks.
fn tanks(kit: &mut Kit<'_>, half: f32) {
    if !kit.near() {
        return;
    }
    let mut kit = kit.little();
    for (index, colour) in [[40, 120, 70], [36, 92, 170], [226, 178, 34]].into_iter().enumerate() {
        let foot = vec3(1.2 - half + 0.75 * index as f32, 0.0, ROOF[1] + 0.75);
        kit.lathe(foot, &[(0.27, 0.0), (0.27, 0.025), (0.21, 0.03)], 16, enamel(colour, 60).aged(0.5));
        kit.lathe(foot, &[(0.21, 0.03), (0.2, 0.036), (0.0, 0.036)], 16, Paint::new(look::IRON, [92, 92, 94]).aged(0.5));
    }
}

/// Lines along the islands, arrows, and the drain around the roof.
fn lanes(kit: &mut Kit<'_>, half: f32, lane: f32, level: f32) {
    let ([from, to], aside) = (ISLAND, 0.5 * WIDE + 0.28);
    for side in [-1.0, 1.0] {
        for x in [lane - aside, lane + aside] {
            kit.stripe(vec2(side * x, from - 0.4), vec2(side * x, to + 0.4), 0.1, LINES);
        }
        for z in [level.max(ROOF[0]) + 0.3, ROOF[1] + 0.1] {
            // Rain runs off into it.
            let drain = Paint::new(look::IRON, [54, 54, 56]).aged(0.4);
            kit.stripe(vec2(side * (half - 0.3), z), vec2(0.0, z), 0.22, drain);
        }
    }
    let outer = 0.5 * (lane + 0.5 * WIDE + half);
    for (x, z) in [(0.0, 3.9), (0.0, 9.2), (-outer, 5.8), (outer, 5.8)] {
        arrow(kit, vec2(x, z));
    }
}

/// An arrow on the ground that points into the yard.
fn arrow(kit: &mut Kit<'_>, at: Vec2) {
    if kit.detail > Detail::Middle {
        return;
    }
    kit.stripe(at - vec2(0.0, 0.9), at + vec2(0.0, 0.25), 0.16, LINES);
    let tip = [vec2(-0.34, 0.25), vec2(0.34, 0.25), vec2(0.0, 1.0)].map(|it| vec3(at.x + it.x, 0.012, at.y + it.y));
    kit.little().tri(tip, Vec3::Y, 0.95, LINES);
}
