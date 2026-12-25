//! Its front: edges that are rounded, with lines that run around them, a canopy whose letters are
//! half lost, the tall letters above it, and a ticket window between two double doors.

use std::f32::consts::{FRAC_PI_2, TAU};

use glam::{Vec2, Vec3, vec2, vec3};

use super::posters::poster;
use super::{BLACK, BRASS, CORAL, CREAM, DARK, DOORS, FLOOR, FOYER_DAY, FOYER_TOP, FRONT, GLASS, HALF, IRON, MINT, RED, ROUND, TERRAZZO, THICK, TOP, WALLS, WHITE, foyer};
use crate::Prop;
use crate::inside::{Coat, Gap, Light, Partition};
use crate::lettering::{Hand, width};
use crate::masks::disc;
use crate::merak::tail;
use crate::mesh::{Kit, Paint, look};

/// Where the canopy begins and ends, half as wide as it is, how far it reaches to the street, and
/// how round its corners are.
const CANOPY: [f32; 2] = [3.20, 4.05];
const CANOPY_HALF: f32 = 7.6;
const CANOPY_EDGE: f32 = 1.25;
const CANOPY_ROUND: f32 = 0.9;
/// The middle of the front, which stands out a little and is higher than the rest.
const BAY: f32 = 5.4;
const BAY_FACE: f32 = 3.42;
const BAY_TOP: f32 = 10.6;
/// The upper edge of the glass above the doors.
const GLASS_TOP: f32 = 3.08;
/// Half as wide as the hole behind the ticket window, how high it is, and how far the window
/// bulges out.
const BOOTH: [f32; 3] = [1.12, 2.28, 0.86];
/// The tall letters: where the face of the first one begins, how far it is from one to the next,
/// how wide and high they are, where their feet are, and how thick a stroke is.
const LETTERS: [f32; 3] = [-5.18, 2.22, 1.48];
const LETTER_FOOT: f32 = 4.42;
const LETTER_HIGH: f32 = 2.55;
const STROKE: f32 = 0.31;
const LETTER_FACE: f32 = 2.02;

/// The line of the front from its left edge around both corners to its right one, this far in
/// front of the wall.
pub(super) fn line(out: f32, steps: usize) -> Vec<Vec2> {
    let radius = ROUND + out;
    let place = move |turn: f32, side: f32| vec2(side * (HALF - ROUND + radius * turn.sin()), FRONT + ROUND - radius * turn.cos());
    let turns = (0..=steps).map(move |it| it as f32 / steps as f32 * FRAC_PI_2);
    turns.clone().rev().map(|it| place(it, -1.0)).chain(turns.map(|it| place(it, 1.0))).collect()
}

pub(super) fn front(kit: &mut Kit<'_>) {
    wall(kit);
    canopy(kit);
    booth(kit);
    for index in 0..5 {
        letter(kit, index);
    }
    if kit.sees(0.2) {
        name(&mut kit.little());
        around_the_doors(kit);
        cases(kit);
        wear(kit);
    }
}

