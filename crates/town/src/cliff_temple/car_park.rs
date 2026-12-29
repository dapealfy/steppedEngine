//! Where visitors arrive: the car park at the end of the road, and the paved place behind it with the counter for tickets,
//! where everybody is lent a sarong and a sash.

use std::f32::consts::{FRAC_PI_2, PI};

use glam::{Vec2, Vec3, vec2, vec3};
use studio_core::Lamp;
use studio_core::cliff_temple::{self as plan, BASE, CAR_PARK, ENTRANCE, PLAZA, TICKETS};

use super::courts::floor;
use super::gates::CARVED;
use super::garden::PATH;
use super::halls::{Hall, ORANGE, Posts};
use super::shrines::{DARK_WOOD, YELLOW};
use super::stones::{CEMENT, LAVA, MOSS, RUBBLE};
use crate::dice::Dice;
use crate::forecourt::CAR;
use crate::lettering::Hand;
use crate::mesh::{Kit, Outline, Paint, Step, look, out_of};
use crate::props::Prop;

/// Blocks of concrete, grey with oil.
const GROUND: Paint = Paint::new(look::CONCRETE, [114, 111, 105]).aged(0.5).with([4, 0, 0]);
const WHITE: Paint = Paint::new(look::PAINT, [214, 212, 204]).aged(0.6);
const BLACK: Paint = Paint::new(look::PAINT, [38, 38, 40]).aged(0.6);
const RED: Paint = Paint::new(look::PAINT, [168, 62, 54]).aged(0.6);
/// Rows of bays, seen from above: from where to where each reaches along x, and along z, and which way the cars in it look.
const ROWS: [([f32; 2], [f32; 2], f32); 3] = [([5.2, 10.3], [4.6, 33.2], -1.0), ([17.0, 22.1], [9.4, 35.4], 1.0), ([23.9, 29.0], [9.4, 35.4], -1.0)];
/// The bed with trees between the last two of them.
const ISLAND: [f32; 4] = [22.1, 8.4, 23.9, 36.4];
/// Coaches stand in the north, side by side.
const COACHES: [f32; 4] = [42.8, 6.0, 55.0, 34.8];
const COACH_BAY: f32 = 4.1;

