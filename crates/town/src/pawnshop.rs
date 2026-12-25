//! Gadai Jaya, a pawnshop in Macanraja: a shutter below a board that somebody has painted by
//! hand, a room for those who need money, and bars. Behind them, and wherever there is room, lies
//! what others have left here.
//!
//! x runs to the right as seen from the street, y up from the pavement, and z away from it.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use glam::{Vec2, Vec3, vec2, vec3};
use studio_core::Lamp;

use crate::inside::{Coat, Daylight, Gap, Hole, Light, Partition};
use crate::lettering::Hand;
use crate::masks::{disc, ribbon};
use crate::mesh::{Detail, Kit, Mesh, Paint, look};
use crate::{Lot, Prop};

/// The house from outside, and how thick its walls are.
const HOUSE: [f32; 4] = [-3.42, 1.70, 3.42, 10.70];
const THICK: f32 = 0.15;
const FLOOR: f32 = 0.12;
const TOP: f32 = 3.05;
/// The board over its front reaches up to there.
const HIGH: f32 = 4.75;
/// The hole that the shutter closes: from where to where, and how high.
const FRONT: [f32; 3] = [-2.95, 2.95, 2.62];
/// The counter: its two sides, how high it is, and the upper end of the bars on it.
const COUNTER: [f32; 2] = [5.55, 6.10];
const COUNTER_HIGH: f32 = 1.08;
const BARS: f32 = 2.36;
/// The gate in the bars beside it: from where to where.
const GATE: [f32; 2] = [1.55, 2.45];

const YELLOW: Paint = Paint::new(look::PLASTER, [206, 172, 92]).aged(0.5);
const CREAM: Paint = Paint::new(look::PLASTER, [220, 210, 184]).aged(0.3);
const GREEN: Paint = Paint::new(look::PLASTER, [82, 124, 104]).aged(0.35);
const TILE: Paint = Paint::new(look::FLOOR, [176, 168, 150]).aged(0.6);
const CONCRETE: Paint = Paint::new(look::CONCRETE, [146, 140, 130]).aged(0.6);
const WOOD: Paint = Paint::new(look::WOOD, [138, 94, 60]).aged(0.4);
const IRON: Paint = Paint::new(look::PAINT, [40, 72, 62]).with([90, 0, 0]).aged(0.5);
const STEEL: Paint = Paint::new(look::PAINT, [150, 152, 150]).with([160, 0, 0]).aged(0.4);
const SLATS: Paint = Paint::new(look::SHUTTER, [92, 122, 98]).aged(0.7);
const RED: Paint = Paint::new(look::PAINT, [184, 38, 30]).with([80, 0, 0]).aged(0.25);
const BLACK: Paint = Paint::new(look::PAINT, [32, 30, 30]).with([90, 0, 0]).aged(0.2);
const WHITE: Paint = Paint::new(look::PAINT, [236, 230, 214]).with([70, 0, 0]).aged(0.25);
const GOLD: Paint = Paint::new(look::PAINT, [222, 168, 52]).with([150, 0, 0]).aged(0.15);
const BLUE: Paint = Paint::new(look::PAINT, [38, 78, 132]).with([80, 0, 0]).aged(0.25);

const DAY: Daylight<'static> = Daylight { base: 0.27, grain: 0.8, holes: &[Hole { middle: vec3(0.0, 1.35, HOUSE[1] + 0.08), way: Vec3::Z, area: 7.0 }] };

pub fn pawnshop(kit: &mut Kit<'_>, lot: &Lot) {
    kit.furnished(|kit| all_of_it(kit, lot));
}

