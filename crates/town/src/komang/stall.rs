//! What stands in her warung: the counter with the dishes of the day behind glass, the stove
//! where she cooks, and tables with plastic stools.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use glam::{Vec2, Vec3, vec2, vec3};

use super::{BLACK, COUNTER, DAY, DOORWAY, FLOOR, GREEN, HATCH, HOUSE, PLANK, RED, STEEL, THICK, TOP, WHITE, YELLOW};
use crate::Prop;
use crate::dice::Dice;
use crate::lettering::Hand;
use crate::mesh::{Kit, Paint, look};
use crate::props::Dye;

/// The glass case on the counter.
const CASE: [f32; 4] = [1.35, 5.10, 3.55, 5.58];
const CASE_TOP: f32 = 1.64;
const SHELF: f32 = 1.32;
/// The part of the counter that runs into the house. She stands behind it.
const ASIDE: [f32; 4] = [1.0, 5.68, 1.5, 8.1];
/// The table with the stove along the right wall, and how high it is.
const KITCHEN: [f32; 4] = [4.02, 6.5, 4.66, 9.3];
const STOVE: f32 = FLOOR + 0.68;
/// The middles of the tables. The last one stands on the terrace.
pub(super) const TABLES: [Vec2; 3] = [vec2(-2.15, 7.1), vec2(-2.15, 9.75), vec2(-1.95, 4.05)];
const TABLE: [f32; 3] = [0.62, 1.20, 0.75];
/// From the middle of a table to that of a stool: aside and along.
const SEAT: Vec2 = vec2(0.77, 0.30);

const TILED: Paint = Paint::new(look::PAINT, [212, 214, 206]).with([150, 0, 0]).aged(0.45);
const GLASS: Paint = Paint::new(look::PAINT, [196, 214, 208]).with([245, 0, 0]).aged(0.0);
const ENAMEL: Paint = Paint::new(look::PAINT, [232, 232, 226]).with([190, 0, 0]).aged(0.1);
const TEAK: Paint = Paint::new(look::WOOD, [140, 92, 54]).aged(0.4);

/// How bright it is there, for what looks up.
fn day(place: Vec3) -> f32 {
    DAY.at(place, Vec3::Y).max(0.12)
}

pub(super) fn stall(kit: &mut Kit<'_>) {
    counter(kit);
    case(kit);
    cooking(kit);
    behind(kit);
    altar(&mut kit.at(vec3(4.36, 2.02, 11.10), 0.0));
    for (index, table) in TABLES.into_iter().enumerate() {
        set(kit, table, index);
    }
    on_the_walls(kit);
    curtain(kit);
}

fn counter(kit: &mut Kit<'_>) {
    let mut kit = kit.in_shade(0.55);
    let [x0, x1] = HATCH;
    let slab = |kit: &mut Kit<'_>, [a, b, c, d]: [f32; 4]| kit.block_shaded(vec3(a, COUNTER - 0.045, b), vec3(c, COUNTER, d), TEAK.shaded(1.1), [0.9, 1.0], true);
    slab(&mut kit, [x0 - 0.04, 4.95, x1 + 0.04, ASIDE[1]]);
    slab(&mut kit, [ASIDE[0] - 0.02, ASIDE[1], ASIDE[2] + 0.03, ASIDE[3] + 0.03]);
    // Cupboards below it, whose doors nobody shuts.
    kit.block(vec3(x0, FLOOR, 5.0 + THICK), vec3(x1, COUNTER - 0.045, 5.60), PLANK.shaded(0.8));
    kit.block(vec3(ASIDE[0], FLOOR, ASIDE[1]), vec3(ASIDE[2], COUNTER - 0.045, ASIDE[3]), super::TURQUOISE.shaded(0.9));
    kit.solid(vec3(x0 - 0.04, FLOOR, 4.97), vec3(x1, COUNTER, ASIDE[1]), true);
    kit.solid(vec3(ASIDE[0], FLOOR, ASIDE[1]), vec3(ASIDE[2], COUNTER, ASIDE[3]), true);
    if !kit.near() {
        return;
    }
    let mut kit = kit.little();
    // What she needs at hand: a thermos, glasses upside down on a tray, jars of sugar and
    // coffee, and the tin with the money.
    kit.prop(Prop::Thermos, vec3(1.27, COUNTER, 5.98), 1.9);
    let tray = vec3(1.25, COUNTER, 6.42);
    kit.block(tray + vec3(-0.17, 0.0, -0.20), tray + vec3(0.17, 0.012, 0.20), STEEL);
    for glass in 0..12 {
        let at = tray + vec3(-0.11 + 0.11 * (glass % 3) as f32, 0.012, -0.15 + 0.10 * (glass / 3) as f32);
        kit.lathe(at, &[(0.036, 0.0), (0.029, 0.10), (0.0, 0.101)], 12, GLASS);
    }
    for (z, inside) in [(6.80, [238, 234, 224]), (6.95, [58, 38, 26]), (7.10, [176, 118, 58])] {
        let at = vec3(1.36, COUNTER, z);
        kit.lathe(at, &[(0.055, 0.0), (0.058, 0.09), (0.0, 0.091)], 14, Paint { colour: inside, ..GLASS });
        kit.lathe(at + Vec3::Y * 0.09, &[(0.058, 0.0), (0.050, 0.035)], 14, GLASS);
        kit.lathe(at + Vec3::Y * 0.125, &[(0.054, 0.0), (0.054, 0.022), (0.0, 0.024)], 14, RED);
    }
    let tin = vec3(1.22, COUNTER, 7.72);
    kit.block(tin + vec3(-0.13, 0.0, -0.17), tin + vec3(0.13, 0.12, 0.17), Paint { colour: [52, 92, 138], ..RED });
    kit.block(tin + vec3(-0.135, 0.12, -0.175), tin + vec3(0.135, 0.135, 0.175), STEEL);
    // A notebook for those who pay later.
    kit.block(vec3(1.10, COUNTER, 7.24), vec3(1.29, COUNTER + 0.015, 7.48), Paint::new(look::CLOTH, [132, 34, 40]));
    sachets(&mut kit);
}