pub(super) fn ground(kit: &mut Kit<'_>) {
    let dice = Dice::new(9821);
    let mut kit = kit.at(Vec3::Y * BASE, 0.0);
    let [_, z0, x1, z1] = CAR_PARK;
    floor(&mut kit, CAR_PARK, GROUND);
    // A ramp of asphalt comes up from the end of the road to a strip of poured concrete at the edge. It is as wide as the
    // road where it begins, and rounds off to both sides as far as the entrance goes.
    let asphalt = Paint::new(look::CONCRETE, [92, 91, 89]).aged(0.5).with([1, 0, 0]);
    let [left, right] = ENTRANCE;
    let (foot, strip) = (z0 - 3.4, z0 - 0.42);
    // It begins just below the road, which leans to the right there, and then stays above it.
    let (road, low) = ([30.55, 34.95], [-0.175, -0.222]);
    let edges = |share: f32| {
        let out = 1.0 - (1.0 - share * share).max(0.0).sqrt();
        let [a, b] = low.map(|it| it * (1.0 - share.powf(0.6)));
        let z = foot + (strip - foot) * share;
        [vec3(road[0] + (left - road[0]) * out, a, z), vec3(road[1] + (right - road[1]) * out, b, z)]
    };
    let pieces = if kit.sees(0.2) { 9 } else { 3 };
    for piece in 0..pieces {
        // Closer together where it turns the most.
        let [a, b] = [piece, piece + 1].map(|it| edges((0.5 * PI * it as f32 / pieces as f32).sin()));
        kit.face([a[0], a[1], b[1], b[0]], Vec3::Y, 1.0, asphalt);
        for side in 0..2 {
            let below = |it: Vec3| vec3(it.x, -0.9, it.z);
            let out = vec3(b[0].z - a[0].z, 0.0, (a[side].x - b[side].x).abs()) * vec3([-1.0, 1.0][side], 1.0, -1.0);
            kit.face([below(a[side]), below(b[side]), b[side], a[side]], out, 0.8, asphalt);
        }
    }
    kit.block(vec3(left - 0.5, -0.9, strip), vec3(right + 0.5, 0.004, z0), CEMENT);
    for (from, to) in [(0.0, 0.3), (0.3, 1.0)] {
        let [from, to] = [from, to].map(|it| edges(it)).map(|[a, b]| 0.5 * (a + b));
        kit.firm_slab(from, to, road[1] - road[0], 0.6, false);
    }
    kit.solid(vec3(left - 0.5, -0.9, strip), vec3(right + 0.5, 0.004, z0), false);
    let line = |kit: &mut Kit<'_>, [a, c, b, d]: [f32; 4]| kit.level([a, c, b, d], 0.008, 1.0, WHITE);
    if kit.sees(0.1) {
        let mut kit = kit.little();
        for ([from, to], [first, last], _) in ROWS {
            let count = ((last - first) / 2.6_f32).round();
            for bay in 0..=count as usize {
                let z = first + (last - first) * bay as f32 / count;
                line(&mut kit, [from, z - 0.05, to, z + 0.05]);
            }
        }
        let [a, c, b, d] = COACHES;
        let count = ((d - c) / COACH_BAY).round() as usize;
        for bay in 0..=count {
            let z = c + COACH_BAY * bay as f32;
            line(&mut kit, [a, z - 0.06, b, z + 0.06]);
        }
        // Arrows show the way around.
        for (x, z, turn) in [(35.0, 6.5, 0.0), (35.0, 26.0, 0.0), (13.6, 30.0, PI), (13.6, 12.0, PI), (20.0, 5.4, -FRAC_PI_2), (20.0, 39.6, FRAC_PI_2)] {
            let mut kit = kit.at(vec3(x, 0.0, z), turn);
            kit.level([-0.08, -1.2, 0.08, 0.5], 0.008, 1.0, WHITE);
            kit.tri([vec3(-0.32, 0.008, 0.5), vec3(0.32, 0.008, 0.5), vec3(0.0, 0.008, 1.3)], Vec3::Y, 1.0, WHITE);
        }
    }
    // Cars stand here with their noses to the beds. How many of them do is up to the hour.
    for ([from, to], [first, last], way) in ROWS {
        let count = ((last - first) / 2.6_f32).round();
        for bay in 0..count as usize {
            let z = first + (last - first) * (bay as f32 + 0.5) / count;
            let x = if way < 0.0 { from + 0.5 * CAR[1] + 0.35 } else { to - 0.5 * CAR[1] - 0.35 };
            kit.car_bay(vec3(x, 0.0, z), vec2(way, 0.0));
        }
    }
    // Scooters are put side by side at the end near the plaza.
    let mut dice = dice.fork(5);
    for one in 0..17 {
        let x = 24.0 + 0.92 * one as f32;
        if dice.chance(0.8) {
            kit.bay(vec3(x, 0.0, z1 - 1.75));
        }
    }
    // A bed with trees between two rows, with a rim of black and white stones.
    kerb(&mut kit, ISLAND, 0.17);
    let [a, c, b, d] = ISLAND;
    kit.level([a + 0.15, c + 0.15, b - 0.15, d - 0.15], 0.12, 0.9, Paint::new(look::EARTH, [104, 86, 64]));
    let trees = [("flame_tree", 0.62), ("frangipani", 1.1), ("round_tree", 0.5), ("frangipani", 1.2), ("flame_tree", 0.58)];
    for (index, (asset, scale)) in trees.into_iter().enumerate() {
        let place = vec3(0.5 * (a + b), 0.05, c + 2.4 + 5.75 * index as f32);
        kit.plant(asset, place, scale, dice.seed());
        kit.firm_post(place, [0.34, 2.4]);
    }
    kit.hedge(vec3(0.5 * (a + b), 0.1, c + 0.8), vec3(0.5 * (a + b), 0.1, d - 0.8), 0.7, 0.6, true, &dice);
    for z in [15.4, 30.2] {
        kit.yard_lamp(vec3(0.5 * (a + b), 0.0, z), 1.0, Lamp::WARM);
        kit.yard_lamp(vec3(0.5 * (a + b), 0.0, z + 1.4), -1.0, Lamp::WARM);
    }
    for (x, z) in [(x1 - 0.8, 4.4), (x1 - 0.8, 36.0)] {
        kit.yard_lamp(vec3(x, 0.0, z), -1.0, Lamp::WARM);
    }
}