fn all_of_it(kit: &mut Kit<'_>, lot: &Lot) {
    kit.hook(vec3(HOUSE[0], TOP - 0.1, HOUSE[1]));
    kit.ramp(lot, -0.5 * lot.width, 0.5 * lot.width);
    kit.way_in(-1.6, 1.6);
    for place in [vec3(0.4, 2.70, 3.7), vec3(0.0, 2.70, 7.9)] {
        kit.glows(Lamp { starts: Lamp::STEADY, haze: 0.0, ..Lamp::new(place, Lamp::WHITE * 3.4, 5.6) });
    }
    kit.lamp(vec3(0.0, 4.95, 0.85), Lamp::WARM * 2.6, 4.5);
    house(kit, lot);
    counter(kit);
    // Nobody walks through what stands on the floor.
    kit.solid(vec3(2.72, FLOOR, 2.05), vec3(3.27, 2.0, 5.30), true);
    kit.solid(vec3(-3.27, FLOOR, 8.75), vec3(3.27, 2.2, 10.55), true);
    if !kit.sees(0.2) {
        return;
    }
    board(&mut kit.little());
    lamps(&mut kit.little());
    goods(kit);
    kept(kit);
}

/// The shutter: `open` goes from 0 for shut to 1. It moves, so it is no part of the building.
pub fn shutter(mesh: &mut Mesh, lot: &Lot, open: f32) {
    let mut kit = Kit::new(mesh, Detail::Near, vec3(lot.front.x, lot.level, lot.front.y), lot.into);
    let [left, right, high] = FRONT;
    let z = HOUSE[1] + 0.05;
    let low = FLOOR + (high - FLOOR - 0.10) * open.clamp(0.0, 1.0);
    kit.upright(vec2(left, z), vec2(right, z), low, high, [0.8, 0.7], SLATS);
    kit.upright(vec2(right, z + 0.02), vec2(left, z + 0.02), low, high, [0.25, 0.2], SLATS);
    kit.block_shaded(vec3(left, low, z - 0.02), vec3(right, low + 0.06, z + 0.04), STEEL, [0.7, 0.8], true);
}

/// What stops people while it is shut, from the lowest corner to the highest one.
pub const HOLE: [Vec3; 2] = [vec3(FRONT[0], FLOOR, HOUSE[1] + 0.02), vec3(FRONT[1], FRONT[2], HOUSE[1] + 0.12)];

fn house(kit: &mut Kit<'_>, lot: &Lot) {
    let [x0, z0, x1, z1] = HOUSE;
    let half = 0.5 * lot.width;
    kit.level([-half, 0.0, half, z0], 0.012, 0.9, CONCRETE);
    kit.block(vec3(x0, 0.0, z0 - 0.45), vec3(x1, FLOOR, z0), CONCRETE.shaded(1.05));
    kit.level([-half, z1, half, lot.depth], 0.006, 0.6, CONCRETE.shaded(0.8));
    let middle = 0.5 * THICK;
    let outer = Coat { low: GREEN.shaded(0.8).aged(0.7), edge: 0.85, high: YELLOW, light: Light::Open([0.65, 0.95]) };
    let inner = Coat { low: GREEN, edge: 1.25, high: CREAM, light: Light::Day(DAY) };
    let wall = Partition { from: Vec2::ZERO, to: Vec2::ZERO, low: 0.0, high: TOP + 0.25, thick: THICK, outer, inner, gaps: &[] };
    let front = [Gap { along: [FRONT[0] - x0, FRONT[1] - x0], up: [0.0, FRONT[2]] }];
    let plain = Coat { low: CREAM.shaded(0.8).aged(0.9), edge: 0.5, high: CREAM.shaded(0.9).aged(0.8), light: Light::Open([0.6, 0.9]) };
    kit.partition(&Partition { from: vec2(x0, z0 + middle), to: vec2(x1, z0 + middle), high: HIGH, gaps: &front, ..wall });
    kit.partition(&Partition { from: vec2(x1 - middle, z0 + THICK), to: vec2(x1 - middle, z1 - THICK), outer: plain, ..wall });
    kit.partition(&Partition { from: vec2(x1, z1 - middle), to: vec2(x0, z1 - middle), outer: plain, ..wall });
    kit.partition(&Partition { from: vec2(x0 + middle, z1 - THICK), to: vec2(x0 + middle, z0 + THICK), outer: plain, ..wall });
    kit.lit_level(HOUSE, FLOOR, false, DAY, TILE);
    kit.lit_level(HOUSE, TOP, true, DAY, CREAM.shaded(0.95));
    kit.flat([x0, z0 + THICK, x1, z1], TOP + 0.24, 0.0, CONCRETE.shaded(0.9).aged(0.9), CREAM.shaded(0.8));
    if kit.sees(0.2) {
        // A coping, a small roof of concrete over the shutter, and the box into which that rolls.
        kit.block_shaded(vec3(x0 - 0.05, HIGH, z0 - 0.07), vec3(x1 + 0.05, HIGH + 0.09, z0 + THICK + 0.07), CONCRETE.shaded(0.8), [0.9, 1.0], true);
        kit.block_shaded(vec3(x0, FRONT[2] + 0.12, z0 - 0.75), vec3(x1, FRONT[2] + 0.22, z0), CONCRETE, [0.7, 1.0], true);
        kit.block_shaded(vec3(FRONT[0], FRONT[2] - 0.26, z0 + THICK), vec3(FRONT[1], FRONT[2] + 0.05, z0 + THICK + 0.30), STEEL.shaded(0.7), [0.25, 0.2], true);
        for x in [FRONT[0], FRONT[1]] {
            kit.block(vec3(x - 0.03, FLOOR, z0 + 0.01), vec3(x + 0.03, FRONT[2], z0 + 0.11), STEEL.shaded(0.8));
        }
    }
}