/// Its wall, from the left side of the house to the right one, and the bay in its middle.
fn wall(kit: &mut Kit<'_>) {
    let side = HALF - ROUND;
    let middle = FRONT + 0.5 * THICK;
    let base = MINT.shaded(0.62).aged(0.95);
    let lobby = Coat { low: foyer::LOW, edge: foyer::EDGE, high: foyer::HIGH, light: Light::Day(FOYER_DAY) };
    let below = Coat { low: base, edge: 0.95, high: CREAM, light: Light::Open([0.62, 0.36]) };
    let door = |at: f32| Gap { along: [side + at - 0.5 * DOORS[1], side + at + 0.5 * DOORS[1]], up: [0.0, GLASS_TOP] };
    let gaps = [door(-DOORS[0]), Gap { along: [side - BOOTH[0], side + BOOTH[0]], up: [0.0, BOOTH[1]] }, door(DOORS[0])];
    let straight = Partition { from: vec2(-side, middle), to: vec2(side, middle), low: 0.0, high: CANOPY[1], thick: THICK, outer: below, inner: lobby, gaps: &gaps };
    kit.partition(&straight);
    let above = Coat { light: Light::Open([0.85, 1.0]), ..below };
    let hidden = Coat { low: CREAM, high: CREAM.shaded(0.7), light: Light::Open([0.2, 0.9]), ..below };
    kit.partition(&Partition { low: CANOPY[1], high: TOP, outer: above, inner: hidden, gaps: &[], ..straight });
    let steps = kit.round(12);
    for side in [-1.0, 1.0] {
        let mut bend = |radius: f32, [low, high]: [f32; 2], out: f32, open: f32, paint: Paint| {
            let middle = vec2(side * (HALF - ROUND), FRONT + ROUND);
            let at = |u: f32, v: f32| {
                let turn = u * FRAC_PI_2;
                vec3(middle.x + side * radius * turn.sin(), high - (high - low) * v, middle.y - radius * turn.cos())
            };
            let way = |it: Vec3| vec3(it.x - middle.x, 0.0, it.z - middle.y) * out;
            kit.surface([steps, 1], vec2(radius * FRAC_PI_2, high - low), &at, &way, open, paint);
        };
        bend(ROUND, [0.0, 0.95], 1.0, 0.7, base);
        bend(ROUND, [0.95, TOP], 1.0, 0.92, CREAM);
        bend(ROUND - THICK, [FLOOR, foyer::EDGE], -1.0, 0.27, foyer::LOW);
        bend(ROUND - THICK, [foyer::EDGE, FOYER_TOP], -1.0, 0.27, foyer::HIGH);
        bend(ROUND - THICK, [WALLS - 0.1, TOP], -1.0, 0.8, CREAM.shaded(0.7));
        // Three lines run around the edge, from the bay to the side.
        let lines = [5.05, 5.45, 5.85];
        for low in lines {
            bend(ROUND + 0.04, [low, low + 0.17], 1.0, 0.95, CORAL);
        }
        for low in lines {
            let ends = [BAY, HALF - ROUND].map(|it| side * it);
            kit.block_shaded(vec3(ends[0].min(ends[1]), low, FRONT - 0.04), vec3(ends[0].max(ends[1]), low + 0.17, FRONT), CORAL, [0.95; 2], true);
        }
        let end = vec3(side * (HALF - THICK), WALLS - 0.1, FRONT + ROUND);
        kit.face([end, end.with_x(side * HALF), vec3(side * HALF, TOP, end.z), vec3(end.x, TOP, end.z)], Vec3::Z, 0.8, CREAM);
    }
    // A coping of concrete on top of it.
    let (outer, inner) = (line(0.07, steps), line(-THICK - 0.05, steps));
    for index in 0..outer.len() - 1 {
        let [a, b, c, d] = [outer[index], outer[index + 1], inner[index + 1], inner[index]];
        kit.face([a, b, c, d].map(|it| vec3(it.x, TOP + 0.10, it.y)), Vec3::Y, 1.0, CREAM.shaded(0.8).aged(1.0));
        kit.upright(a, b, TOP - 0.04, TOP + 0.10, [0.9, 1.0], CREAM.shaded(0.88).aged(1.0));
    }
    kit.block(vec3(-BAY, CANOPY[1], BAY_FACE), vec3(BAY, BAY_TOP, FRONT + THICK + 0.25), MINT);
    kit.block_shaded(vec3(-BAY - 0.08, BAY_TOP - 0.02, BAY_FACE - 0.10), vec3(BAY + 0.08, BAY_TOP + 0.12, FRONT + THICK + 0.33), CREAM.shaded(0.85).aged(1.0), [0.9, 1.0], true);
    for fin in 0..12 {
        let x = -4.95 + 0.9 * fin as f32;
        kit.block_shaded(vec3(x - 0.055, CANOPY[1], BAY_FACE - 0.26), vec3(x + 0.055, BAY_TOP - 0.02, BAY_FACE), CREAM, [0.8, 1.0], false);
    }
}

/// The name of what it is, in letters of sheet metal on two rails. One of them has come loose.
fn name(kit: &mut Kit<'_>) {
    let z = BAY_FACE - 0.31;
    for y in [8.02, 8.47] {
        kit.beam(vec3(-2.75, y, z + 0.03), vec3(2.75, y, z + 0.03), 0.04, 0.04, IRON);
    }
    let size = 1.08;
    let letters = ["B", "I", "O", "S", "K", "O", "P"];
    let wides = letters.map(|it| width(Hand::Heavy, it) * size + 0.10);
    let mut x = -0.5 * wides.iter().sum::<f32>();
    for (index, (letter, wide)) in letters.iter().zip(wides).enumerate() {
        let lean = if index == 5 { -0.16 } else { 0.0 };
        let turned = Vec2::from_angle(lean);
        let foot = vec3(x + 0.5 * wide, 7.86 + 0.5 * lean, z);
        for (back, paint) in [(0.0, CORAL), (0.035, CORAL.shaded(0.35))] {
            let at = |it: Vec2| foot + turned.rotate(it).extend(back) + vec3(0.6 * back, -0.6 * back, 0.0);
            kit.centred(Hand::Heavy, letter, [size, 2.0], &at, Vec3::NEG_Z, paint);
        }
        x += wide;
    }
}