/// Strips of coffee, shampoo and detergent in small bags, which hang from a wire.
fn sachets(kit: &mut Kit<'_>) {
    let (z0, z1, high, x) = (5.35, 8.0, 2.28, 1.12);
    kit.tube(&[vec3(x, high, z0), vec3(x, high - 0.03, 0.5 * (z0 + z1)), vec3(x, high, z1)], &[0.0025], 4, STEEL);
    for z in [z0, z1] {
        kit.tube(&[vec3(x, high, z), vec3(x, TOP, z)], &[0.003], 4, STEEL);
    }
    let colours = [[188, 40, 34], [46, 104, 62], [232, 176, 44], [54, 96, 168], [122, 70, 42], [206, 84, 130], [40, 40, 44], [220, 220, 214]];
    let mut dice = Dice::new(31);
    for strip in 0..13 {
        let z = z0 + 0.16 + 0.19 * strip as f32;
        let colour = colours[(strip * 5 + 2) % colours.len()];
        let paint = Paint::new(look::PAINT, colour).with([170, 0, 0]).aged(0.05);
        let bags = 4 + (strip * 7) % 4;
        let lean = dice.range(-0.12, 0.12);
        for bag in 0..bags {
            let y = high - 0.03 - 0.092 * bag as f32;
            let deep = 0.004 + 0.02 * dice.range(0.0, 1.0);
            let corner = |side: f32, down: f32, out: f32| vec3(x + out + lean * (high - y), y - down, z + side);
            for way in [1.0, -1.0] {
                let bulge = way * 0.007 + deep;
                kit.face([corner(-0.036, 0.0, deep), corner(0.036, 0.0, deep), corner(0.036, 0.044, bulge), corner(-0.036, 0.044, bulge)], Vec3::X * way, 0.8, paint);
                kit.face([corner(-0.036, 0.044, bulge), corner(0.036, 0.044, bulge), corner(0.036, 0.088, deep), corner(-0.036, 0.088, deep)], Vec3::X * way, 0.8, paint.shaded(0.8));
                kit.face([corner(-0.020, 0.030, bulge + way * 0.001), corner(0.020, 0.030, bulge + way * 0.001), corner(0.020, 0.052, bulge + way * 0.001), corner(-0.020, 0.052, bulge + way * 0.001)], Vec3::X * way, 0.8, WHITE);
            }
        }
    }
}

/// The case, in which the dishes of the day stand on two shelves.
fn case(kit: &mut Kit<'_>) {
    let [x0, z0, x1, z1] = CASE;
    let mut kit = kit.in_shade(0.6);
    let steel = STEEL.shaded(0.85);
    for x in [x0, 0.5 * (x0 + x1), x1] {
        for z in [z0, z1] {
            kit.block(vec3(x - 0.011, COUNTER, z - 0.011), vec3(x + 0.011, CASE_TOP, z + 0.011), steel);
        }
    }
    for y in [COUNTER + 0.012, SHELF, CASE_TOP] {
        for (a, b) in [(vec2(x0, z0), vec2(x1, z0)), (vec2(x0, z1), vec2(x1, z1)), (vec2(x0, z0), vec2(x0, z1)), (vec2(x1, z0), vec2(x1, z1))] {
            kit.beam(vec3(a.x, y, a.y), vec3(b.x, y, b.y), 0.022, 0.022, steel);
        }
    }
    kit.solid(vec3(x0, COUNTER, z0), vec3(x1, CASE_TOP, z1), true);
    let pane = Paint::new(look::PAINT, [170, 196, 190]).with([255, 0, 0]).aged(0.0);
    let around = [vec2(x0, z0), vec2(x1, z0), vec2(x1, z1), vec2(x0, z1)];
    for side in [0, 1, 3] {
        kit.pane(around[side], around[(side + 1) % 4], COUNTER, CASE_TOP, 0.8, pane);
    }
    kit.block_shaded(vec3(x0, CASE_TOP, z0), vec3(x1, CASE_TOP + 0.012, z1), Paint { colour: [150, 164, 160], ..pane }, [0.8, 1.0], true);
    kit.block_shaded(vec3(x0 + 0.01, SHELF - 0.006, z0 + 0.01), vec3(x1 - 0.01, SHELF, z1 - 0.01), ENAMEL, [0.7, 0.8], true);
    kit.level([x0, z0, x1, z1], COUNTER + 0.003, 0.7, ENAMEL.shaded(0.95));
    if !kit.sees(0.2) {
        return;
    }
    let mut kit = kit.little();
    // Small lamps make everything look fresh.
    kit.tube(&[vec3(x0 + 0.1, CASE_TOP - 0.025, z0 + 0.05), vec3(x1 - 0.1, CASE_TOP - 0.025, z0 + 0.05)], &[0.010], 6, Paint::new(look::LAMP, [255, 226, 176]));
    let dishes = [Food::Chicken, Food::Greens, Food::Eggs, Food::Tofu, Food::Noodles, Food::Fish, Food::Tempe, Food::Sambal, Food::Skewers, Food::Rice];
    for (index, food) in dishes.into_iter().enumerate() {
        let (column, row) = (index % 5, index / 5);
        let x = x0 + 0.23 + 0.435 * column as f32;
        let y = if row == 0 { SHELF } else { COUNTER + 0.004 };
        dish(&mut kit.at(vec3(x, y, 0.5 * (z0 + z1)), 0.7 * index as f32), food);
    }
    if !kit.near() {
        return;
    }
    let mut line = |text: &str, size: f32, x: f32, paint: Paint| {
        kit.centred(Hand::Heavy, text, [size, 1.0], &|it| vec3(x + it.x, SHELF - 0.075 + it.y, z0 - 0.013), Vec3::NEG_Z, paint);
    };
    line("NASI CAMPUR", 0.075, x0 + 0.55, RED);
    line("AYAM - IKAN - SAYUR", 0.060, x1 - 0.55, GREEN);
}