/// The board, by somebody who paints them with a brush: what it is called, and what it takes.
fn board(kit: &mut Kit<'_>) {
    let (left, right, low, high, z) = (-3.20, 3.20, 3.08, 4.60, HOUSE[1] - 0.05);
    kit.block_shaded(vec3(left, low, z), vec3(right, high, z + 0.05), BLUE, [0.9, 1.0], true);
    let face = z - 0.003;
    kit.face([vec3(left + 0.06, low + 0.06, face), vec3(right - 0.06, low + 0.06, face), vec3(right - 0.06, high - 0.06, face), vec3(left + 0.06, high - 0.06, face)], Vec3::NEG_Z, 0.95, Paint { colour: [238, 206, 92], ..WHITE });
    let mut line = |text: &str, size: [f32; 2], y: f32, paint: Paint| {
        kit.centred(Hand::Brush, text, size, &|it| vec3(it.x, y + it.y, face - 0.004), Vec3::NEG_Z, paint);
    };
    line("GADAI JAYA", [0.92, 4.2], 3.78, RED);
    line("EMAS  -  MOTOR  -  ELEKTRONIK", [0.30, 4.0], 3.43, BLUE);
    line("cepat, aman, jujur", [0.22, 3.0], 3.20, BLACK);
    // On its left a ring with a stone, on its right a set of speakers, as he can draw them.
    let paints = [GOLD, GOLD];
    let ring: Vec<Vec2> = (0..=20).map(|it| vec2(-2.62, 3.72) + Vec2::from_angle(FRAC_PI_2 + it as f32 * TAU / 20.0) * 0.27).collect();
    ribbon(kit, &ring, &[0.085], [face - 0.008, 0.004], paints);
    let stone = [vec2(-2.62, 3.95), vec2(-2.46, 4.10), vec2(-2.52, 4.24), vec2(-2.72, 4.24), vec2(-2.78, 4.10)];
    kit.fan(&stone.map(|it| it.extend(face - 0.012)), Vec3::NEG_Z, 0.95, Paint { colour: [96, 170, 206], ..WHITE });
    kit.face([vec2(2.36, 3.42), vec2(2.86, 3.42), vec2(2.86, 4.26), vec2(2.36, 4.26)].map(|it| it.extend(face - 0.004)), Vec3::NEG_Z, 0.95, BLACK);
    for (y, size) in [(3.66, 0.19), (4.05, 0.13)] {
        disc(kit, vec2(2.61, y), Vec2::splat(size), [face - 0.008, 0.002], [Paint { colour: [150, 146, 140], ..WHITE }; 2]);
        disc(kit, vec2(2.61, y), Vec2::splat(0.45 * size), [face - 0.012, 0.002], [BLACK; 2]);
    }
    if !kit.near() {
        return;
    }
    // Beside the shutter: when somebody is here, and what one has to bring.
    let x = -3.18;
    kit.block(vec3(x - 0.19, 1.42, HOUSE[1] - 0.012), vec3(x + 0.19, 1.98, HOUSE[1]), WHITE);
    for (text, size, y, paint) in [("BUKA", 0.105, 1.86, RED), ("08.00 - 20.00", 0.052, 1.78, BLACK), ("bawa KTP", 0.060, 1.66, BLACK), ("barang curian", 0.046, 1.56, BLACK), ("DITOLAK", 0.066, 1.48, RED)] {
        kit.centred(Hand::Marker, text, [size, 0.34], &|it| vec3(x + it.x, y + it.y, HOUSE[1] - 0.015), Vec3::NEG_Z, paint);
    }
}