/// The edge of the canopy on the plan, from the wall on the left to the wall on the right.
fn canopy_edge(steps: usize) -> Vec<Vec2> {
    let corner = |side: f32| {
        (0..=steps).map(move |it| it as f32 / steps as f32 * FRAC_PI_2).map(move |turn| {
            vec2(side * (CANOPY_HALF - CANOPY_ROUND * (1.0 - turn.cos())), CANOPY_EDGE + CANOPY_ROUND * (1.0 - turn.sin()))
        })
    };
    let mut right: Vec<Vec2> = corner(1.0).collect();
    right.reverse();
    [vec2(-CANOPY_HALF, FRONT)].into_iter().chain(corner(-1.0)).chain(right).chain([vec2(CANOPY_HALF, FRONT)]).collect()
}

fn canopy(kit: &mut Kit<'_>) {
    let [low, high] = CANOPY;
    let edge = canopy_edge(kit.round(8).min(8));
    let concrete = CREAM.shaded(0.9).aged(1.0);
    kit.fan(&edge.iter().map(|it| vec3(it.x, high, it.y)).collect::<Vec<_>>(), Vec3::Y, 1.0, concrete);
    kit.fan(&edge.iter().map(|it| vec3(it.x, low, it.y)).collect::<Vec<_>>(), Vec3::NEG_Y, 0.34, WHITE.shaded(0.86).aged(0.9));
    for pair in edge.windows(2) {
        kit.upright(pair[0], pair[1], low, high, [0.8, 1.0], MINT);
        if kit.sees(0.2) {
            for (from, to, out) in [(low - 0.02, low + 0.07, 0.03), (high - 0.05, high + 0.05, 0.05)] {
                let push = crate::mesh::out_of(pair[0], pair[1]) * out;
                let [a, b] = [pair[0] + push, pair[1] + push];
                kit.upright(a, b, from, to, [0.9, 1.0], CORAL);
                kit.face([vec3(a.x, to, a.y), vec3(b.x, to, b.y), vec3(pair[1].x, to, pair[1].y), vec3(pair[0].x, to, pair[0].y)], Vec3::Y, 1.0, CORAL);
            }
        }
    }
    // Rods of iron carry it.
    for x in [-6.6, 6.6] {
        kit.tube(&[vec3(x, high, CANOPY_EDGE + 0.25), vec3(x, 7.1, FRONT)], &[0.03], kit.sides(8), IRON);
    }
    board(kit);
    if kit.near() {
        sockets(&mut kit.little());
    }
}

/// The board on its edge: panels that were lit from behind, and what is left of its last words.
fn board(kit: &mut Kit<'_>) {
    let (half, low, high, z) = (6.30, 3.33, 3.94, CANOPY_EDGE - 0.07);
    let panel = Paint::new(look::PAINT, [226, 214, 172]).with([70, 0, 0]).aged(0.75);
    kit.block_shaded(vec3(-half, low, z), vec3(half, high, CANOPY_EDGE), panel, [0.9, 1.0], true);
    if !kit.sees(0.2) {
        return;
    }
    let mut kit = kit.little();
    // One panel is gone.
    let gone = [half - 2.52, half - 1.26];
    kit.face([vec3(gone[0], low + 0.03, z - 0.003), vec3(gone[1], low + 0.03, z - 0.003), vec3(gone[1], high - 0.03, z - 0.003), vec3(gone[0], high - 0.03, z - 0.003)], Vec3::NEG_Z, 0.35, DARK);
    kit.tube(&[vec3(gone[0] + 0.05, 3.72, z - 0.012), vec3(gone[1] - 0.05, 3.70, z - 0.012)], &[0.013], 6, WHITE);
    for y in [low, low + 0.06, high - 0.06, high] {
        kit.beam(vec3(-half, y, z - 0.008), vec3(half, y, z - 0.008), 0.02, 0.018, IRON);
    }
    for joint in 0..=10 {
        let x = -half + 1.26 * joint as f32;
        kit.beam(vec3(x, low, z - 0.006), vec3(x, high, z - 0.006), 0.022, 0.016, IRON);
    }
    let words = "SAMPAI JUMPA LAGI";
    let (size, pitch) = (0.56, 0.69);
    let ghost = Paint { colour: [206, 196, 158], ..panel };
    for (index, letter) in words.char_indices().filter(|it| it.1 != ' ') {
        let x = (index as f32 - 8.0) * pitch - 0.35;
        let lost = matches!(index, 3 | 8 | 14);
        if x > gone[0] - 0.2 && x < gone[1] + 0.2 {
            continue;
        }
        let lean = if index == 9 { 0.22 } else { 0.012 * ((index * 7) % 5) as f32 - 0.02 };
        let foot = vec3(x, 3.445 - if index == 9 { 0.05 } else { 0.0 }, z - if lost { 0.002 } else { 0.012 });
        let turned = Vec2::from_angle(lean);
        let paint = if lost { ghost } else { BLACK };
        kit.centred(Hand::Heavy, &letter.to_string(), [size, 1.0], &|it| foot + turned.rotate(it).extend(0.0), Vec3::NEG_Z, paint);
    }
}