#[derive(Clone, Copy, PartialEq)]
enum Food {
    Chicken,
    Greens,
    Eggs,
    Tofu,
    Noodles,
    Fish,
    Tempe,
    Sambal,
    Skewers,
    Rice,
}

/// A plate or a bowl of enamel with something good on it.
fn dish(kit: &mut Kit<'_>, food: Food) {
    let bowl = matches!(food, Food::Sambal | Food::Greens | Food::Rice);
    let (wide, high) = if bowl { (0.145, 0.075) } else { (0.175, 0.026) };
    let sides = kit.sides(20);
    kit.lathe(Vec3::ZERO, &[(0.0, 0.002), (0.6 * wide, 0.0), (0.92 * wide, high), (wide, high + 0.003), (0.90 * wide, high), (0.56 * wide, 0.008), (0.0, 0.008)], sides, ENAMEL);
    kit.lathe(Vec3::Y * 0.001, &[(0.985 * wide, high), (wide + 0.002, high + 0.004), (0.955 * wide, high + 0.003)], sides, Paint { colour: [42, 72, 140], ..ENAMEL });
    let food_paint = |colour: [u8; 3], gloss: u8| Paint::new(look::PAINT, colour).with([gloss, 0, 0]).aged(0.15);
    let mut dice = Dice::new(food as u32 + 5);
    let heap = |dice: &mut Dice, index: usize, count: usize, reach: f32| {
        // Most of them lie at the edge, and fewer on top of them.
        let ring = if index * 5 < count * 3 { 0 } else if index * 9 < count * 8 { 1 } else { 2 };
        let turn = index as f32 * 2.399 + dice.range(-0.2, 0.2);
        let out = reach * [0.80, 0.42, 0.05][ring];
        vec3(out * turn.cos(), 0.030 + 0.030 * ring as f32, out * turn.sin())
    };
    match food {
        Food::Chicken | Food::Eggs => {
            let (count, colour, gloss) = if food == Food::Chicken { (12, [150, 84, 34], 130) } else { (11, [176, 40, 22], 190) };
            for index in 0..count {
                let at = heap(&mut dice, index, count, 0.135);
                let paint = food_paint(colour, gloss).shaded(dice.range(0.75, 1.2));
                let size = if food == Food::Chicken { vec3(0.044, 0.022, 0.028) } else { vec3(0.031, 0.024, 0.024) } * dice.range(0.9, 1.15);
                lump(&mut kit.at(at, dice.range(0.0, TAU)), size, if food == Food::Chicken { 0.35 } else { 0.0 }, paint);
            }
        }
        Food::Tofu | Food::Tempe => {
            let (colour, size) = if food == Food::Tofu { ([198, 140, 58], vec3(0.024, 0.020, 0.024)) } else { ([140, 86, 40], vec3(0.036, 0.007, 0.020)) };
            for index in 0..22 {
                let at = heap(&mut dice, index, 22, 0.13);
                let mut kit = kit.at(at - Vec3::Y * 0.012, dice.range(0.0, TAU));
                kit.block(-size.with_y(0.0), size.with_y(2.0 * size.y), food_paint(colour, 60).shaded(dice.range(0.8, 1.25)));
            }
        }
        Food::Greens | Food::Sambal | Food::Rice => {
            let (colour, other, gloss) = match food {
                Food::Greens => ([52, 92, 34], [120, 150, 62], 150),
                Food::Sambal => ([168, 30, 16], [208, 74, 28], 200),
                _ => ([238, 236, 226], [246, 244, 238], 40),
            };
            let paint = food_paint(colour, gloss);
            let hill = |u: f32, v: f32| {
                let (turn, out) = (u * TAU, 0.118 * v);
                let bumps = 0.008 * (turn * 7.0 + 40.0 * out).sin() * (turn * 4.0 - 90.0 * out).sin();
                vec3(out * turn.cos(), 0.058 + 0.040 * (1.0 - v * v) + bumps, out * turn.sin())
            };
            kit.surface([24, 6], vec2(0.5, 0.12), &hill, &|_| Vec3::Y, 0.85, paint);
            for _ in 0..if food == Food::Rice { 0 } else { 26 } {
                let (turn, out) = (dice.range(0.0, TAU), 0.10 * dice.range(0.0, 1.0_f32).sqrt());
                let at = hill(turn / TAU, out / 0.118);
                let way = Vec2::from_angle(dice.range(0.0, TAU)) * dice.range(0.012, 0.032);
                let lift = if food == Food::Greens { 0.010 } else { 0.003 };
                kit.tri([at + vec3(-way.x, 0.002, -way.y), at + vec3(way.x, 0.004, way.y), at + vec3(-way.y, lift, way.x) * vec3(0.5, 1.0, 0.5)], Vec3::Y, 0.9, Paint { colour: other, ..paint });
            }
        }
        Food::Noodles => {
            for strand in 0..26 {
                let (turn, out) = (strand as f32 * 2.399, 0.11 * ((strand as f32 + 1.0) / 26.0).sqrt());
                let middle = vec3(out * turn.cos(), 0.022 + 0.036 * (1.0 - (out / 0.12).powi(2)), out * turn.sin());
                let round = dice.range(0.018, 0.04);
                let line: Vec<Vec3> = (0..6).map(|it| turn + it as f32 * 0.8).map(|it| middle + vec3(round * it.cos(), 0.008 * (3.0 * it).sin(), round * it.sin())).collect();
                kit.tube(&line, &[0.0035], 4, food_paint([190, 120, 48], 150).shaded(dice.range(0.8, 1.2)));
            }
        }
        Food::Fish => {
            for index in 0..5 {
                let mut kit = kit.at(vec3(-0.09 + 0.045 * index as f32, 0.022 + 0.006 * (index % 2) as f32, 0.0), dice.range(-0.15, 0.15));
                let paint = food_paint([124, 78, 38], 140).shaded(dice.range(0.8, 1.2));
                lump(&mut kit, vec3(0.024, 0.016, 0.085), 0.15, paint);
                kit.face([vec3(0.0, 0.0, 0.075), vec3(-0.026, 0.004, 0.118), vec3(0.0, 0.004, 0.106), vec3(0.026, 0.004, 0.118)], Vec3::Y, 0.8, paint.shaded(0.8));
            }
        }
        Food::Skewers => {
            for index in 0..12 {
                let mut kit = kit.at(vec3(0.0, 0.020 + 0.018 * (index / 6) as f32, 0.0), -0.5 + 0.2 * (index % 6) as f32 + 0.08 * (index / 6) as f32);
                kit.tube(&[vec3(0.0, 0.0, -0.13), vec3(0.0, 0.006, 0.15)], &[0.0022], 4, PLANK.shaded(1.5));
                lump(&mut kit.at(vec3(0.0, 0.004, -0.085), 0.0), vec3(0.013, 0.012, 0.045), 0.2, food_paint([158, 100, 44], 70).shaded(dice.range(0.8, 1.2)));
            }
        }
    }
}