/// Coaches that wait for their groups.
pub(super) fn coaches(kit: &mut Kit<'_>) {
    let mut kit = kit.at(Vec3::Y * BASE, 0.0);
    let [a, c, b, _] = COACHES;
    for bay in [0, 1, 3, 5] {
        kit.coach(vec3(0.5 * (a + b) + 0.2, 0.0, c + COACH_BAY * (bay as f32 + 0.5)), if bay == 3 { FRAC_PI_2 } else { -FRAC_PI_2 });
    }
}

/// What closes the car park on all sides, and the wall with the name of the temple beside the way in.
pub(super) fn edges(kit: &mut Kit<'_>) {
    let dice = Dice::new(9822);
    let mut kit = kit.at(Vec3::Y * BASE, 0.0);
    let [x0, z0, x1, z1] = CAR_PARK;
    let at = |x: f32, z: f32| vec3(x, 0.0, z);
    // In the north the land lies lower: a wall of rubble holds the car park there and around both corners, down to below that.
    // Its foot stands out a little further than its head.
    let deep = |place: Vec2| (BASE - plan::height(place)).max(0.4) + 1.0;
    let holds = [(vec2(x1 - 17.0, z0), vec2(x1, z0), 4), (vec2(x1, z0), vec2(x1, z1), 11), (vec2(x1, z1), vec2(x1 - 13.0, z1), 3)];
    for (from, to, parts) in holds {
        let out = out_of(from, to);
        // Each reaches as far around the corners as its foot stands out, so that they close.
        let lap = (to - from).normalize() * 0.25;
        for part in 0..parts {
            let [(foot, a), (next, b)] = [part, part + 1].map(|it| {
                let place = (from - lap).lerp(to + lap, it as f32 / parts as f32);
                (place, deep(place + out * 1.6))
            });
            let at = |place: Vec2, away: f32, y: f32| vec3(place.x + out.x * away, y, place.y + out.y * away);
            kit.face_shaded([at(foot, 0.25, -a), at(next, 0.25, -b), at(next, 0.02, 0.0), at(foot, 0.02, 0.0)], vec3(out.x, 0.1, out.y), [0.6, 0.6, 0.95, 0.95], MOSS);
        }
    }
    // Low walls around it, with a gap where a path comes up from the cliffs.
    for (from, to) in [(at(x1 - 0.25, z0 + 0.3), at(x1 - 0.25, 36.2)), (at(x1 - 0.25, 39.8), at(x1 - 0.25, z1 - 0.2))] {
        kit.rubble_wall(&[from, to], 0.72, RUBBLE);
        kit.garden_pillar(from, 1.6);
        kit.garden_pillar(to, 1.6);
    }
    kit.rubble_wall(&[at(ENTRANCE[1] + 1.1, z0 + 0.3), at(x1 - 0.25, z0 + 0.3)], 0.72, RUBBLE);
    kit.rubble_wall(&[at(x0 + 0.25, z0 + 0.3), at(ENTRANCE[0] - 7.6, z0 + 0.3)], 0.72, RUBBLE);
    kit.rubble_wall(&[at(x0 + 0.25, z1 - 0.4), at(x0 + 0.25, z0 + 0.3)], 0.72, RUBBLE);
    kit.garden_pillar(at(x0 + 0.25, z1 - 0.4), 1.6);
    kit.macaque(vec3(x0 + 0.25, 0.72, 21.5), 1.3, 1.0);
    kit.hedge(at(x0 + 1.0, 3.4), at(x0 + 1.0, z1 - 8.0), 0.7, 0.9, true, &dice);
    kit.hedge(at(ENTRANCE[1] + 2.4, z0 + 1.2), at(x1 - 1.4, z0 + 1.2), 0.8, 1.0, true, &dice.fork(1));
    // Behind it the garden begins: a red strip, kerb stones in black and white, and a low chain between white posts.
    let (from, to) = (PLAZA[2] + 0.6, x1 - 1.0);
    if kit.sees(0.3) {
        kit.little().level([from, z1 - 1.0, to, z1 - 0.32], 0.008, 1.0, RED);
    }
    kerb(&mut kit, [from, z1 - 0.32, to, z1 - 0.06], 0.18);
    let posts = 14;
    for one in 0..=posts {
        let x = from + (to - from) * one as f32 / posts as f32;
        kit.firm_post(at(x, z1 - 1.12), [0.07, 0.8]);
        if kit.sees(0.4) {
            kit.little().post(at(x, z1 - 1.12), vec3(0.055, 0.82, 0.055), WHITE);
        }
        if one < posts && kit.near() {
            let next = from + (to - from) * (one + 1) as f32 / posts as f32;
            for high in [0.42, 0.74] {
                let line: Vec<Vec3> = (0..=6).map(|it| it as f32 / 6.0).map(|t| vec3(x + (next - x) * t, high - 0.14 * 4.0 * t * (1.0 - t), z1 - 1.12)).collect();
                kit.little().tube(&line, &[0.011], 5, WHITE);
            }
        }
    }
    kit.hedge(at(from, z1 + 0.9), at(to, z1 + 0.9), 1.2, 1.15, true, &dice.fork(2));

    // Two halves of a split gate stand beside the way in, and before one of them a wall with the name.
    for side in [-1.0, 1.0f32] {
        let x = if side < 0.0 { ENTRANCE[0] - 1.15 } else { ENTRANCE[1] + 1.15 };
        kit.at(at(x, z0 + 0.5), 0.0).facing(side).gate_half(4.6);
    }
    name_wall(&mut kit.at(vec3(ENTRANCE[0] - 5.0, 0.0, z0 + 0.2), 0.0));
}