/// Two tubes on the ceiling, and a lamp on a bent arm over the board.
fn lamps(kit: &mut Kit<'_>) {
    let light = Paint::new(look::LAMP, [236, 246, 255]).with([1, 0, 0]);
    for (x, z) in [(0.4, 3.7), (0.0, 7.9)] {
        kit.block_shaded(vec3(x - 0.62, TOP - 0.07, z - 0.035), vec3(x + 0.62, TOP - 0.01, z + 0.035), WHITE, [0.4, 0.4], true);
        kit.tube(&[vec3(x - 0.58, TOP - 0.10, z), vec3(x + 0.58, TOP - 0.10, z)], &[0.015], 8, light);
    }
    let front = HOUSE[1];
    kit.tube(&[vec3(0.0, HIGH - 0.05, front), vec3(0.0, HIGH + 0.30, front - 0.10), vec3(0.0, HIGH + 0.34, front - 0.55), vec3(0.0, HIGH + 0.24, front - 0.82)], &[0.016], 6, STEEL);
    kit.lathe(vec3(0.0, HIGH + 0.10, front - 0.85), &[(0.17, 0.0), (0.12, 0.08), (0.03, 0.14), (0.0, 0.145)], 14, IRON);
    crate::masks::ball(kit, vec3(0.0, HIGH + 0.10, front - 0.85), 0.05, Paint::new(look::LAMP, [255, 206, 140]));
}