/// A round lump of so many metres from its middle, more or less uneven.
fn lump(kit: &mut Kit<'_>, half: Vec3, uneven: f32, paint: Paint) {
    let at = |u: f32, v: f32| {
        let (turn, down) = (u * TAU, v * PI);
        let far = 1.0 + uneven * (2.0 * turn + 3.0 * down).sin() * down.sin();
        vec3(down.sin() * turn.cos(), down.cos(), down.sin() * turn.sin()) * half * far
    };
    kit.surface([9, 5], vec2(0.1, 0.05), &at, &|it| it, 0.85, paint);
}

/// Where she cooks: the stove on a tiled table, a wok, and the pot with the soup.
fn cooking(kit: &mut Kit<'_>) {
    let [x0, z0, x1, z1] = KITCHEN;
    let open = day(vec3(x0, STOVE, 0.5 * (z0 + z1)));
    {
        let mut kit = kit.in_shade(2.2 * open);
        kit.block_shaded(vec3(x0, STOVE - 0.07, z0), vec3(x1, STOVE, z1), TILED, [0.9, 1.0], true);
        for z in [z0, 0.5 * (z0 + z1) - 0.05, z1 - 0.1] {
            kit.block(vec3(x0 + 0.03, FLOOR, z), vec3(x1, STOVE - 0.07, z + 0.1), TILED.shaded(0.8));
        }
        // Tiles behind it, where the oil goes.
        let joint = TILED.shaded(0.7);
        kit.block(vec3(x1 - 0.012, STOVE, z0), vec3(x1, STOVE + 0.62, z1), TILED.shaded(1.05));
        if kit.near() {
            let mut kit = kit.little();
            for row in 0..5 {
                let y = STOVE + 0.124 * row as f32;
                kit.block(vec3(x1 - 0.0135, y, z0), vec3(x1, y + 0.004, z1), joint);
            }
            for column in 0..19 {
                let z = z0 + 0.15 * column as f32;
                kit.block(vec3(x1 - 0.0135, STOVE, z), vec3(x1, STOVE + 0.62, z + 0.004), joint);
            }
        }
    }
    kit.solid(vec3(x0, FLOOR, z0), vec3(x1, STOVE, z1), true);
    let mut kit = kit.little();
    let x = 0.5 * (x0 + x1) - 0.02;
    kit.prop_shaded(Prop::Stove, vec3(x, STOVE, 7.35), -FRAC_PI_2, 2.0 * open);
    kit.prop_shaded(Prop::Wok, vec3(x, STOVE + 0.130, 7.35 - 0.19), 0.4, 2.0 * open);
    kit.prop_shaded(Prop::EnamelPot, vec3(x, STOVE + 0.130, 7.35 + 0.21), -FRAC_PI_2 + 0.3, 2.0 * open);
    kit.prop_shaded(Prop::GasTank, vec3(x + 0.05, FLOOR, 6.98), 0.0, open);
    if !kit.near() {
        return;
    }
    let mut kit = kit.in_shade(2.0 * open);
    // A board with a knife, onions and chilies, and a mortar of black stone.
    let board = vec3(x - 0.02, STOVE, 8.18);
    kit.block(board + vec3(-0.15, 0.0, -0.21), board + vec3(0.15, 0.03, 0.21), PLANK.shaded(1.3));
    kit.beam(board + vec3(-0.10, 0.036, 0.02), board + vec3(-0.02, 0.036, 0.15), 0.032, 0.002, STEEL);
    kit.beam(board + vec3(-0.02, 0.040, 0.15), board + vec3(0.04, 0.040, 0.245), 0.022, 0.018, BLACK);
    let mut dice = Dice::new(12);
    for index in 0..14 {
        let at = board + vec3(dice.range(-0.06, 0.12), 0.036, dice.range(-0.19, -0.02));
        if index < 5 {
            lump(&mut kit.at(at + Vec3::Y * 0.008, 0.0), vec3(0.020, 0.016, 0.017), 0.1, Paint::new(look::PAINT, [150, 62, 74]).with([120, 0, 0]));
        } else {
            let way = Vec2::from_angle(dice.range(0.0, TAU)) * 0.028;
            kit.tube(&[at - vec3(way.x, 0.0, way.y), at + vec3(way.x, 0.004, way.y)], &[0.005, 0.002], 5, if index % 3 == 0 { Paint { colour: [58, 118, 40], ..RED } } else { RED });
        }
    }
    let stone = Paint::new(look::CONCRETE, [66, 66, 64]).aged(0.3);
    kit.lathe(vec3(x, STOVE, 8.72), &[(0.075, 0.0), (0.125, 0.045), (0.135, 0.062), (0.118, 0.060), (0.04, 0.035), (0.0, 0.033)], 18, stone);
    kit.lathe(vec3(x, STOVE + 0.036, 8.74), &[(0.0, 0.0), (0.075, 0.004), (0.06, 0.016), (0.0, 0.020)], 12, Paint { colour: [150, 40, 20], ..RED });
    kit.tube(&[vec3(x - 0.03, STOVE + 0.055, 8.70), vec3(x - 0.13, STOVE + 0.12, 8.62)], &[0.026, 0.018], 8, stone);
    for (z, high, colour) in [(9.02, 0.30, [196, 150, 40]), (9.12, 0.24, [54, 30, 20]), (9.21, 0.24, [180, 60, 28])] {
        bottle(&mut kit, vec3(x + 0.16, STOVE, z), high, colour);
    }
    rack(&mut kit);
    // Below the table: buckets, one of them with dishes to wash, and a sack of onions.
    bucket(&mut kit, vec3(x - 0.02, FLOOR, 7.52), [44, 96, 158]);
    bucket(&mut kit, vec3(x - 0.02, FLOOR, 8.30), [188, 54, 44]);
    lump(&mut kit.at(vec3(x, FLOOR + 0.19, 8.95), 0.3), vec3(0.17, 0.19, 0.20), 0.08, Paint::new(look::CLOTH, [182, 74, 60]).aged(0.4));
}