/// Kerb stones around something, black and white by turns.
fn kerb(kit: &mut Kit<'_>, [x0, z0, x1, z1]: [f32; 4], high: f32) {
    let wide = 0.15_f32.min(0.5 * (z1 - z0).min(x1 - x0));
    let sides = [([x0, z0], [x1, z0 + wide]), ([x0, z1 - wide], [x1, z1]), ([x0, z0 + wide], [x0 + wide, z1 - wide]), ([x1 - wide, z0 + wide], [x1, z1 - wide])];
    for (index, (low, top)) in sides.into_iter().enumerate() {
        if index > 0 && z1 - z0 < 0.4 {
            // It is a single row of them.
            break;
        }
        let long = (top[0] - low[0]).max(top[1] - low[1]);
        let count = if kit.sees(0.17) { (long / 0.5).round().max(1.0) as usize } else { 1 };
        let along = top[0] - low[0] > top[1] - low[1];
        for one in 0..count {
            let [a, b] = [one, one + 1].map(|it| it as f32 / count as f32);
            let (from, to) = if along {
                (vec3(low[0] + long * a, -0.2, low[1]), vec3(low[0] + long * b, high, top[1]))
            } else {
                (vec3(low[0], -0.2, low[1] + long * a), vec3(top[0], high, low[1] + long * b))
            };
            kit.block(from, to, if count == 1 { WHITE.shaded(0.6) } else if one % 2 == 0 { WHITE } else { BLACK });
        }
    }
}

/// The wall with the name of the temple in letters of brass.
fn name_wall(kit: &mut Kit<'_>) {
    let half = 3.0;
    let step = |height: f32, grow: f32, paint: Paint| Step { height, grow, paint };
    let steps = [step(-0.6, 0.12, RUBBLE), step(0.42, 0.12, CEMENT), step(0.50, 0.12, CEMENT), step(0.50, 0.0, LAVA.shaded(1.15)), step(1.78, 0.0, CEMENT), step(1.78, 0.08, CEMENT), step(1.94, 0.08, CEMENT), step(1.94, 0.0, CEMENT), step(2.02, -0.06, CEMENT)];
    kit.stack(Vec3::ZERO, &Outline::rectangle(vec2(half, 0.24)), &steps, [0.7, 1.0]);
    kit.solid(vec3(-half, 0.0, -0.36), vec3(half, 2.0, 0.36), false);
    for side in [-1.0, 1.0f32] {
        kit.garden_pillar(vec3(side * (half + 0.32), 0.0, 0.0), 2.7);
    }
    if !kit.sees(0.3) {
        return;
    }
    let brass = Paint::new(look::PAINT, [212, 170, 84]).aged(0.1).with([130, 0, 0]);
    let mut kit = kit.little();
    let line = |kit: &mut Kit<'_>, text: &str, y: f32, size: f32| {
        kit.centred(Hand::Heavy, text, [size, 5.5], &|it: Vec2| vec3(it.x, y + it.y, -0.252), Vec3::NEG_Z, brass);
    };
    line(&mut kit, "PURA LUHUR", 1.30, 0.42);
    line(&mut kit, "ULUKARANG", 0.68, 0.72);
}