/// The counter with its bars, a gate beside it that stands ajar, and a pane with gold below it.
fn counter(kit: &mut Kit<'_>) {
    let (left, right) = (HOUSE[0] + THICK, HOUSE[2] - THICK);
    let [near, far] = COUNTER;
    let top = FLOOR + COUNTER_HIGH;
    kit.block_shaded(vec3(left, FLOOR, near), vec3(GATE[0], top - 0.04, far), WOOD.shaded(0.85), [0.3, 0.4], false);
    kit.block_shaded(vec3(left, top - 0.04, near - 0.05), vec3(GATE[0] + 0.03, top, far + 0.04), WOOD, [0.35, 0.45], true);
    kit.solid(vec3(left, FLOOR, near - 0.05), vec3(GATE[0], 2.4, far), false);
    kit.solid(vec3(GATE[1], FLOOR, near), vec3(right, 2.4, near + 0.06), false);
    kit.solid(vec3(GATE[1] - 0.07, FLOOR, near + 0.15), vec3(GATE[1] + 0.02, BARS, near + 0.95), false);
    if !kit.sees(0.2) {
        return;
    }
    let z = near + 0.10;
    let mut kit = kit.in_shade(0.45);
    let bars = |kit: &mut Kit<'_>, from: f32, to: f32, low: f32| {
        for y in [low + 0.02, 0.5 * (low + BARS), BARS] {
            kit.beam(vec3(from, y, z), vec3(to, y, z), 0.03, 0.03, IRON);
        }
        let count = ((to - from) / 0.115).round().max(1.0) as usize;
        for bar in 0..=count {
            let x = from + (to - from) * bar as f32 / count as f32;
            kit.tube(&[vec3(x, low, z), vec3(x, BARS, z)], &[0.008], 6, IRON);
        }
    };
    // There is a hole to push things through.
    let hatch = [-0.75, 0.15];
    bars(&mut kit, left, hatch[0], top);
    bars(&mut kit, hatch[1], GATE[0], top);
    bars(&mut kit, hatch[0], hatch[1], top + 0.42);
    for x in hatch {
        kit.beam(vec3(x, top, z), vec3(x, BARS, z), 0.035, 0.035, IRON);
    }
    for x in [GATE[0], GATE[1], right - 0.02] {
        kit.beam(vec3(x, FLOOR, z), vec3(x, TOP, z), 0.05, 0.05, IRON);
    }
    bars(&mut kit, GATE[1], right - 0.02, FLOOR);
    kit.beam(vec3(left, BARS + 0.02, z), vec3(right, BARS + 0.02, z), 0.05, 0.05, IRON);
    // The leaf of the gate stands open to the back.
    let mut leaf = kit.at(vec3(GATE[1] - 0.03, FLOOR, z + 0.03), -FRAC_PI_2 + 0.12);
    let (wide, high) = (GATE[1] - GATE[0] - 0.08, BARS - FLOOR - 0.06);
    for y in [0.03, 0.95, high] {
        leaf.beam(vec3(0.0, y, 0.0), vec3(wide, y, 0.0), 0.03, 0.03, IRON);
    }
    for bar in 0..=6 {
        let x = wide * bar as f32 / 6.0;
        leaf.tube(&[vec3(x, 0.03, 0.0), vec3(x, high, 0.0)], &[0.008], 6, IRON);
    }
    if !kit.near() {
        return;
    }
    let mut kit = kit.little();
    // Rings on black velvet, below glass, a pair of scales, and the book.
    let tray = vec3(-2.35, top, near + 0.32);
    kit.block(tray + vec3(-0.34, 0.0, -0.16), tray + vec3(0.34, 0.02, 0.16), Paint::new(look::CLOTH, [36, 30, 44]));
    for ring in 0..15 {
        let at = tray + vec3(-0.27 + 0.135 * (ring % 5) as f32, 0.034, -0.09 + 0.09 * (ring / 5) as f32);
        let circle: Vec<Vec3> = (0..=8).map(|it| Vec2::from_angle(it as f32 * TAU / 8.0) * 0.012).map(|it| at + vec3(it.x, it.y, 0.0)).collect();
        kit.tube(&circle, &[0.0022], 5, GOLD);
    }
    let around = [vec2(-0.36, -0.18), vec2(0.36, -0.18), vec2(0.36, 0.18), vec2(-0.36, 0.18)].map(|it| vec2(tray.x, tray.z) + it);
    for side in 0..4 {
        kit.pane(around[side], around[(side + 1) % 4], top, top + 0.14, 0.8, crate::store::GLASS);
    }
    kit.glass(around.map(|it| vec3(it.x, top + 0.14, it.y)), Vec3::Y, 0.8, crate::store::GLASS);
    let scales = vec3(-1.35, top, near + 0.36);
    kit.lathe(scales, &[(0.07, 0.0), (0.07, 0.012), (0.012, 0.03), (0.010, 0.24), (0.0, 0.245)], 12, GOLD);
    kit.tube(&[scales + vec3(-0.15, 0.225, 0.0), scales + vec3(0.15, 0.235, 0.0)], &[0.005], 6, GOLD);
    for side in [-0.15, 0.15] {
        let head = scales + vec3(side, 0.23, 0.0);
        let dish = scales + vec3(side, 0.07 + 0.1 * side, 0.0);
        for turn in 0..3 {
            let way = Vec2::from_angle(turn as f32 * TAU / 3.0) * 0.055;
            kit.tube(&[head, dish + vec3(way.x, 0.012, way.y)], &[0.0012], 3, GOLD);
        }
        kit.lathe(dish, &[(0.0, 0.0), (0.04, 0.002), (0.060, 0.014)], 12, GOLD);
    }
    kit.block(vec3(0.42, top, near + 0.20), vec3(0.74, top + 0.035, near + 0.44), Paint::new(look::CLOTH, [112, 32, 36]).aged(0.5));
    kit.block(vec3(0.45, top + 0.035, near + 0.22), vec3(0.72, top + 0.040, near + 0.42), WHITE);
    kit.prop(Prop::CashRegister, vec3(1.08, top, near + 0.33), 0.0);
    kit.prop(Prop::Thermos, vec3(-0.92, top, near + 0.40), 1.0);
}