/// Bulbs below the canopy. None of them shines, and some are gone.
fn sockets(kit: &mut Kit<'_>) {
    let y = CANOPY[0] - 0.004;
    for row in 0..3 {
        for column in 0..15 {
            let at = vec3(-6.65 + 0.95 * column as f32, y, 1.75 + 0.62 * row as f32);
            let ring: Vec<Vec3> = (0..10).map(|it| Vec2::from_angle(it as f32 * TAU / 10.0) * 0.085).map(|it| at + vec3(it.x, 0.0, it.y)).collect();
            kit.fan(&ring, Vec3::NEG_Y, 0.3, BRASS.shaded(0.8));
            if (row * 15 + column) * 7 % 11 > 3 {
                let bulb = [(0.0, -0.105), (0.030, -0.098), (0.046, -0.070), (0.040, -0.035), (0.022, 0.0)];
                kit.lathe(at, &bulb, 8, Paint::new(look::PAINT, [148, 142, 124]).with([170, 0, 0]).aged(0.5));
            } else {
                let hole: Vec<Vec3> = ring.iter().map(|it| at + (*it - at) * 0.45 - Vec3::Y * 0.002).collect();
                kit.fan(&hole, Vec3::NEG_Y, 0.1, DARK);
            }
        }
    }
}

/// The lines along the middle of the strokes of each letter, for a letter that is one wide and
/// one high.
fn strokes(index: usize) -> Vec<Vec<Vec2>> {
    let line = |places: &[(f32, f32)]| places.iter().map(|&(x, y)| vec2(x, y)).collect::<Vec<_>>();
    match index {
        0 => vec![line(&[(0.0, 1.0), (0.0, 0.33), (0.06, 0.16), (0.22, 0.045), (0.5, 0.0), (0.78, 0.045), (0.94, 0.16), (1.0, 0.33), (1.0, 1.0)])],
        1 => vec![line(&[(-0.02, 1.0), (1.02, 1.0)]), line(&[(0.5, 0.95), (0.5, 0.0)])],
        3 => vec![
            line(&[(0.0, 0.0), (0.0, 1.0)]),
            line(&[(0.0, 1.0), (0.58, 1.0), (0.84, 0.95), (0.98, 0.84), (0.98, 0.68), (0.84, 0.57), (0.58, 0.52), (0.0, 0.52)]),
            line(&[(0.52, 0.52), (1.0, 0.0)]),
        ],
        _ => vec![line(&[(0.0, 0.0), (0.46, 1.0)]), line(&[(0.54, 1.0), (1.0, 0.0)]), line(&[(0.17, 0.34), (0.83, 0.34)])],
    }
}

/// Where a place in one of the letters is on the front.
fn on_letter(index: usize, at: Vec2) -> Vec2 {
    let [first, pitch, wide] = LETTERS;
    let half = 0.5 * STROKE;
    vec2(first + pitch * index as f32 + half + at.x * (wide - STROKE), LETTER_FOOT + half + at.y * (LETTER_HIGH - STROKE))
}

/// How a line goes on beside itself.
fn beside(line: &[Vec2], away: f32) -> Vec<Vec2> {
    let last = line.len() - 1;
    let across = |index: usize| {
        let way = |a: usize, b: usize| (line[b] - line[a]).normalize_or(Vec2::X);
        let (before, after) = (way(index.saturating_sub(1), index.max(1)), way(index.min(last - 1), (index + 1).min(last)));
        let middle = (before + after).normalize_or(before);
        middle.perp() / middle.dot(before).max(0.5)
    };
    (0..=last).map(|it| line[it] + across(it) * away).collect()
}