/// The plaza with the counter for tickets, a few stalls, and the board that tells the story of the temple.
pub(super) fn plaza(kit: &mut Kit<'_>) {
    let dice = Dice::new(9823);
    let mut kit = kit.at(Vec3::Y * BASE, 0.0);
    floor(&mut kit, [PLAZA[0], PLAZA[1] + 0.004, PLAZA[2], PLAZA[3]], PATH);
    let at = |x: f32, z: f32| vec3(x, 0.0, z);
    tickets(&mut kit.at(at(TICKETS.x, TICKETS.y), -FRAC_PI_2));
    board(&mut kit.at(at(6.9, 54.4), 0.0));
    // A bed of stone behind the board, and one beside the way to the pond.
    kit.rubble_wall(&[at(4.4, 52.2), at(4.4, 58.4), at(11.0, 58.4), at(11.0, 52.2)], 0.48, RUBBLE);
    kit.hedge(at(5.2, 57.4), at(10.2, 57.4), 1.0, 0.9, true, &dice);
    kit.plant("frangipani", at(5.6, 56.4), 1.05, 77);
    kit.plant("frangipani", at(9.9, 56.2), 0.95, 1213);
    // Somebody sells cold drinks, corn from the grill, hats and fans.
    kit.stall(at(19.4, 46.4), 2.6, &mut dice.fork(4));
    kit.food_cart(at(15.6, 45.5), PI, 1, &mut dice.fork(5));
    kit.prop(Prop::PlasticChair, at(20.9, 47.8), 2.4);
    kit.prop(Prop::PlasticChair, at(16.9, 45.2), -0.5);
    kit.prop(Prop::IceChest, at(18.0, 45.2), PI);
    kit.prop(Prop::WheelieBin, at(21.4, 50.9), -FRAC_PI_2);
    for (x, z, turn) in [(-5.3, 50.9, 0.0), (9.0, 45.0, PI)] {
        kit.stone_seat(at(x, z), turn, 1.0);
    }
    kit.street_lamp(at(11.2, 44.7), PI);
    kit.lantern_of_stone(at(-3.4, 51.4));
    kit.lantern_of_stone(at(3.4, 51.4));
    for (x, z) in [(3.6, 50.9), (-3.2, 50.8)] {
        kit.canang(at(x, z) + Vec3::Y * 0.004, 1, &dice.fork(x as u32));
    }
    // Monkeys know where there is something to eat.
    kit.macaque(at(14.1, 44.6), 1.5, 0.9);
    kit.macaque_walks(at(12.7, 46.9), 1.2, 1.05);
    // Those who wait for the rest of their group.
    kit.gathers(at(3.0, 47.0));
    for (x, z, way) in [(9.6, 47.4, vec2(-0.6, 0.8)), (10.6, 48.1, vec2(-1.0, 0.2)), (4.7, 47.2, vec2(0.3, 1.0))] {
        kit.customer(at(x, z), way.normalize());
    }
}