/// A rack of iron with boards: from its left lower corner in front, how wide, deep and high it
/// is, and the heights of its boards. It looks to -z.
fn rack(kit: &mut Kit<'_>, [wide, deep]: [f32; 2], high: f32, boards: &[f32]) {
    let mut kit = kit.in_shade(0.5);
    for x in [0.02, wide - 0.02] {
        for z in [0.02, deep - 0.02] {
            kit.beam(vec3(x, 0.0, z), vec3(x, high, z), 0.035, 0.035, STEEL.shaded(0.8));
        }
    }
    for y in boards {
        kit.block_shaded(vec3(0.0, y - 0.025, 0.0), vec3(wide, *y, deep), WOOD.shaded(0.95), [0.7, 0.8], true);
    }
}

/// A price on a string.
fn price(kit: &mut Kit<'_>, at: Vec3, text: &str) {
    if !kit.near() {
        return;
    }
    let mut kit = kit.little();
    let paper = Paint { colour: [250, 232, 120], ..WHITE };
    kit.face([vec3(-0.07, -0.035, 0.0), vec3(0.07, -0.035, 0.0), vec3(0.07, 0.035, 0.0), vec3(-0.07, 0.035, 0.0)].map(|it| at + it), Vec3::NEG_Z, 0.5, paper);
    kit.centred(Hand::Marker, text, [0.062, 0.12], &|it| at + vec3(it.x, it.y - 0.02, -0.002), Vec3::NEG_Z, RED);
}