/// One of the tall letters: a box of sheet metal whose tubes are dark.
fn letter(kit: &mut Kit<'_>, index: usize) {
    let face = Paint::new(look::PAINT, [206, 190, 150]).with([60, 0, 0]).aged(0.9);
    let edge = CORAL.shaded(0.72).aged(0.9);
    let (front, back) = (LETTER_FACE, LETTER_FACE + 0.24);
    for stroke in strokes(index) {
        let middle: Vec<Vec2> = stroke.iter().map(|it| on_letter(index, *it)).collect();
        let [left, right] = [0.5, -0.5].map(|it| beside(&middle, it * STROKE));
        for at in 0..middle.len() - 1 {
            let four = [left[at], right[at], right[at + 1], left[at + 1]];
            kit.face(four.map(|it| it.extend(front)), Vec3::NEG_Z, 0.95, face);
            kit.face(four.map(|it| it.extend(back)), Vec3::Z, 0.8, edge);
            for (side, inside) in [(&left, &right), (&right, &left)] {
                let out = side[at] - inside[at];
                kit.face([side[at].extend(front), side[at + 1].extend(front), side[at + 1].extend(back), side[at].extend(back)], out.extend(0.0), 0.85, edge);
            }
        }
        let last = middle.len() - 1;
        for (at, next) in [(0, 1), (last, last - 1)] {
            let four = [left[at].extend(front), right[at].extend(front), right[at].extend(back), left[at].extend(back)];
            kit.face(four, (middle[at] - middle[next]).extend(0.0), 0.8, edge);
        }
    }
    // What it stands on.
    let [first, pitch, wide] = LETTERS;
    let x = first + pitch * index as f32;
    if kit.sees(0.2) {
        for at in [x + 0.22, x + wide - 0.22] {
            kit.beam(vec3(at, CANOPY[1], back - 0.05), vec3(at, LETTER_FOOT + 0.3, back - 0.05), 0.06, 0.06, IRON);
            kit.beam(vec3(at, CANOPY[1], back + 0.75), vec3(at, LETTER_FOOT + 1.7, back), 0.045, 0.045, IRON);
        }
        kit.beam(vec3(x - 0.1, LETTER_FOOT - 0.08, back - 0.05), vec3(x + wide + 0.1, LETTER_FOOT - 0.08, back - 0.05), 0.06, 0.06, IRON);
    }
    if kit.near() {
        let glass = Paint::new(look::PAINT, [168, 150, 140]).with([210, 0, 0]).aged(0.5);
        for tube in tubes(index) {
            kit.little().tube(&tube, &[0.017], 6, glass);
        }
    }
}

/// The tubes on one of the letters: two beside each other on every stroke.
fn tubes(index: usize) -> Vec<Vec<Vec3>> {
    let z = LETTER_FACE - 0.035;
    let pair = |stroke: Vec<Vec2>| {
        let mut line: Vec<Vec2> = stroke.iter().map(|it| on_letter(index, *it)).collect();
        // They end a little before the stroke does.
        let last = line.len() - 1;
        let (first, end) = ((line[1] - line[0]).normalize(), (line[last - 1] - line[last]).normalize());
        line[0] += first * 0.05;
        line[last] += end * 0.05;
        [0.065, -0.065].map(|away| beside(&line, away).into_iter().map(|it| it.extend(z)).collect())
    };
    strokes(index).into_iter().flat_map(pair).collect()
}

/// Tubes that never light up again: the letter, and which one on it.
const DEAD: [(usize, usize); 7] = [(0, 1), (1, 2), (2, 4), (2, 5), (3, 5), (4, 0), (4, 5)];

/// The tall letters, as far as they shine: `share` goes from 0 for dark to 1, and they come on
/// one after the other, after they have flickered for a moment. Some never do.
pub(super) fn letters(kit: &mut Kit<'_>, share: f32) {
    let all: Vec<(usize, usize, Vec<Vec3>)> = (0..5).flat_map(|it| tubes(it).into_iter().enumerate().map(move |(at, tube)| (it, at, tube))).collect();
    let alive: Vec<_> = all.into_iter().filter(|it| !DEAD.contains(&(it.0, it.1))).collect();
    let count = alive.len() as f32;
    for (order, (letter, at, tube)) in alive.into_iter().enumerate() {
        let since = share * 1.06 - order as f32 / count;
        let flickers = since < 0.06 && ((since * 400.0) as u32 + at as u32).is_multiple_of(3);
        if since <= 0.0 || flickers {
            continue;
        }
        // Old gas shines weaker in some of them.
        let power = 70 - 13 * ((letter * 5 + at * 3) % 4) as u8;
        let paint = Paint::new(look::NEON, [255, 66, 26]).with([0, power, tail::ALWAYS]);
        kit.little().tube(&tube, &[0.021], 6, paint);
    }
}

/// How much light they shed all together, in front of the bay.
pub(super) fn glow(share: f32) -> [(Vec3, f32); 2] {
    [-2.6, 2.6].map(|x| (vec3(x, LETTER_FOOT + 1.0, 0.4), 5.0 * share.clamp(0.0, 1.0)))
}