/// The counter, in an open pavilion. Behind it hang the purple sarongs and the yellow sashes that every visitor gets.
fn tickets(kit: &mut Kit<'_>) {
    const FLOOR: f32 = 0.12;
    kit.open_hall(&Hall { half: vec2(2.5, 1.9), floor: FLOOR, tall: 2.75, posts: [3, 2], kind: Posts::Wood, cover: ORANGE, over: 0.8, rise: 1.7, crown: 0.6 });
    let wood = Paint::new(look::WOOD, [142, 100, 66]);
    let mut kit = kit.at(Vec3::Y * FLOOR, 0.0);
    // The counter along its front and one side.
    let (low, high) = (vec3(-2.15, 0.0, -1.52), vec3(1.05, 1.02, -0.94));
    kit.solid(low, high, true);
    if kit.sees(0.5) {
        kit.block(low + vec3(0.05, 0.0, 0.05), high - vec3(0.05, 0.05, 0.05), Paint::new(look::PANEL, [136, 94, 60]));
        kit.block_shaded(vec3(low.x, 0.97, low.z), high, wood, [0.8, 0.95], true);
    }
    // The back wall with rails for the cloth.
    let back = 1.62;
    kit.solid(vec3(-2.2, 0.0, back - 0.06), vec3(2.2, 2.5, back + 0.06), true);
    if kit.sees(1.0) {
        kit.block(vec3(-2.2, 0.0, back - 0.05), vec3(2.2, 2.45, back + 0.05), Paint::new(look::WOOD, [120, 84, 56]));
    }
    if kit.sees(0.25) {
        let purple = [Paint::new(look::CLOTH, [92, 42, 128]), Paint::new(look::CLOTH, [112, 54, 146]), Paint::new(look::CLOTH, [78, 38, 116])];
        let mut kit = kit.little();
        for (row, y) in [2.25, 1.22].into_iter().enumerate() {
            kit.beam(vec3(-2.05, y, back - 0.24), vec3(2.05, y, back - 0.24), 0.035, 0.035, DARK_WOOD);
            for one in 0..26 {
                let x = -1.98 + 0.158 * one as f32;
                let paint = if row == 1 && one % 5 > 2 { YELLOW } else { purple[(one * 7 + row) % 3] };
                let long = if row == 1 && one % 5 > 2 { 0.72 } else { 0.92 };
                // Each hangs folded over the rail, not quite as straight as the next.
                let lean = 0.02 * ((one * 5 + row) as f32).sin();
                kit.block_shaded(vec3(x - 0.066, y - long, back - 0.285 + lean), vec3(x + 0.066, y + 0.024, back - 0.195 + lean), paint, [0.5, 0.85], true);
            }
        }
    }
    kit.keeper(vec3(-0.4, 0.0, -0.45), vec2(0.0, -1.0), [236, 234, 228]);
    kit.keeper(vec3(1.55, 0.0, 0.35), vec2(0.0, -1.0), [236, 234, 228]);
    kit.customer(vec3(-0.5, -FLOOR, -2.7), vec2(0.0, 1.0));
    // What it costs.
    if kit.near() {
        let mut kit = kit.little();
        let (y0, y1, z) = (1.72, 2.42, -1.60);
        kit.block_shaded(vec3(0.95, y0, z - 0.015), vec3(2.12, y1, z + 0.015), Paint::new(look::PAINT, [34, 58, 48]).aged(0.05).with([70, 0, 0]), [0.8, 0.9], true);
        let ink = Paint::new(look::PAINT, [236, 232, 220]).aged(0.05);
        for (index, text) in ["TICKETS", "ADULT 50K", "CHILD 30K", "FIRE DANCE 150K"].into_iter().enumerate() {
            let y = y1 - 0.15 - 0.155 * index as f32;
            kit.centred(Hand::Print, text, [if index == 0 { 0.13 } else { 0.11 }, 1.05], &|it: Vec2| vec3(1.535 + it.x, y + it.y, z - 0.019), Vec3::NEG_Z, ink);
        }
    }
    kit.lamp(vec3(0.0, 2.5, -0.3), Lamp::WARM * 6.0, 7.0);
}