/// What is for sale on this side of the bars: a rack along the right wall, a shelf and
/// instruments on the left one. The floor below them is free.
fn goods(kit: &mut Kit<'_>) {
    let wall = HOUSE[2] - THICK;
    // Its frame: x runs along the wall away from the street, and what stands in it looks into the room.
    let mut right = kit.at(vec3(wall - 0.52, FLOOR, 5.28), FRAC_PI_2);
    let boards = [0.28, 0.86, 1.36, 1.84];
    rack(&mut right, [3.2, 0.50], 1.95, &boards);
    let mut put = |prop: Prop, x: f32, shelf: usize, turn: f32, cost: &str| {
        right.prop_shaded(prop, vec3(x, boards[shelf], 0.27), PI + turn, 0.36);
        price(&mut right, vec3(x + 0.05, boards[shelf] - 0.012, -0.006), cost);
    };
    put(Prop::OldTelevision, 0.55, 0, 0.0, "150");
    put(Prop::Television, 1.45, 0, 0.1, "400");
    put(Prop::Generator, 2.55, 0, -0.06, "900");
    put(Prop::Boombox, 0.50, 1, 0.05, "275");
    put(Prop::Laptop, 1.25, 1, -0.1, "850");
    put(Prop::Laptop, 1.85, 1, 0.12, "700");
    put(Prop::RiceCooker, 2.50, 1, 0.3, "90");
    put(Prop::Camera, 0.35, 2, 0.1, "320");
    put(Prop::Camera, 0.75, 2, -0.2, "250");
    put(Prop::CassettePlayer, 1.20, 2, 0.0, "60");
    put(Prop::Drill, 1.80, 2, FRAC_PI_2, "180");
    put(Prop::AlarmClock, 2.30, 2, 0.15, "25");
    put(Prop::AlarmClock, 2.55, 2, -0.1, "25");
    put(Prop::Torch, 2.85, 2, 0.4, "20");
    put(Prop::Suitcase, 0.60, 3, 0.05, "75");
    put(Prop::Suitcase, 1.45, 3, -0.04, "75");
    // The left wall: a shelf at the height of a head, and what hangs below it.
    let wall = HOUSE[0] + THICK;
    let mut left = kit.at(vec3(wall, 0.0, 2.25), -FRAC_PI_2);
    // Here x runs along the wall away from the street, and -z points into it, so all is turned.
    let shelf = 2.02;
    left.block_shaded(vec3(0.0, shelf - 0.03, -0.32), vec3(2.95, shelf, 0.0), WOOD, [0.35, 0.4], true);
    for x in [0.3, 1.3, 2.3] {
        left.little().beam(vec3(x, shelf - 0.28, -0.01), vec3(x, shelf - 0.03, -0.26), 0.02, 0.03, IRON);
    }
    for (prop, x, turn) in [(Prop::Boombox, 0.45, 0.05), (Prop::CassettePlayer, 1.05, -0.1), (Prop::AlarmClock, 1.42, 0.2), (Prop::Camera, 1.75, 0.0), (Prop::Television, 2.25, 0.08)] {
        left.prop_shaded(prop, vec3(x, shelf, -0.17), PI + turn, 0.38);
    }
    if left.near() {
        for (x, lean, cost) in [(2.08, 0.10, "110"), (2.46, -0.06, "95"), (2.82, 0.04, "120")] {
            let mut nail = left.at(vec3(x, 1.02, -0.06), PI + lean);
            nail.prop_shaded(Prop::Ukulele, Vec3::ZERO, 0.0, 0.36);
            price(&mut left, vec3(x + 0.02, 0.97, -0.07), cost);
        }
    }
}