/// The bulging window of the ticket booth, from the step up to the canopy.
fn booth(kit: &mut Kit<'_>) {
    let [_, _, deep] = BOOTH;
    let steps = kit.round(12).max(8);
    let place = |turn: f32, out: f32| vec2(-(1.22 + out) * turn.cos(), FRONT - (deep + out) * turn.sin());
    let ring = |out: f32| -> Vec<Vec2> { (0..=steps).map(|it| place(it as f32 / steps as f32 * std::f32::consts::PI, out)).collect() };
    let flat = |line: &[Vec2], y: f32| line.iter().map(|it| vec3(it.x, y, it.y)).collect::<Vec<_>>();
    let plain = ring(0.0);
    let mut band = |line: &[Vec2], [low, high]: [f32; 2], open: [f32; 2], paint: Paint| {
        for pair in line.windows(2) {
            kit.upright(pair[0], pair[1], low, high, open, paint);
        }
    };
    let tiles = Paint::new(look::FLOOR, [150, 62, 50]).aged(0.6);
    band(&plain, [0.0, 1.02], [0.6, 0.55], tiles);
    band(&ring(0.10), [1.02, 1.08], [0.6, 0.6], BRASS);
    band(&plain, [2.26, CANOPY[0] + 0.01], [0.45, 0.32], CORAL);
    if kit.sees(0.05) {
        for y in [0.24, 0.40, 0.56, 2.30, 2.98] {
            let line = ring(0.012);
            for pair in line.windows(2) {
                kit.upright(pair[0], pair[1], y, y + 0.035, [0.6; 2], BRASS);
            }
        }
    }
    let counter = ring(0.10);
    kit.fan(&flat(&counter, 1.08), Vec3::Y, 0.55, TERRAZZO.shaded(1.15));
    kit.fan(&flat(&counter, 1.02), Vec3::NEG_Y, 0.4, TERRAZZO);
    kit.fan(&flat(&plain, 2.26), Vec3::NEG_Y, 0.2, CREAM);
    kit.fan(&flat(&plain, FLOOR + 0.004), Vec3::Y, 0.27, foyer::FLOORING);
    // Its base is hollow, for whoever sits in it.
    for pair in plain.windows(2) {
        kit.upright(pair[1], pair[0], FLOOR, 1.02, [0.24, 0.28], foyer::LOW);
    }
    if !kit.sees(0.2) {
        return;
    }
    let mut kit = kit.little();
    for (index, pair) in plain.windows(2).enumerate() {
        kit.pane(pair[0], pair[1], 1.08, 2.26, 0.5, GLASS);
        if index % 3 == 0 {
            kit.beam(vec3(pair[0].x, 1.08, pair[0].y), vec3(pair[0].x, 2.26, pair[0].y), 0.035, 0.035, BRASS);
        }
    }
    // Where one spoke into it, and where the money went through.
    let z = FRONT - deep - 0.008;
    disc(&mut kit, vec2(0.0, 1.60), vec2(0.10, 0.10), [z, 0.02], [BRASS, BRASS]);
    for hole in 0..7 {
        let at = if hole == 0 { Vec2::ZERO } else { Vec2::from_angle(hole as f32 * TAU / 6.0) * 0.055 };
        disc(&mut kit, vec2(at.x, 1.60 + at.y), vec2(0.013, 0.013), [z - 0.002, 0.001], [DARK, DARK]);
    }
    kit.block_shaded(vec3(-0.24, 1.08, z + 0.005), vec3(0.24, 1.20, z + 0.02), DARK, [0.3; 2], false);
    let bent = |it: Vec2, y: f32| {
        let turn = (-(it.x / 1.24)).clamp(-1.0, 1.0).acos();
        let at = place(turn, 0.008);
        vec3(at.x, y + it.y, at.y)
    };
    kit.centred(Hand::Heavy, "LOKET", [0.50, 1.6], &|it| bent(it, 2.50), Vec3::NEG_Z, CREAM.aged(0.4));
}

/// The frames of both doors with the glass above them.
fn around_the_doors(kit: &mut Kit<'_>) {
    let [away, wide, high] = DOORS;
    let z = FRONT + 0.5 * THICK;
    for x in [-away, away] {
        let (from, to) = (x - 0.5 * wide, x + 0.5 * wide);
        let top = FLOOR + high;
        let mut kit = kit.little();
        for [x0, y0, x1, y1] in [[from, FLOOR, from + 0.05, GLASS_TOP], [to - 0.05, FLOOR, to, GLASS_TOP], [from, top, to, top + 0.07], [from, GLASS_TOP - 0.05, to, GLASS_TOP]] {
            kit.block_shaded(vec3(x0, y0, z - 0.06), vec3(x1, y1, z + 0.06), RED, [0.5, 0.4], true);
        }
        kit.pane(vec2(from + 0.05, z), vec2(to - 0.05, z), top + 0.07, GLASS_TOP - 0.05, 0.4, GLASS);
        for bar in 1..4 {
            let at = from + wide * bar as f32 / 4.0;
            kit.beam(vec3(at, top + 0.06, z), vec3(at, GLASS_TOP - 0.04, z), 0.03, 0.03, RED);
        }
    }
}