/// Plates that stand side by side, bowls, and ladles that hang below them.
fn rack(kit: &mut Kit<'_>) {
    let wall = HOUSE[2] - THICK;
    for y in [1.78, 2.10] {
        kit.block_shaded(vec3(wall - 0.24, y - 0.02, 7.95), vec3(wall, y, 9.25), PLANK, [0.9, 1.0], true);
    }
    for z in [7.97, 8.60, 9.21] {
        kit.block(vec3(wall - 0.24, 1.76, z), vec3(wall, 2.32, z + 0.02), PLANK.shaded(0.85));
    }
    for plate in 0..11 {
        let mut kit = kit.at(vec3(wall - 0.115, 1.885, 8.04 + 0.045 * plate as f32), 0.0);
        let round: Vec<Vec3> = (0..14).map(|it| Vec2::from_angle(it as f32 * TAU / 14.0) * 0.105).map(|it| vec3(it.x, it.y, 0.0)).collect();
        kit.fan(&round, vec3(0.0, 0.0, -1.0), 0.8, ENAMEL);
        let behind: Vec<Vec3> = round.iter().map(|it| *it * 0.98 + Vec3::Z * 0.008).collect();
        kit.fan(&behind, Vec3::Z, 0.6, ENAMEL.shaded(0.85));
    }
    for (stack, z) in [8.76, 9.02].into_iter().enumerate() {
        for bowl in 0..5 {
            let foot = vec3(wall - 0.12, 1.78 + 0.022 * bowl as f32, z);
            let paint = if stack == 0 { ENAMEL } else { Paint { colour: [74, 140, 96], ..ENAMEL } };
            kit.lathe(foot, &[(0.035, 0.0), (0.075, 0.035), (0.085, 0.052), (0.070, 0.050)], 14, paint);
        }
    }
    for (index, z) in [8.08, 8.22, 8.36, 8.50, 8.64].into_iter().enumerate() {
        let top = vec3(wall - 0.04, 1.73, z);
        let long = 0.24 + 0.03 * (index % 3) as f32;
        kit.tube(&[top, top - vec3(0.0, long, 0.0)], &[0.004], 5, STEEL);
        lump(&mut kit.at(top - vec3(0.02, long + 0.03, 0.0), 0.0), vec3(0.018, 0.036, 0.034), 0.0, STEEL);
    }
}

fn bottle(kit: &mut Kit<'_>, foot: Vec3, high: f32, colour: [u8; 3]) {
    let paint = Paint::new(look::PAINT, colour).with([235, 0, 0]).aged(0.0);
    kit.lathe(foot, &[(0.031, 0.0), (0.032, 0.60 * high), (0.014, 0.78 * high), (0.013, 0.92 * high)], 12, paint);
    kit.lathe(foot + Vec3::Y * 0.92 * high, &[(0.016, 0.0), (0.016, 0.08 * high), (0.0, 0.081 * high)], 10, YELLOW);
    kit.lathe(foot + Vec3::Y * 0.18 * high, &[(0.0325, 0.0), (0.0325, 0.26 * high)], 12, WHITE.shaded(0.95));
}

/// An open bucket of plastic with water in it.
pub(super) fn bucket(kit: &mut Kit<'_>, foot: Vec3, colour: [u8; 3]) {
    let paint = Paint::new(look::PAINT, colour).with([120, 0, 0]).aged(0.4);
    let sides = kit.sides(18);
    kit.lathe(foot, &[(0.0, 0.004), (0.11, 0.0), (0.148, 0.25), (0.158, 0.256), (0.158, 0.27), (0.143, 0.262), (0.128, 0.17)], sides, paint);
    kit.lathe(foot, &[(0.132, 0.19), (0.0, 0.191)], sides, Paint::new(look::PAINT, [96, 108, 104]).with([250, 0, 0]).aged(0.0));
}