/// What is kept behind the bars until somebody comes back for it, and a safe.
fn kept(kit: &mut Kit<'_>) {
    let mut back = kit.at(vec3(HOUSE[0] + THICK, FLOOR, 9.95), 0.0);
    let boards = [0.12, 0.66, 1.18, 1.68, 2.14];
    let wide = HOUSE[2] - HOUSE[0] - 2.0 * THICK;
    rack(&mut back, [wide, 0.58], 2.3, &boards);
    let mut put = |prop: Prop, x: f32, shelf: usize, turn: f32| back.prop_shaded(prop, vec3(x, boards[shelf], 0.30), PI + turn, 0.30);
    for (prop, x, shelf, turn) in [
        (Prop::Television, 0.45, 0, 0.1),
        (Prop::OldTelevision, 1.15, 0, -0.1),
        (Prop::Television, 1.95, 0, 0.0),
        (Prop::Suitcase, 2.75, 0, 0.05),
        (Prop::OldTelevision, 3.60, 0, 0.1),
        (Prop::Boombox, 0.50, 1, 0.0),
        (Prop::Laptop, 1.30, 1, 0.1),
        (Prop::RiceCooker, 1.90, 1, 0.2),
        (Prop::RiceCooker, 2.35, 1, -0.3),
        (Prop::Boombox, 3.05, 1, 0.0),
        (Prop::Camera, 3.80, 1, 0.2),
        (Prop::Drill, 0.45, 2, FRAC_PI_2),
        (Prop::Drill, 0.95, 2, 1.8),
        (Prop::CassettePlayer, 1.50, 2, 0.0),
        (Prop::Laptop, 2.20, 2, -0.1),
        (Prop::Laptop, 2.85, 2, 0.15),
        (Prop::AlarmClock, 3.40, 2, 0.0),
        (Prop::Camera, 3.75, 2, -0.1),
        (Prop::Suitcase, 0.75, 3, 0.0),
        (Prop::Suitcase, 1.60, 3, 0.1),
        (Prop::Thermos, 2.25, 3, 0.0),
        (Prop::EnamelPot, 2.70, 3, 0.0),
        (Prop::CassettePlayer, 3.30, 3, 0.1),
    ] {
        put(prop, x, shelf, turn);
    }
    // The safe, as heavy as two men, and a fan for whoever sits here all day.
    let mut safe = kit.at(vec3(2.62, FLOOR, 9.10), 0.0);
    let mut safe = safe.in_shade(0.35);
    let green = Paint::new(look::PAINT, [52, 66, 58]).with([80, 0, 0]).aged(0.5);
    safe.block(vec3(-0.40, 0.05, -0.34), vec3(0.40, 1.25, 0.34), green);
    safe.block(vec3(-0.34, 0.12, -0.36), vec3(0.34, 1.18, -0.34), green.shaded(1.2));
    if safe.near() {
        let mut safe = safe.little();
        disc(&mut safe, vec2(-0.14, 0.72), Vec2::splat(0.055), [-0.40, 0.04], [STEEL, STEEL]);
        let hub = vec3(0.10, 0.72, -0.41);
        for spoke in 0..3 {
            let way = Vec2::from_angle(0.5 + spoke as f32 * TAU / 3.0) * 0.10;
            safe.tube(&[hub, hub + vec3(way.x, way.y, 0.0)], &[0.010], 6, STEEL);
        }
        safe.tube(&[hub, hub + Vec3::Z * 0.05], &[0.018], 8, STEEL);
    }
    kit.prop_shaded(Prop::Fan, vec3(-2.85, FLOOR, 9.25), 0.5, 0.4);
    kit.prop_shaded(Prop::WhiteChair, vec3(0.95, FLOOR, 7.05), PI + 0.5, 0.4);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::inside::ways::Ways;
    use crate::tests::some_lot;
    use studio_core::BuildingKind;

    #[test]
    fn one_gets_to_the_counter_behind_it_and_to_the_place_for_loudspeakers() {
        let lot = Lot { front: Vec2::ZERO, into: vec2(0.0, 1.0), level: 0.0, ..some_lot(BuildingKind::Pawnshop, 1) };
        let mut mesh = Mesh::default();
        pawnshop(&mut Kit::new(&mut mesh, Detail::Far, Vec3::ZERO, lot.into), &lot);
        // Seen along z, x runs to the other side than in the world.
        let at = |x: f32, z: f32| vec2(-x, z);
        let ways = Ways::new(&mesh, [vec2(-4.0, -1.0), vec2(4.0, 11.0)], at(0.0, 0.5), 0.28);
        for (name, place) in [("counter", at(-0.3, 5.0)), ("behind it", at(-0.3, 6.75)), ("speakers", at(-2.3, 3.4))] {
            assert!(ways.get_to(place), "{name}\n{}", ways.plan());
        }
        // Two of them, 0.8 m wide and deep, have room beside each other.
        for (x, z) in [(-2.95, 2.4), (-2.95, 3.9), (-2.4, 2.4), (-2.4, 3.9)] {
            assert!(ways.get_to(at(x, z)), "{x} {z}\n{}", ways.plan());
        }
    }

    #[test]
    fn the_shutter_closes_its_hole() {
        let lot = Lot { front: Vec2::ZERO, into: vec2(0.0, 1.0), level: 0.0, ..some_lot(BuildingKind::Pawnshop, 1) };
        let low = |open: f32| {
            let mut mesh = Mesh::default();
            shutter(&mut mesh, &lot, open);
            mesh.bounds().0.y
        };
        assert!((low(0.0) - HOLE[0].y).abs() < 0.01 && low(1.0) > 2.3);
    }
}