/// Both double doors to the street, with a round window in each leaf.
pub(super) fn doors(kit: &mut Kit<'_>, open: f32) {
    let [away, wide, high] = DOORS;
    let turn = open.clamp(0.0, 1.0) * 1.48;
    let leaf = 0.5 * wide - 0.056;
    for x in [-away, away] {
        for side in [-1.0, 1.0] {
            let hinge = vec3(x + side * (0.5 * wide - 0.052), FLOOR, FRONT + 0.5 * THICK);
            let mut kit = kit.at(hinge, side * turn);
            one_leaf(&mut kit.facing(-side), [leaf, high], 0.42 + 0.1 * open);
        }
    }
}

/// A leaf that hangs at the origin and lies along x.
fn one_leaf(kit: &mut Kit<'_>, [wide, high]: [f32; 2], open: f32) {
    let mut kit = kit.in_shade(open);
    let thick = 0.022;
    let (window, radius) = (vec2(0.5 * wide, 1.62), 0.20);
    // Its two faces have a round hole.
    let count = 20;
    let rim = |it: usize| window + Vec2::from_angle((it as f32 + 0.5) * TAU / count as f32) * radius;
    let border = |it: usize| {
        let way = Vec2::from_angle((it as f32 + 0.5) * TAU / count as f32);
        let reach = [(wide - 0.006 - window.x) / way.x.max(1e-4), (0.004 - window.x) / way.x.min(-1e-4), (high - 0.008 - window.y) / way.y.max(1e-4), (0.012 - window.y) / way.y.min(-1e-4)];
        window + way * reach.into_iter().fold(f32::MAX, f32::min)
    };
    let corners = [vec2(wide - 0.006, high - 0.008), vec2(0.004, high - 0.008), vec2(0.004, 0.012), vec2(wide - 0.006, 0.012)];
    for (side, out) in [(-thick, Vec3::NEG_Z), (thick, Vec3::Z)] {
        for it in 0..count {
            let next = (it + 1) % count;
            kit.face([rim(it), border(it), border(next), rim(next)].map(|at| at.extend(side)), out, 1.0, RED);
            // Where the border goes around a corner a piece is left.
            let (a, b) = (border(it), border(next));
            if let Some(corner) = corners.iter().find(|at| (at.x - a.x).abs().min((at.y - a.y).abs()) < 1e-3 && (at.x - b.x).abs().min((at.y - b.y).abs()) < 1e-3 && (a.x - b.x).abs() > 1e-3 && (a.y - b.y).abs() > 1e-3) {
                kit.tri([a, *corner, b].map(|at| at.extend(side)), out, 1.0, RED);
            }
        }
        // Brass where feet and hands have pushed it for years, and a bar across it.
        let (a, b) = (side.min(side * 1.12), side.max(side * 1.12));
        kit.block_shaded(vec3(0.05, 0.04, a), vec3(wide - 0.05, 0.30, b), BRASS, [0.9; 2], true);
        let bar = side * 3.2;
        kit.tube(&[vec3(0.14, 1.02, side), vec3(0.14, 1.02, bar), vec3(wide - 0.12, 1.02, bar), vec3(wide - 0.12, 1.02, side)], &[0.014], 8, BRASS);
        let ring: Vec<Vec3> = (0..=count).map(|it| rim(it % count).extend(side)).collect();
        kit.tube(&ring, &[0.012], 6, BRASS);
    }
    for (x, out) in [(0.004, Vec3::NEG_X), (wide - 0.006, Vec3::X)] {
        kit.face([vec3(x, 0.012, -thick), vec3(x, 0.012, thick), vec3(x, high - 0.008, thick), vec3(x, high - 0.008, -thick)], out, 0.8, RED);
    }
    for it in 0..count {
        let (a, b) = (rim(it), rim((it + 1) % count));
        kit.face([a.extend(-thick), b.extend(-thick), b.extend(thick), a.extend(thick)], (window - a).extend(0.0), 0.8, RED);
    }
    let glass: [Vec3; 4] = [vec2(-1.0, -1.0), vec2(1.0, -1.0), vec2(1.0, 1.0), vec2(-1.0, 1.0)].map(|it| (window + it * radius * 0.99).extend(0.0));
    kit.glass(glass, Vec3::NEG_Z, 0.8, GLASS);
}