/// The board of black granite in a frame of white limestone, with the name of the temple and its story in letters of gold.
fn board(kit: &mut Kit<'_>) {
    const HALF: f32 = 1.42;
    const TALL: f32 = 3.45;
    let white = Paint::new(look::PARAS, [226, 222, 210]).aged(0.25);
    let step = |height: f32, grow: f32, paint: Paint| Step { height, grow, paint };
    let pebbles = Paint::new(look::ROCK, [214, 206, 188]).aged(0.25);
    kit.stack(Vec3::ZERO, &Outline::rectangle(vec2(HALF, 0.30)), &[step(-0.6, 0.10, pebbles), step(0.72, 0.10, white), step(0.72, 0.13, white), step(0.80, 0.13, white), step(0.80, 0.0, white), step(TALL - 0.14, 0.0, white), step(TALL - 0.14, 0.07, white), step(TALL, 0.07, white)], [0.75, 1.0]);
    kit.solid(vec3(-HALF, 0.0, -0.40), vec3(HALF, TALL, 0.40), false);
    if !kit.sees(0.5) {
        return;
    }
    let mut kit = kit.little();
    let granite = Paint::new(look::PAINT, [22, 23, 26]).aged(0.05).with([215, 0, 0]);
    let gold = Paint::new(look::PAINT, [212, 172, 84]).aged(0.05).with([110, 0, 0]);
    let front = -0.312;
    kit.block_shaded(vec3(-1.04, 1.0, front), vec3(1.04, TALL - 0.36, -0.28), granite, [0.85, 0.95], true);
    let mut line = |hand: Hand, text: &str, [x, y]: [f32; 2], [size, wide]: [f32; 2]| {
        kit.centred(hand, text, [size, wide], &|it: Vec2| vec3(x + it.x, y + it.y, front - 0.004), Vec3::NEG_Z, gold);
    };
    line(Hand::Heavy, "PURA LUHUR", [0.0, 2.80], [0.24, 1.6]);
    line(Hand::Heavy, "ULUKARANG", [0.0, 2.50], [0.36, 1.8]);
    let story = [
        "ON THIS ROCK, SEVENTY METRES", "ABOVE THE WAVES, THE PRIEST", "EMPU KARANG BUILT A SHRINE", "A THOUSAND YEARS AGO. IT IS ONE", "OF THE SIX TEMPLES THAT KEEP", "THE ISLAND FROM EVIL.", "",
        "WHOEVER ENTERS WEARS A SARONG", "AND A SASH. PLEASE KEEP YOUR", "VOICE LOW DURING PRAYERS.", "",
        "BEWARE OF THE MONKEYS. THEY", "TAKE GLASSES, HATS AND PHONES,", "AND GIVE THEM BACK FOR FRUIT.",
    ];
    for (index, text) in story.into_iter().enumerate() {
        line(Hand::Print, text, [0.0, 2.24 - 0.086 * index as f32], [0.082, 1.82]);
    }
    // On its back stands what visitors have to keep to.
    let mut kit = kit.at(Vec3::ZERO, PI);
    kit.block_shaded(vec3(-1.04, 1.0, front), vec3(1.04, TALL - 0.36, -0.28), granite, [0.85, 0.95], true);
    let rules = ["DRESS WITH RESPECT", "NO DRONES ABOVE THE TEMPLE", "DO NOT CLIMB THE WALLS", "DO NOT FEED THE MONKEYS", "STAY BEHIND THE RAILINGS", "TAKE YOUR RUBBISH HOME"];
    let mut line = |hand: Hand, text: &str, y: f32, [size, wide]: [f32; 2]| {
        kit.centred(hand, text, [size, wide], &|it: Vec2| vec3(it.x, y + it.y, front - 0.004), Vec3::NEG_Z, gold);
    };
    line(Hand::Heavy, "FOR OUR VISITORS", 2.66, [0.20, 1.8]);
    for (index, text) in rules.into_iter().enumerate() {
        line(Hand::Print, text, 2.32 - 0.20 * index as f32, [0.105, 1.82]);
    }
}

impl Kit<'_> {
    /// One half of a split gate of rubble and coral stone, from the origin outwards along x.
    fn gate_half(&mut self, tall: f32) {
        const HALF: [[f32; 2]; 12] = [[-0.12, 0.42], [0.12, 0.42], [0.12, 0.36], [0.44, 0.35], [0.44, 0.40], [0.50, 0.40], [0.50, 0.28], [0.68, 0.26], [0.68, 0.31], [0.73, 0.31], [0.73, 0.17], [1.0, 0.03]];
        let shape = HALF.map(|[y, far]| [y * tall, 0.0, far * tall]);
        let deep = 0.09 * tall;
        self.cut_out(&shape, [-deep, deep], CARVED.body, &Dice::new(9824));
        self.solid(vec3(0.0, -0.2, -deep), vec3(0.42 * tall, 0.6 * tall, deep), false);
        if self.sees(0.3) {
            let mut kit = self.little();
            for (y, x) in [(0.50, 0.37), (0.73, 0.28)] {
                kit.leaf(vec3(x * tall, y * tall, 0.0), vec2(1.0, 0.0), 0.09 * tall, CARVED.trim);
            }
        }
    }
}