/// Along the back wall: the fridge, the rice, a calendar, and drinking water.
fn behind(kit: &mut Kit<'_>) {
    let wall = HOUSE[3] - THICK;
    let open = day(vec3(2.6, 1.0, wall - 0.3));
    kit.prop_shaded(Prop::Fridge, vec3(3.38, FLOOR, wall - 0.40), PI, 1.6 * open);
    kit.solid(vec3(2.67, FLOOR, wall - 0.76), vec3(4.09, 1.9, wall), false);
    let (from, to, high) = (1.74, 2.58, FLOOR + 0.72);
    kit.solid(vec3(from, FLOOR, wall - 0.50), vec3(to, high, wall), true);
    let mut kit = kit.in_shade(1.8 * open);
    for (x, z) in [(from + 0.03, wall - 0.47), (to - 0.03, wall - 0.47), (from + 0.03, wall - 0.03), (to - 0.03, wall - 0.03)] {
        kit.stave(vec3(x, FLOOR, z), vec3(0.05, 0.68, 0.05), PLANK);
    }
    kit.block_shaded(vec3(from, high - 0.04, wall - 0.50), vec3(to, high, wall), PLANK, [0.8, 1.0], true);
    kit.prop(Prop::RiceCooker, vec3(1.97, high, wall - 0.25), PI - 0.2);
    if !kit.near() {
        return;
    }
    let mut kit = kit.little();
    bucket(&mut kit, vec3(2.37, high, wall - 0.24), [196, 196, 188]);
    // Rice in sacks of 25 kilos, one of them open.
    let sack = Paint::new(look::CLOTH, [216, 212, 198]).aged(0.4);
    for (x, y, lean) in [(1.98, 0.14, 0.05), (2.33, 0.14, -0.1), (2.14, 0.40, 0.2)] {
        let mut kit = kit.at(vec3(x, FLOOR + y, wall - 0.24), lean);
        let at = |u: f32, v: f32| {
            let (turn, up) = (u * TAU, v * PI);
            let round = |it: f32| it.signum() * it.abs().powf(0.45);
            vec3(0.17 * round(turn.cos()) * up.sin().max(0.0).powf(0.35), 0.135 * round(up.cos()), 0.23 * round(turn.sin()) * up.sin().max(0.0).powf(0.35))
        };
        kit.surface([20, 8], vec2(1.2, 0.5), &at, &|it| it, 0.8, sack);
    }
    kit.prop(Prop::WaterGallons, vec3(1.18, FLOOR, wall - 0.28), PI);
    calendar(&mut kit.at(vec3(2.16, 0.0, wall), 0.0));
}

/// A calendar from a shop for building materials, whose days are torn off at the end of a month.
fn calendar(kit: &mut Kit<'_>) {
    let front = -0.012;
    kit.block(vec3(-0.21, 1.42, front), vec3(0.21, 2.06, 0.0), WHITE);
    kit.block(vec3(-0.21, 1.90, front - 0.001), vec3(0.21, 2.06, front), Paint { colour: [32, 96, 66], ..WHITE });
    let mut line = |hand: Hand, text: &str, size: [f32; 2], x: f32, y: f32, paint: Paint| {
        kit.centred(hand, text, size, &|it| vec3(x + it.x, y + it.y, front - 0.003), Vec3::NEG_Z, paint);
    };
    line(Hand::Heavy, "TB. SUMBER REJEKI", [0.050, 0.38], 0.0, 1.985, YELLOW);
    line(Hand::Print, "semen - cat - pipa - paku", [0.030, 0.36], 0.0, 1.93, WHITE);
    line(Hand::Heavy, "DESEMBER", [0.060, 0.36], 0.0, 1.835, RED);
    for day in 0..31 {
        let (column, row) = ((day + 2) % 7, (day + 2) / 7);
        let paint = if column == 0 { RED } else { BLACK };
        line(Hand::Heavy, &(day + 1).to_string(), [0.040, 0.05], -0.165 + 0.055 * column as f32, 1.765 - 0.072 * row as f32, paint);
    }
}

/// Where she prays in the morning: a small house of wood in the corner under the ceiling, with
/// a yellow cloth, and what she has offered today.
fn altar(kit: &mut Kit<'_>) {
    let mut kit = kit.in_shade(0.42);
    let gold = Paint::new(look::PAINT, [198, 152, 52]).with([150, 0, 0]).aged(0.3);
    kit.block_shaded(vec3(-0.24, 0.0, -0.22), vec3(0.24, 0.03, 0.20), TEAK, [0.8, 1.0], true);
    for (x, z) in [(-0.21, -0.18), (0.21, -0.18), (-0.21, 0.17), (0.21, 0.17)] {
        kit.post(vec3(x, 0.03, z), vec3(0.028, 0.40, 0.028), gold);
    }
    kit.block(vec3(-0.21, 0.03, 0.17), vec3(0.21, 0.43, 0.19), RED.shaded(0.7));
    let roof = [(0.29, 0.43), (0.30, 0.46), (0.20, 0.54), (0.10, 0.60), (0.03, 0.66), (0.0, 0.70)];
    for pair in roof.windows(2) {
        let [(a, low), (b, high)] = [pair[0], pair[1]];
        let corner = |it: usize, far: f32, y: f32| vec3([-far, far, far, -far][it % 4], y, [-far, -far, far, far][it % 4] * 0.9);
        for side in 0..4 {
            let out = [Vec3::NEG_Z, Vec3::X, Vec3::Z, Vec3::NEG_X][side] + Vec3::Y * 0.5;
            kit.face([corner(side, a, low), corner(side + 1, a, low), corner(side + 1, b, high), corner(side, b, high)], out, 1.0, TEAK.shaded(0.8));
        }
    }
    let mut kit = kit.little();
    let cloth = Paint::new(look::CLOTH, [236, 190, 44]);
    let hem = |u: f32, v: f32| vec3(-0.22 + 0.44 * u, 0.012 - 0.15 * v - 0.012 * (u * 9.0).sin().abs() * v, -0.228 - 0.008 * (u * 20.0).sin() * v);
    kit.surface([16, 2], vec2(0.44, 0.15), &hem, &|_| Vec3::NEG_Z, 1.0, cloth);
    if !kit.near() {
        return;
    }
    let leaf = Paint::new(look::LEAF, [128, 156, 62]).aged(0.1);
    for (x, z) in [(-0.11, -0.10), (0.05, -0.06), (0.13, 0.05)] {
        kit.block(vec3(x - 0.05, 0.03, z - 0.05), vec3(x + 0.05, 0.042, z + 0.05), leaf.shaded(0.8));
        for (petal, colour) in [[236, 98, 148], [250, 214, 66], [244, 240, 232], [226, 70, 60]].into_iter().enumerate() {
            let at = Vec2::from_angle(petal as f32 * 1.57 + x) * 0.026;
            lump(&mut kit.at(vec3(x + at.x, 0.050, z + at.y), 0.0), Vec3::splat(0.014), 0.0, Paint { colour, ..leaf });
        }
    }
    kit.lathe(vec3(-0.02, 0.03, 0.09), &[(0.022, 0.0), (0.028, 0.05), (0.0, 0.051)], 10, gold);
    for stick in [-0.3, 0.05, 0.35] {
        kit.tube(&[vec3(-0.02, 0.075, 0.09), vec3(-0.02 + 0.10 * stick, 0.25, 0.085)], &[0.0015], 4, RED);
    }
}