/// Glass cases with what was shown last, bleached by the sun.
fn cases(kit: &mut Kit<'_>) {
    let z = FRONT;
    for (index, (from, to)) in [(-6.98, -5.32), (-2.54, -1.52), (1.52, 2.54), (5.32, 6.98)].into_iter().enumerate() {
        let (low, high) = (1.02, 2.52);
        let mut kit = kit.little();
        let felt = Paint::new(look::CLOTH, [74, 88, 78]).aged(0.8);
        kit.face([vec3(from, low, z - 0.004), vec3(to, low, z - 0.004), vec3(to, high, z - 0.004), vec3(from, high, z - 0.004)], Vec3::NEG_Z, 0.5, felt);
        for [x0, y0, x1, y1] in [[from, low - 0.05, to, low], [from, high, to, high + 0.05], [from - 0.05, low - 0.05, from, high + 0.05], [to, low - 0.05, to + 0.05, high + 0.05]] {
            kit.block_shaded(vec3(x0, y0, z - 0.11), vec3(x1, y1, z), BRASS, [0.7, 0.6], true);
        }
        if kit.near() {
            let count = if to - from > 1.3 { 2 } else { 1 };
            for at in 0..count {
                let film = [0, 1, 2, 3, 4, 0][index + if index == 3 { at + 1 } else { usize::from(index > 0) + at }];
                let middle = from + (to - from) * (at as f32 + 0.5) / count as f32;
                let lean = [0.0, 0.03, -0.02, 0.0][(index + at) % 4];
                poster(&mut kit.at(vec3(middle, low + 0.13, z - 0.008), 0.0), film, 0.72, lean);
            }
        }
        // The glass of one of them is broken.
        if index != 2 {
            kit.pane(vec2(from, z - 0.09), vec2(to, z - 0.09), low, high, 0.55, GLASS);
        } else {
            let edge = [vec3(from, low, z - 0.09), vec3(to, low, z - 0.09), vec3(to, low + 0.35, z - 0.09), vec3(from, low + 0.95, z - 0.09)];
            kit.glass(edge, Vec3::NEG_Z, 0.55, GLASS);
        }
    }
}

/// What years without anybody have done to it: ferns in the cracks, a pipe that has come loose,
/// and rubbish that the wind has blown to the doors.
fn wear(kit: &mut Kit<'_>) {
    for (asset, place, scale, luck) in [
        ("fern", vec3(-7.0, CANOPY[1], 2.3), 0.55, 3),
        ("grass", vec3(5.6, CANOPY[1], 2.9), 0.5, 5),
        ("weed", vec3(6.7, CANOPY[1], 2.0), 0.6, 2),
        ("fern", vec3(7.8, TOP + 0.05, 3.9), 0.6, 6),
        ("grass", vec3(-5.7, TOP + 0.05, 3.7), 0.45, 1),
        ("weed", vec3(-9.7, 0.0, 6.6), 0.5, 4),
        ("grass", vec3(9.8, 0.0, 6.2), 0.5, 7),
    ] {
        kit.plant(asset, place, scale, luck);
    }
    let mut kit = kit.little();
    let pipe = CREAM.shaded(0.7).aged(1.0);
    kit.tube(&[vec3(-7.35, TOP - 0.2, FRONT - 0.02), vec3(-7.35, 5.0, FRONT - 0.05), vec3(-7.42, 4.35, FRONT - 0.14)], &[0.05], 8, pipe);
    if !kit.near() {
        return;
    }
    // The current: a grey box with its meter, and a cable that comes down to it.
    kit.block(vec3(7.24, 1.35, FRONT - 0.12), vec3(7.62, 1.92, FRONT + 0.06), Paint::new(look::PAINT, [122, 126, 124]).with([60, 0, 0]).aged(0.8));
    kit.tube(&[vec3(7.42, 1.92, FRONT - 0.03), vec3(7.42, 3.2, FRONT - 0.03)], &[0.014], 6, BLACK);
    let paper = |colour: [u8; 3]| Paint::new(look::PAINT, colour).with([10, 0, 0]).aged(0.7);
    for (x, z, turn, size, colour) in [(-4.6, 3.2, 0.4, 0.15, [206, 198, 176]), (-3.1, 3.35, 1.3, 0.10, [188, 160, 110]), (2.9, 3.3, 2.2, 0.12, [196, 190, 180]), (4.9, 3.1, 0.9, 0.16, [150, 130, 96]), (3.6, 2.9, 0.2, 0.09, [172, 60, 50])] {
        let way = Vec2::from_angle(turn);
        let four = [vec2(-1.0, -0.7), vec2(1.0, -0.7), vec2(1.0, 0.7), vec2(-1.0, 0.7)].map(|it| way.rotate(it * size));
        let lift = [0.004, 0.03, 0.012, 0.02];
        let places = std::array::from_fn(|it| vec3(x + four[it].x, FLOOR + lift[it], z + four[it].y));
        kit.face(places, Vec3::Y, 0.6, paper(colour));
        kit.face(places, Vec3::NEG_Y, 0.3, paper(colour));
    }
    kit.prop_shaded(Prop::PlasticCrate, vec3(6.5, FLOOR, 3.05), 0.5, 0.6);
}