/// A table with its stools, and what stands on every table.
fn set(kit: &mut Kit<'_>, middle: Vec2, index: usize) {
    let [wide, long, high] = TABLE;
    let foot = vec3(middle.x, FLOOR, middle.y);
    let outside = middle.y < HOUSE[1];
    let open = if outside { 0.62 } else { day(foot + Vec3::Y * high) };
    kit.solid(foot + vec3(-0.5 * wide, 0.0, -0.5 * long), foot + vec3(0.5 * wide, high, 0.5 * long), true);
    let mut kit = kit.at(foot, 0.0);
    {
        let mut kit = kit.in_shade(open);
        let cloth = [[52, 112, 168], [176, 44, 44], [60, 130, 92]][index];
        for (x, z) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
            kit.stave(vec3(x * (0.5 * wide - 0.05), 0.0, z * (0.5 * long - 0.06)), vec3(0.06, high - 0.05, 0.06), PLANK);
        }
        kit.block_shaded(vec3(-0.5 * wide + 0.03, high - 0.12, -0.5 * long + 0.04), vec3(0.5 * wide - 0.03, high - 0.03, 0.5 * long - 0.04), PLANK.shaded(0.85), [0.7, 0.7], true);
        // Oilcloth, pinned under the edge.
        kit.block_shaded(vec3(-0.5 * wide, high - 0.035, -0.5 * long), vec3(0.5 * wide, high, 0.5 * long), Paint::new(look::PAINT, cloth).with([165, 0, 0]).aged(0.35), [0.9, 1.0], true);
        if kit.near() {
            on_table(&mut kit.at(Vec3::Y * high, 0.0).little(), [wide, long], index);
        }
    }
    let colours = [[186, 40, 36], [38, 92, 168], [42, 128, 84], [214, 120, 36]];
    let mut dice = Dice::new(60 + index as u32);
    for (seat, (x, z)) in [(-1.0, -1.0), (-1.0, 1.0), (1.0, -1.0), (1.0, 1.0)].into_iter().enumerate() {
        // Nobody has pushed back all of them.
        let off = if z < 0.0 { Vec2::ZERO } else { vec2(dice.range(-0.03, 0.06), dice.range(-0.04, 0.06)) };
        let place = vec3(x * (SEAT.x + off.x), 0.0, z * (SEAT.y + off.y));
        let dye = colours[(seat * (index + 1) + index) % colours.len()];
        kit.prop_there(Prop::Stool, place, dice.range(-0.15, 0.15), 0.9 * open, Some(Dye::Colour(dye)));
    }
}

/// Bottles of sauce, napkins, a tin of crackers, and somebody's glass of tea.
fn on_table(kit: &mut Kit<'_>, [wide, long]: [f32; 2], index: usize) {
    let mut line = Paint::new(look::PAINT, [232, 228, 214]).with([165, 0, 0]).aged(0.3);
    for row in 1..6 {
        let z = long * (row as f32 / 6.0 - 0.5);
        kit.block(vec3(-0.5 * wide, 0.0, z - 0.004), vec3(0.5 * wide, 0.0006, z + 0.004), line);
    }
    line = line.shaded(0.96);
    for column in 1..4 {
        let x = wide * (column as f32 / 4.0 - 0.5);
        kit.block(vec3(x - 0.004, 0.0, -0.5 * long), vec3(x + 0.004, 0.0004, 0.5 * long), line);
    }
    let z = 0.22;
    bottle(kit, vec3(-0.06, 0.0, z), 0.21, [38, 22, 16]);
    bottle(kit, vec3(0.03, 0.0, z + 0.03), 0.21, [186, 44, 22]);
    // Napkins in their box, and toothpicks.
    let green = Paint { colour: [58, 148, 116], ..RED };
    kit.lathe(vec3(0.14, 0.0, z - 0.02), &[(0.058, 0.0), (0.062, 0.10), (0.045, 0.125), (0.018, 0.13), (0.012, 0.12)], 14, green);
    kit.lathe(vec3(0.14, 0.115, z - 0.02), &[(0.014, 0.0), (0.020, 0.045), (0.0, 0.03)], 7, WHITE);
    kit.lathe(vec3(-0.16, 0.0, z + 0.02), &[(0.018, 0.0), (0.020, 0.055), (0.0, 0.056)], 10, YELLOW);
    if index != 1 {
        crackers(&mut kit.at(vec3(0.02, 0.0, z + 0.24), 0.15));
    }
    // One of them has just been here.
    let at = vec3(if index == 0 { 0.17 } else { -0.18 }, 0.0, -0.16);
    kit.lathe(at, &[(0.030, 0.0), (0.036, 0.115), (0.034, 0.117), (0.032, 0.075), (0.0, 0.075)], 14, Paint::new(look::PAINT, [168, 98, 36]).with([245, 0, 0]).aged(0.0));
    if index == 1 {
        kit.lathe(vec3(0.12, 0.0, -0.22), &[(0.0, 0.004), (0.07, 0.0), (0.115, 0.018), (0.07, 0.008), (0.0, 0.008)], 18, ENAMEL);
    }
}

/// A tin with a window in its front, full of crackers, as it stands in every eating house.
fn crackers(kit: &mut Kit<'_>) {
    let tin = Paint::new(look::PAINT, [36, 88, 150]).with([150, 0, 0]).aged(0.4);
    let (half, high) = (0.115, 0.29);
    kit.block(vec3(-half, 0.0, -half), vec3(half, high, half), tin);
    kit.lathe(vec3(0.0, high, 0.0), &[(0.085, 0.0), (0.085, 0.022), (0.0, 0.030)], 16, RED);
    let pane = Paint::new(look::PAINT, [214, 176, 116]).with([235, 0, 0]).aged(0.0);
    for (turn, side) in [(0.0, 1.0), (PI, 1.0)] {
        let mut kit = kit.at(Vec3::ZERO, turn);
        kit.face([vec3(-0.085, 0.045, -half - 0.001), vec3(0.085, 0.045, -half - 0.001), vec3(0.085, 0.20, -half - 0.001), vec3(-0.085, 0.20, -half - 0.001)], Vec3::NEG_Z, side, pane);
        let mut dice = Dice::new(9);
        for _ in 0..9 {
            let at = vec3(dice.range(-0.062, 0.062), dice.range(0.065, 0.18), -half - 0.0018);
            let round: Vec<Vec3> = (0..7).map(|it| Vec2::from_angle(it as f32 * 0.898) * dice.range(0.016, 0.026)).map(|it| at + vec3(it.x, it.y, 0.0)).collect();
            kit.fan(&round, Vec3::NEG_Z, 0.9, pane.shaded(dice.range(0.8, 1.2)));
        }
        kit.centred(Hand::Heavy, "KERUPUK", [0.042, 0.19], &|it| vec3(it.x, 0.235 + it.y, -half - 0.002), Vec3::NEG_Z, WHITE);
    }
}

/// What hangs on her walls: what there is to eat, a television that is never off, and a fan.
fn on_the_walls(kit: &mut Kit<'_>) {
    let left = HOUSE[0] + THICK;
    // The television stands on a board in the corner and looks at the tables.
    let corner = vec3(left + 0.34, 2.02, 10.98);
    let open = day(corner);
    kit.prop_shaded(Prop::OldTelevision, corner, PI - 0.55, 1.4 * open);
    kit.block_shaded(vec3(left, 1.99, 10.66), vec3(left + 0.66, 2.02, HOUSE[3] - THICK), PLANK, [0.5 * open, open], true);
    kit.prop_shaded(Prop::Fan, vec3(left + 0.28, FLOOR, 8.42), FRAC_PI_2, open);
    if !kit.near() {
        return;
    }
    let mut kit = kit.little();
    let mut kit = kit.at(vec3(left, 0.0, 7.30), -FRAC_PI_2);
    let mut kit = kit.in_shade(0.5);
    // Seen from the room, x runs to the right along this wall.
    let slate = Paint::new(look::PAINT, [30, 52, 44]).with([20, 0, 0]).aged(0.5);
    kit.block(vec3(-0.62, 1.42, -0.02), vec3(0.62, 2.32, 0.0), slate);
    for [x0, y0, x1, y1] in [[-0.65, 1.39, 0.65, 1.42], [-0.65, 2.32, 0.65, 2.35], [-0.65, 1.42, -0.62, 2.32], [0.62, 1.42, 0.65, 2.32]] {
        kit.block_shaded(vec3(x0, y0, -0.03), vec3(x1, y1, 0.0), PLANK, [0.9, 1.0], true);
    }
    let mut line = |text: &str, size: [f32; 2], x: f32, y: f32, paint: Paint| {
        kit.centred(Hand::Brush, text, size, &|it| vec3(x + it.x, y + it.y, -0.023), Vec3::NEG_Z, paint);
    };
    line("MENU", [0.15, 1.0], 0.0, 2.18, YELLOW);
    let rows = [("Nasi campur", "15K"), ("Nasi goreng", "15K"), ("Mie goreng", "13K"), ("Soto ayam", "12K"), ("Ikan bakar", "25K"), ("Kopi / teh", "4K")];
    for (row, (what, price)) in rows.into_iter().enumerate() {
        let y = 2.055 - 0.112 * row as f32;
        line(what, [0.098, 0.75], -0.18, y, WHITE);
        line(price, [0.098, 0.3], 0.47, y, WHITE);
    }
}

/// Two halves of printed cloth in the doorway to the yard. One walks right through them.
fn curtain(kit: &mut Kit<'_>) {
    let z = HOUSE[3] - 0.5 * THICK;
    let mut kit = kit.little();
    let mut kit = kit.in_shade(0.45);
    let cloth = Paint::new(look::CLOTH, [126, 52, 44]).aged(0.3);
    let high = FLOOR + 1.99;
    kit.tube(&[vec3(-DOORWAY, high, z), vec3(DOORWAY, high, z)], &[0.009], 6, STEEL);
    for side in [-1.0, 1.0] {
        let at = |u: f32, v: f32| {
            // Gathered at the top, and drawn a little to the side.
            let wide = 0.40 - 0.06 * v;
            let x = side * (DOORWAY - 0.015 - wide * u);
            vec3(x, high + 0.02 - (1.52 + 0.02 * (u * 17.0).sin()) * v, z + (0.018 + 0.022 * v) * (u * 26.0 + side).sin())
        };
        let fine = if kit.near() { [28, 6] } else { [8, 1] };
        for way in [1.0, -1.0] {
            kit.surface(fine, vec2(0.55, 1.5), &|u, v| at(u, v) + Vec3::Z * 0.0015 * way, &|_| Vec3::Z * way, 0.9, cloth);
        }
        // A border along its foot.
        for way in [1.0, -1.0] {
            let hem = |u: f32, v: f32| at(u, 0.90 + 0.06 * v) + Vec3::Z * 0.004 * way;
            kit.surface([fine[0], 1], vec2(0.55, 0.1), &hem, &|_| Vec3::Z * way, 0.9, Paint { colour: [214, 170, 84], ..cloth });
        }
    }
}

/// Where people sit at the first table: on the side of the wall, from where one sees the
/// counter, and across from it.
#[cfg(test)]
pub(super) fn seats() -> [Vec2; 2] {
    [-1.0, 1.0].map(|side| TABLES[0] + vec2(side * SEAT.x, -SEAT.y))
}
