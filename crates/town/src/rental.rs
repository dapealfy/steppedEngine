//! What waits for those who come out of the airport: the stand of Pak Nyoman, who lends
//! scooters from a booth of bamboo and corrugated iron, and the shelter where the drivers of
//! RydeGo fetch people.
//!
//! x runs to the right as seen from the terminal, y up from the car park, and z away from it.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use glam::{Vec2, Vec3, vec2, vec3};
use studio_core::Lamp;

use crate::lettering::Hand;
use crate::masks::ball;
use crate::mesh::{Detail, Kit, Paint, look, out_of};
use crate::{Lot, Prop};

const POLE: Paint = Paint::new(look::BAMBOO, [176, 142, 88]).aged(0.5);
const WOVEN: Paint = Paint::new(look::BAMBOO, [158, 128, 82]).aged(0.6);
const PLANK: Paint = Paint::new(look::WOOD, [134, 98, 62]).aged(0.6);
const SHEET: Paint = Paint::new(look::IRON, [150, 152, 150]).aged(0.8);
const STEEL: Paint = Paint::new(look::PAINT, [168, 170, 172]).with([200, 0, 0]).aged(0.2);
const ORANGE: Paint = Paint::new(look::PAINT, [238, 104, 24]).with([150, 0, 0]).aged(0.15);
const BLACK: Paint = Paint::new(look::PAINT, [26, 26, 28]).with([140, 0, 0]).aged(0.15);
const WHITE: Paint = Paint::new(look::PAINT, [240, 238, 230]).with([70, 0, 0]).aged(0.2);
const YELLOW: Paint = Paint::new(look::PAINT, [250, 206, 52]).with([60, 0, 0]).aged(0.2);
const RED: Paint = Paint::new(look::PAINT, [196, 42, 30]).with([60, 0, 0]).aged(0.2);
const TYRE: Paint = Paint::new(look::PAINT, [30, 30, 31]).with([50, 0, 0]).aged(0.4);

/// The booth stands to the right, and the scooters in a row to its left.
const BOOTH: [f32; 4] = [1.6, 3.0, 5.2, 5.6];
/// The counter, and how high it is.
const COUNTER: [f32; 4] = [2.0, 2.55, 4.8, 3.05];
const HIGH: f32 = 1.0;
/// Where the clipboard with the form lies on it, half a metre ahead of whoever signs it, and how
/// thick the book below it is, so that `form` lies 1.03 above the ground as in the act `sign`.
const FORM: Vec2 = vec2(3.44, 2.74);
const BOOK: f32 = 0.024;
/// The seat that he gets up from as soon as somebody comes.
const SEAT: Vec2 = vec2(3.4, 3.78);
/// How thick the mats are that its walls are made of.
const MAT: f32 = 0.016;
/// The booth is painted this blue wherever somebody painted it.
const BLUE: [u8; 3] = [34, 104, 150];

pub fn rental(kit: &mut Kit<'_>, lot: &Lot) {
    kit.furnished(|kit| all_of_it(kit, lot));
}

fn all_of_it(kit: &mut Kit<'_>, lot: &Lot) {
    kit.hook(vec3(BOOTH[2], 2.4, BOOTH[3]));
    kit.way_in(-0.5 * lot.width, 0.5 * lot.width);
    kit.lamp(vec3(3.5, 2.15, 3.4), Lamp::WARM * 3.0, 6.0);
    booth(kit);
    roof(kit);
    counter(kit);
    if !kit.sees(0.3) {
        return;
    }
    sign(kit);
    prices(kit);
    helmets(kit);
    parasol(kit, vec3(-0.75, 0.0, 2.5));
    stand(kit, Prop::PlasticChair, vec3(-0.95, 0.0, 2.75), 2.9 - PI, chair);
    stand(kit, Prop::PlasticChair, vec3(SEAT.x, 0.0, SEAT.y), PI, chair);
    inside(kit);
    petrol(&mut kit.at(vec3(5.85, 0.0, 2.75), 0.0));
    // The bulb below the roof.
    let bulb = vec3(3.5, 2.28, 3.7);
    kit.little().tube(&[bulb + Vec3::Y * 0.4, bulb + Vec3::Y * 0.05], &[0.006], 4, BLACK);
    ball(&mut kit.little(), bulb, 0.045, Paint::new(look::LAMP, [255, 206, 140]));
}

fn booth(kit: &mut Kit<'_>) {
    let [x0, z0, x1, z1] = BOOTH;
    let sides = kit.sides(10);
    for (x, z, tall) in [(x0, z0, 2.78), (x1, z0, 2.78), (x0, z1, 2.36), (x1, z1, 2.36), (3.4, z1, 2.36)] {
        pole(kit, vec3(x, 0.0, z), vec3(x, tall, z), 0.052, sides);
    }
    for (from, to) in [(vec2(x1, z0 + 0.4), vec2(x1, z1)), (vec2(x1, z1), vec2(x0, z1)), (vec2(x0, z1), vec2(x0, z0 + 0.9))] {
        // Two faces in the same place would flicker: a mat is as thick as a finger.
        let within = out_of(from, to) * -MAT;
        kit.upright(from, to, 0.05, 2.2, [0.7, 0.8], WOVEN);
        kit.upright(to + within, from + within, 0.05, 2.2, [0.45, 0.5], WOVEN.shaded(0.85));
        if kit.sees(0.3) {
            // Split bamboo holds the mats.
            let out = out_of(from, to) * 0.03;
            for up in [0.12, 1.1, 2.1] {
                let [a, b] = [from, to].map(|it| it + out).map(|it| vec3(it.x, up, it.y));
                pole(kit, a, b, 0.022, 6);
            }
        }
    }
    if kit.sees(0.3) {
        for (from, to) in [(vec3(x0 - 0.2, 2.72, z0), vec3(x1 + 0.2, 2.72, z0)), (vec3(x0 - 0.2, 2.30, z1), vec3(x1 + 0.2, 2.30, z1))] {
            pole(kit, from, to, 0.045, sides);
        }
        for x in [x0, 3.4, x1] {
            pole(kit, vec3(x, 2.86, z0 - 0.7), vec3(x, 2.34, z1 + 0.25), 0.035, 6);
        }
    }
}

/// A stem of bamboo with its knots.
fn pole(kit: &mut Kit<'_>, from: Vec3, to: Vec3, radius: f32, sides: usize) {
    if !kit.near() {
        return kit.tube(&[from, to], &[radius], sides.max(4), POLE);
    }
    let long = from.distance(to);
    let knots = (long / 0.38).ceil().max(1.0) as usize;
    let mut line = vec![from];
    let mut radii = vec![radius];
    for knot in 1..knots {
        let t = knot as f32 / knots as f32;
        for (step, wide) in [(-0.012, 1.0), (0.0, 1.16), (0.012, 1.0)] {
            line.push(from.lerp(to, t) + (to - from) / long * step);
            radii.push(radius * wide);
        }
    }
    line.push(to);
    radii.push(radius);
    kit.tube(&line, &radii, sides, POLE);
}

/// Two sheets of corrugated iron, one of them older, with a tyre on top so that they stay.
fn roof(kit: &mut Kit<'_>) {
    let [x0, z0, x1, z1] = BOOTH;
    let over = 0.45;
    let middle = 3.55;
    for (from, to, lift, paint) in [(x0 - over, middle + 0.12, 0.0, SHEET), (middle, x1 + over, 0.035, SHEET.aged(1.0).shaded(0.82))] {
        let high = [vec3(from, 2.93 + lift, z0 - 0.75), vec3(to, 2.93 + lift, z0 - 0.75)];
        let low = [vec3(from, 2.42 + lift, z1 + 0.35), vec3(to, 2.42 + lift, z1 + 0.35)];
        kit.sheet(high, low, paint, paint.shaded(0.7));
    }
    if kit.sees(0.3) {
        tyre(kit, vec3(2.35, 2.61, 4.6), 0.27);
    }
}

/// A tyre of a scooter that lies on that roof.
fn tyre(kit: &mut Kit<'_>, middle: Vec3, radius: f32) {
    let steps = if kit.near() { 24 } else { 12 };
    let round = |step: i32| Vec2::from_angle(step as f32 / steps as f32 * TAU) * radius;
    let line: Vec<Vec3> = (0..=steps).map(round).map(|it| middle + vec3(it.x, 0.05 - 0.138 * it.y, it.y)).collect();
    let sides = kit.sides(10);
    kit.tube(&line, &[0.052], sides, TYRE);
}

fn counter(kit: &mut Kit<'_>) {
    let [x0, z0, x1, z1] = COUNTER;
    if !kit.sees(0.3) {
        kit.block(vec3(x0, 0.0, z0), vec3(x1, HIGH, z1), PLANK);
        return;
    }
    // Planks on a frame, one of them newer than the others, and a top of plywood.
    let planks = 6;
    let step = (HIGH - 0.1) / planks as f32;
    for row in 0..planks {
        let shade = [1.0, 0.9, 1.08, 0.95, 1.12, 0.98][row];
        let low = 0.05 + step * row as f32;
        kit.block(vec3(x0, low, z0), vec3(x1, low + step - 0.012, z0 + 0.02), PLANK.shaded(shade));
    }
    kit.block(vec3(x0 + 0.01, 0.0, z0 + 0.02), vec3(x1 - 0.01, HIGH - 0.04, z1), PLANK.shaded(0.8));
    kit.block_shaded(vec3(x0 - 0.06, HIGH - 0.035, z0 - 0.07), vec3(x1 + 0.06, HIGH, z1 + 0.06), PLANK.shaded(1.22).aged(0.35), [0.9, 1.0], true);
    // His name on a board that somebody nailed to it.
    let board = Paint { colour: BLUE, ..WHITE.aged(0.45) };
    kit.block(vec3(2.35, 0.30, z0 - 0.018), vec3(4.45, 0.78, z0), board);
    let mut kit = kit.little();
    let front = z0 - 0.0195;
    kit.centred(Hand::Brush, "Nyoman Rental", [0.36, 1.9], &|it| vec3(3.4 + it.x, 0.45 + it.y, front), Vec3::NEG_Z, YELLOW);
    if !kit.near() {
        return;
    }
    clipboard(&mut kit);
    // A glass of coffee on its saucer, a tin for the money, a pen, and what was offered this morning.
    let glass = Paint::new(look::PAINT, [58, 38, 26]).with([235, 0, 0]).aged(0.0);
    kit.lathe(vec3(4.35, HIGH, 2.86), &[(0.0, 0.0), (0.058, 0.002), (0.066, 0.010), (0.05, 0.008), (0.03, 0.008)], 18, WHITE);
    kit.lathe(vec3(4.35, HIGH + 0.008, 2.86), &[(0.028, 0.0), (0.035, 0.085), (0.0, 0.086)], 16, glass);
    let tin = Paint::new(look::PAINT, [150, 36, 30]).with([170, 0, 0]).aged(0.4);
    kit.block(vec3(2.22, HIGH, 2.78), vec3(2.50, HIGH + 0.14, 2.98), tin);
    kit.block(vec3(2.21, HIGH + 0.14, 2.77), vec3(2.51, HIGH + 0.16, 2.99), STEEL);
    let pen = vec3(3.62, HIGH + 0.006, 2.74);
    kit.tube(&[pen, pen + vec3(0.05, 0.0, 0.12)], &[0.0045], 8, Paint { colour: [24, 60, 150], ..BLACK });
    offering(&mut kit.at(vec3(4.62, HIGH, 2.68), 0.4));
}

/// The book with everybody who ever rented one, and on it the board that the form lies on. The
/// film lays `form` on top of both.
fn clipboard(kit: &mut Kit<'_>) {
    let mut kit = kit.at(vec3(FORM.x, HIGH, FORM.y), 0.0);
    let cover = Paint::new(look::CLOTH, [34, 62, 96]).aged(0.4);
    kit.block(vec3(-0.13, 0.0, -0.165), vec3(0.13, 0.003, 0.185), cover);
    kit.block(vec3(-0.128, 0.003, -0.162), vec3(0.122, BOOK - 0.003, 0.182), WHITE.shaded(0.93));
    kit.block(vec3(-0.13, BOOK - 0.003, -0.165), vec3(0.13, BOOK, 0.185), cover);
    kit.block(vec3(0.122, 0.0, -0.165), vec3(0.131, BOOK, 0.185), cover.shaded(0.85));
    let mut kit = kit.at(Vec3::Y * BOOK, 0.0);
    kit.block(vec3(-0.112, 0.0, -0.15), vec3(0.112, 0.003, 0.172), Paint::new(look::WOOD, [122, 80, 48]).aged(0.35));
    kit.block(vec3(-0.10, 0.003, -0.143), vec3(0.10, 0.0042, 0.143), WHITE);
    kit.block(vec3(-0.06, 0.003, 0.138), vec3(0.06, 0.0055, 0.166), STEEL);
}

/// A small tray of palm leaf with petals and a stick of incense, as they lie everywhere.
fn offering(kit: &mut Kit<'_>) {
    let leaf = Paint::new(look::LEAF, [128, 156, 62]).aged(0.1);
    kit.block(vec3(-0.06, 0.0, -0.06), vec3(0.06, 0.012, 0.06), leaf.shaded(0.8));
    for (index, colour) in [[236, 98, 148], [250, 214, 66], [244, 240, 232], [226, 70, 60], [250, 170, 60], [170, 120, 200]].into_iter().enumerate() {
        let at = Vec2::from_angle(index as f32 * 1.05) * 0.032;
        ball(kit, vec3(at.x, 0.018, at.y), 0.017, Paint { colour, ..leaf });
    }
    kit.tube(&[vec3(0.01, 0.015, 0.0), vec3(0.03, 0.17, 0.01)], &[0.0016], 4, RED);
}

/// The big board on the edge of the roof: what one gets here, in two languages, and a scooter
/// that his nephew painted.
fn sign(kit: &mut Kit<'_>) {
    let [x0, z0, x1, _] = BOOTH;
    let (left, right, low, high) = (x0 - 0.3, x1 + 0.3, 2.98, 3.92);
    let face = z0 - 0.80;
    let board = Paint { colour: BLUE, ..WHITE.aged(0.5) };
    kit.block_shaded(vec3(left, low, face), vec3(right, high, face + 0.03), board, [0.9, 1.0], true);
    for (a, b) in [(vec3(left, low, face), vec3(right, low, face)), (vec3(left, high, face), vec3(right, high, face)), (vec3(left, low, face), vec3(left, high, face)), (vec3(right, low, face), vec3(right, high, face))] {
        kit.beam(a, b, 0.05, 0.05, PLANK);
    }
    for x in [left + 0.5, right - 0.5] {
        kit.beam(vec3(x, 2.6, face + 0.06), vec3(x, high - 0.05, face + 0.06), 0.05, 0.05, PLANK);
        kit.beam(vec3(x, high - 0.1, face + 0.06), vec3(x, 2.9, z0 + 0.3), 0.04, 0.04, PLANK);
    }
    let mut kit = kit.little();
    let mut line = |hand: Hand, text: &str, size: f32, wide: f32, [x, y]: [f32; 2], paint: Paint, shadow: bool| {
        if shadow {
            let at = |it: Vec2| vec3(x + it.x + 0.018, y + it.y - 0.018, face - 0.0015);
            kit.centred(hand, text, [size, wide], &at, Vec3::NEG_Z, BLACK.shaded(0.8));
        }
        kit.centred(hand, text, [size, wide], &|it| vec3(x + it.x, y + it.y, face - 0.003), Vec3::NEG_Z, paint);
    };
    let middle = 0.5 * (left + right) - 0.42;
    line(Hand::Brush, "SEWA MOTOR", 0.62, 2.95, [middle, 3.43], YELLOW, true);
    line(Hand::Brush, "SCOOTER RENT", 0.40, 2.75, [middle, 3.12], WHITE, false);
    painted_scooter(&mut kit.at(vec3(right - 0.55, 3.13, face - 0.002), 0.0));
}

/// A scooter from its side, as wide as an arm is long, in flat colours.
fn painted_scooter(kit: &mut Kit<'_>) {
    let mut kit = kit.sized(0.78);
    let mut layer = 0.0;
    let mut shape = |outline: &[(f32, f32)], paint: Paint| {
        layer += 0.0012;
        let places: Vec<Vec3> = outline.iter().map(|&(x, y)| vec3(x, y, -layer)).collect();
        kit.fan(&places, Vec3::NEG_Z, 0.95, paint);
    };
    let round = |x: f32, y: f32, radius: f32| -> Vec<(f32, f32)> {
        (0..18).map(|it| Vec2::from_angle(it as f32 / 18.0 * TAU) * radius).map(|it| (x + it.x, y + it.y)).collect()
    };
    for x in [-0.36, 0.36] {
        shape(&round(x, 0.15, 0.15), TYRE);
        shape(&round(x, 0.15, 0.085), WHITE);
        shape(&round(x, 0.15, 0.03), TYRE);
    }
    // Tail and seat, the floor, the shield in front, and the bars.
    shape(&[(-0.52, 0.36), (-0.44, 0.22), (-0.14, 0.17), (-0.02, 0.22), (-0.04, 0.42), (-0.30, 0.48), (-0.54, 0.46)], RED);
    shape(&[(-0.52, 0.48), (-0.06, 0.43), (0.0, 0.47), (-0.04, 0.54), (-0.40, 0.57)], BLACK);
    shape(&[(-0.10, 0.16), (0.16, 0.15), (0.24, 0.22), (0.12, 0.25), (-0.06, 0.24)], RED.shaded(0.85));
    shape(&[(0.10, 0.18), (0.30, 0.20), (0.27, 0.44), (0.19, 0.68), (0.11, 0.70), (0.13, 0.44)], RED);
    shape(&[(0.22, 0.30), (0.40, 0.29), (0.50, 0.24), (0.36, 0.35), (0.24, 0.37)], RED.shaded(1.15));
    shape(&[(0.02, 0.76), (0.13, 0.68), (0.20, 0.70), (0.10, 0.79)], BLACK);
    shape(&round(0.21, 0.60, 0.045), YELLOW);
}

/// What it costs, on a board that leans in front of the booth where people pass.
fn prices(kit: &mut Kit<'_>) {
    let mut kit = kit.at(vec3(1.02, 0.0, 1.75), -0.32);
    let (wide, high, lean) = (0.36, 1.12, 0.17);
    let slate = Paint::new(look::PAINT, [32, 38, 36]).with([20, 0, 0]).aged(0.5);
    let on = |x: f32, y: f32, lift: f32| vec3(x, y * high, lean * y - lift);
    let out = vec3(0.0, lean, -1.0);
    for side in [1.0, -1.0] {
        let mut kit = if side > 0.0 { kit.at(Vec3::ZERO, 0.0) } else { kit.at(vec3(0.0, 0.0, 2.0 * lean), PI) };
        kit.face([on(-wide, 0.06, 0.0), on(wide, 0.06, 0.0), on(wide, 1.0, 0.0), on(-wide, 1.0, 0.0)], out, 0.9, slate);
        for x in [-wide, wide] {
            kit.beam(on(x, 0.0, 0.0), on(x, 1.0, 0.0), 0.045, 0.03, PLANK);
        }
        for y in [0.07, 0.98] {
            kit.beam(on(-wide, y, 0.0), on(wide, y, 0.0), 0.03, 0.045, PLANK);
        }
    }
    if !kit.sees(0.1) {
        return;
    }
    let mut kit = kit.little();
    let mut line = |hand: Hand, text: &str, size: f32, y: f32, paint: Paint| {
        kit.centred(hand, text, [size, 0.62], &|it| on(it.x, y + it.y / high, 0.003), out, paint);
    };
    let chalk = WHITE.shaded(0.95);
    line(Hand::Brush, "HARGA - PRICES", 0.115, 0.85, YELLOW);
    line(Hand::Brush, "1 hari / day    80K", 0.088, 0.70, chalk);
    line(Hand::Brush, "3 hari / days  200K", 0.088, 0.59, chalk);
    line(Hand::Brush, "1 minggu / week  400K", 0.088, 0.48, chalk);
    line(Hand::Brush, "Helm & jas hujan gratis!", 0.082, 0.33, Paint { colour: [246, 170, 190], ..chalk });
    line(Hand::Brush, "free helmet + raincoat", 0.072, 0.24, Paint { colour: [246, 170, 190], ..chalk });
    line(Hand::Brush, "Pak Nyoman", 0.095, 0.12, Paint { colour: [150, 206, 236], ..chalk });
}

/// A rack of bamboo with helmets in all colours.
fn helmets(kit: &mut Kit<'_>) {
    let (from, to, z) = (-0.35, 1.25, 4.35);
    let sides = kit.sides(8);
    for x in [from, to] {
        pole(kit, vec3(x, 0.0, z - 0.22), vec3(x, 1.75, z + 0.1), 0.03, sides);
        pole(kit, vec3(x, 0.0, z + 0.42), vec3(x, 1.62, z + 0.08), 0.026, sides);
    }
    let colours = [[30, 30, 32], [236, 234, 228], [186, 34, 30], [36, 92, 168], [232, 178, 40], [146, 150, 154], [214, 96, 140], [40, 120, 84], [30, 30, 32], [236, 234, 228], [226, 104, 34], [120, 170, 204]];
    let rows = [0.36, 0.86, 1.36];
    for (row, up) in rows.into_iter().enumerate() {
        let front = z - 0.22 + 0.32 * up / 1.75;
        for back in [0.0, 0.2] {
            pole(kit, vec3(from - 0.08, up, front + back), vec3(to + 0.08, up, front + back), 0.02, 6);
        }
        for place in 0..4 {
            let colour = colours[row * 4 + place];
            let turn = 0.5 * ((row * 5 + place * 3) as f32 * 1.7).sin();
            let x = from + 0.2 + 0.4 * place as f32;
            helmet(&mut kit.at(vec3(x, up + 0.055, front + 0.1), turn), colour);
        }
    }
}

/// An open helmet with its visor, whose front looks to -z. Its middle is the origin.
fn helmet(kit: &mut Kit<'_>, colour: [u8; 3]) {
    let shell = Paint::new(look::PAINT, colour).with([215, 0, 0]).aged(0.1);
    let lining = Paint::new(look::PAINT, [34, 34, 36]).with([10, 0, 0]).aged(0.2);
    let [across, along] = if kit.near() { [20, 8] } else { [10, 4] };
    // How far down it reaches: the face is free, and the ears are covered.
    let rim = |angle: f32| {
        let front = 0.5 + 0.5 * angle.cos();
        1.95 - 0.78 * front.powi(2)
    };
    let place = |u: f32, v: f32, size: f32| {
        // The front lies at u = 0.5, so that the seam is at the back.
        let around = (u - 0.5) * TAU;
        let down = v * rim(around);
        let round = down.sin().max(0.0);
        vec3(round * around.sin() * 0.122, down.cos() * 0.128 + 0.01, -round * around.cos() * 0.148) * size
    };
    kit.surface([across, along], vec2(0.8, 0.3), &|u, v| place(u, v, 1.0), &|it| it, 0.9, shell);
    if !kit.near() {
        return;
    }
    kit.surface([across, along / 2], vec2(0.8, 0.3), &|u, v| place(u, v, 0.93), &|it| -it, 0.5, lining);
    let edge: Vec<Vec3> = (0..=24).map(|it| place(it as f32 / 24.0, 1.0, 0.985)).collect();
    kit.tube(&edge, &[0.007], 6, lining);
    let visor = Paint::new(look::PAINT, [44, 50, 56]).with([245, 0, 0]).aged(0.0);
    let glass = |u: f32, v: f32| {
        let around = (u - 0.5) * 2.7;
        let down = 1.02 + 0.80 * v;
        vec3(down.sin() * around.sin() * 0.130, down.cos() * 0.134 + 0.01, -down.sin() * around.cos() * 0.160)
    };
    kit.surface([12, 4], vec2(0.3, 0.1), &glass, &|it| it, 0.95, visor);
    for side in [-1.0, 1.0] {
        ball(kit, vec3(side * 0.123, 0.035, -0.02), 0.012, STEEL);
    }
}

/// A big umbrella in red and yellow, from the maker of some drink, that faded in the sun.
fn parasol(kit: &mut Kit<'_>, foot: Vec3) {
    let foot_stone = Paint::new(look::CONCRETE, [150, 147, 140]).aged(0.7);
    let sides = kit.sides(16);
    let (reach, low, top) = (1.35, 2.12, 2.62);
    kit.lathe(foot, &[(0.24, 0.0), (0.23, 0.10), (0.05, 0.13), (0.05, 0.3), (0.0, 0.3)], sides, foot_stone);
    kit.tube(&[foot, foot + Vec3::Y * (top + 0.06)], &[0.021], 8, STEEL);
    let fields = 8;
    let at = |angle: f32, share: f32| {
        // Cloth hangs through between its ribs.
        let rib = (angle * fields as f32 / TAU).fract() - 0.5;
        let sag = 0.07 * share * (1.0 - 4.0 * rib * rib);
        let out = Vec2::from_angle(angle) * reach * share * (1.0 - 0.05 * share * (1.0 - 4.0 * rib * rib));
        foot + vec3(out.x, top - (top - low) * share.powf(1.35) - sag, out.y)
    };
    let parts = if kit.near() { 4 } else { 2 };
    for field in 0..fields {
        let paint = if field % 2 == 0 { Paint::new(look::CLOTH, [196, 48, 38]) } else { Paint::new(look::CLOTH, [236, 196, 84]) };
        let from = field as f32 / fields as f32 * TAU;
        let wide = TAU / fields as f32 * 0.9999;
        let cloth = |u: f32, v: f32| at(from + wide * u, 0.02 + 0.98 * v);
        kit.surface([parts, parts], vec2(0.9, 1.3), &cloth, &|_| Vec3::Y, 1.0, paint);
        kit.surface([parts, parts], vec2(0.9, 1.3), &|u, v| cloth(u, v) - Vec3::Y * 0.004, &|_| Vec3::NEG_Y, 0.45, paint.shaded(0.75));
        // The strip that hangs down all around.
        let hem = |u: f32, v: f32| cloth(u, 1.0) - Vec3::Y * 0.15 * v;
        for inside in [1.0, -1.0] {
            let out = |it: Vec3| (it - foot) * vec3(inside, 0.0, inside);
            kit.surface([parts, 1], vec2(0.9, 0.15), &hem, &out, 0.9, paint.shaded(0.94));
        }
        if kit.near() {
            let rib = Vec2::from_angle(from) * reach * 0.98;
            let mut kit = kit.little();
            kit.tube(&[foot + vec3(rib.x, low + 0.0, rib.y), foot + vec3(0.0, top - 0.02, 0.0)], &[0.006], 4, STEEL);
            kit.tube(&[foot + vec3(0.5 * rib.x, low + 0.29, 0.5 * rib.y), foot + vec3(0.0, low - 0.12, 0.0)], &[0.005], 4, STEEL);
        }
    }
}

/// Puts a prop there, or something plainer as long as there is no model of it.
pub(crate) fn stand(kit: &mut Kit<'_>, prop: Prop, place: Vec3, turn: f32, plainer: impl FnOnce(&mut Kit<'_>)) {
    if !prop.shape().missing {
        kit.prop(prop, place, turn);
    } else if kit.sees(0.3) {
        plainer(&mut kit.at(place, turn));
    }
}

/// The plastic chair that he sits on while nobody comes. Its front looks to +z, like that of a prop.
pub(crate) fn chair(kit: &mut Kit<'_>) {
    let mut kit = kit.at(Vec3::ZERO, PI);
    let paint = Paint::new(look::PAINT, [186, 44, 38]).with([120, 0, 0]).aged(0.45);
    let seat = |u: f32, v: f32| {
        let (x, z) = ((u - 0.5) * 0.44, (v - 0.5) * 0.42);
        vec3(x * (1.0 - 0.1 * v), 0.43 - 0.018 * (PI * u).sin() * (PI * v).sin(), z)
    };
    let back = |u: f32, v: f32| {
        let bow = 0.05 * (PI * u).sin();
        vec3((u - 0.5) * 0.40 * (1.0 - 0.12 * v), 0.43 + 0.42 * v, 0.20 + 0.10 * v + bow)
    };
    for way in [1.0, -1.0] {
        let lift = Vec3::Y * if way > 0.0 { 0.012 } else { 0.0 };
        kit.surface([6, 5], vec2(0.44, 0.42), &|u, v| seat(u, v) + lift, &|_| Vec3::Y * way, 0.8, paint);
        let deep = Vec3::Z * if way > 0.0 { 0.0 } else { 0.012 };
        kit.surface([6, 5], vec2(0.44, 0.42), &|u, v| back(u, v) + deep, &|_| Vec3::NEG_Z * way, 0.85, paint);
    }
    for side in [-1.0, 1.0] {
        kit.beam(vec3(side * 0.23, 0.0, -0.22), vec3(side * 0.19, 0.43, -0.17), 0.05, 0.03, paint);
        kit.beam(vec3(side * 0.22, 0.0, 0.27), vec3(side * 0.17, 0.43, 0.19), 0.05, 0.03, paint);
        // Arms.
        let line = [vec3(side * 0.20, 0.43, -0.17), vec3(side * 0.24, 0.62, -0.19), vec3(side * 0.24, 0.65, -0.05), vec3(side * 0.18, 0.67, 0.25)];
        kit.tube(&line, &[0.017, 0.018, 0.022, 0.016], 6, paint);
    }
}

/// What one sees behind him: keys on their hooks, a calendar, water, and raincoats.
fn inside(kit: &mut Kit<'_>) {
    let [x0, _, x1, z1] = BOOTH;
    let back = z1 - 0.07;
    let mut kit = kit.little();
    kit.block(vec3(2.35, 1.35, back - 0.025), vec3(3.45, 1.95, back), Paint { colour: BLUE, ..WHITE.aged(0.5) });
    if !kit.near() {
        return;
    }
    kit.centred(Hand::Brush, "KUNCI", [0.13, 0.5], &|it| vec3(2.9 + it.x, 1.84 + it.y, back - 0.027), Vec3::NEG_Z, WHITE);
    let colours = [[212, 60, 44], [244, 200, 56], [60, 130, 200], [236, 236, 228], [70, 160, 90]];
    for key in 0..12 {
        let at = vec3(2.47 + 0.17 * (key % 6) as f32, 1.72 - 0.22 * (key / 6) as f32, back - 0.03);
        if key == 4 || key == 7 {
            continue;
        }
        kit.tube(&[at, at - Vec3::Z * 0.03, at + vec3(0.0, 0.012, -0.034)], &[0.003], 4, STEEL);
        kit.block(at + vec3(-0.006, -0.055, -0.026), at + vec3(0.006, -0.004, -0.022), STEEL.shaded(0.8));
        kit.block(at + vec3(-0.018, -0.115, -0.028), at + vec3(0.018, -0.055, -0.022), Paint { colour: colours[key % 5], ..WHITE });
    }
    // A calendar of the shop where he buys his oil.
    kit.block(vec3(3.75, 1.30, back - 0.012), vec3(4.15, 1.90, back), WHITE);
    let red = RED.shaded(1.05);
    kit.centred(Hand::Heavy, "DESEMBER", [0.062, 0.34], &|it| vec3(3.95 + it.x, 1.825 + it.y, back - 0.0135), Vec3::NEG_Z, red);
    for day in 0..31 {
        let (column, row) = ((day + 2) % 7, (day + 2) / 7);
        let paint = if column == 0 { red } else { BLACK };
        let at = |it: Vec2| vec3(3.80 + 0.05 * column as f32 + it.x, 1.72 - 0.085 * row as f32 + it.y, back - 0.0135);
        kit.centred(Hand::Heavy, &(day + 1).to_string(), [0.036, 0.04], &at, Vec3::NEG_Z, paint);
    }
    // The bottle of drinking water on its stand, blue and half empty.
    let water = Paint::new(look::PAINT, [70, 140, 190]).with([225, 0, 0]).aged(0.0);
    kit.post(vec3(x1 - 0.42, 0.0, z1 - 0.45), vec3(0.34, 0.72, 0.34), PLANK.shaded(0.8));
    kit.lathe(vec3(x1 - 0.42, 0.72, z1 - 0.45), &[(0.045, 0.0), (0.05, 0.04), (0.135, 0.09), (0.135, 0.22), (0.127, 0.235), (0.135, 0.25), (0.135, 0.42), (0.0, 0.44)], 20, water);
    // Raincoats on a rail, for the wet months.
    kit.block(vec3(x0 + 0.05, 1.93, z1 - 1.75), vec3(x0 + 0.08, 2.0, z1 - 0.2), PLANK);
    for (index, colour) in [[44, 84, 148], [222, 112, 36], [70, 74, 78]].into_iter().enumerate() {
        let place = vec3(x0 + 0.09, 0.0, z1 - 0.5 - 0.5 * index as f32);
        raincoat(&mut kit.at(place, -FRAC_PI_2), colour, 2.1 * index as f32);
    }
}

/// A raincoat of thin plastic on a hanger of wire, with its front to -z. No two hang the same:
/// `own` is any number.
fn raincoat(kit: &mut Kit<'_>, colour: [u8; 3], own: f32) {
    let plastic = Paint::new(look::PAINT, colour).with([130, 0, 0]).aged(0.1);
    // The shoulders slope from the neck. Below them it gets only a little wider.
    let half = |down: f32| 0.065 + 0.125 * (down / 0.085).min(1.0) + 0.055 * down;
    let folds = |across: f32, down: f32| 0.035 + 0.05 * (1.0 - across * across) + 0.026 * down.sqrt() * (8.0 * across + own + 0.9 * down).sin();
    let at = |u: f32, v: f32| {
        let (across, down) = (2.0 * u - 1.0, 0.94 * v.powf(1.5));
        let neck = 0.055 * (1.0 - across * across) * (1.0 - v).powi(6);
        vec3(across * half(down), 1.845 - down - neck + 0.02 * v * (3.0 * across + own).sin(), -folds(across, down))
    };
    let front = |_: Vec3| Vec3::NEG_Z;
    kit.surface([18, 12], vec2(0.45, 1.0), &at, &front, 0.8, plastic);
    // Its back, which one sees through the neck, and the rim around that.
    let back = |u: f32, v: f32| vec3(0.13 * (u - 0.5), 1.845 + 0.048 * u * (1.0 - u) - 0.09 * v, -0.012);
    kit.surface([6, 1], vec2(0.13, 0.09), &back, &front, 0.4, plastic.shaded(0.4));
    let rim: Vec<Vec3> = (0..=8).map(|it| at(it as f32 / 8.0, 0.0)).collect();
    kit.tube(&rim, &[0.009], 6, plastic.shaded(0.85));
    let zip = |u: f32, v: f32| at(0.5 + 0.045 * (u - 0.5), 0.02 + 0.98 * v) - Vec3::Z * 0.0065;
    kit.surface([1, 12], vec2(0.02, 0.9), &zip, &front, 0.8, plastic.shaded(0.55));
    // The band that shines in the light of cars.
    let band = |u: f32, v: f32| at(u, 0.56 + 0.035 * v) - Vec3::Z * 0.004;
    kit.surface([18, 1], vec2(0.45, 0.04), &band, &front, 0.8, WHITE.shaded(0.86));
    for side in [-1.0, 1.0] {
        let sleeve = [(0.150, 1.800, -0.045), (0.182, 1.745, -0.050), (0.203, 1.545, -0.056), (0.210, 1.205, -0.055)];
        kit.tube(&sleeve.map(|(x, y, z)| vec3(side * x, y, z)), &[0.010, 0.040, 0.050, 0.054], 10, plastic.shaded(0.93));
        let pocket = |u: f32, v: f32| at(0.5 + 0.27 * side + 0.22 * (u - 0.5), 0.72 + 0.04 * v) - Vec3::Z * 0.004;
        kit.surface([3, 1], vec2(0.1, 0.04), &pocket, &front, 0.8, plastic.shaded(0.75));
    }
    let hook = [(0.0, 1.80), (0.0, 1.90), (0.017, 1.918), (0.020, 1.940), (0.004, 1.955), (-0.014, 1.945)];
    kit.tube(&hook.map(|(x, y)| vec3(x, y, -0.03)), &[0.0032], 6, STEEL);
    kit.tube(&[vec3(0.003, 1.948, 0.01), vec3(0.003, 1.950, -0.04)], &[0.0035], 5, STEEL);
}

/// A shelf with bottles of petrol for those whose tank is empty.
fn petrol(kit: &mut Kit<'_>) {
    let half = 0.36;
    for x in [-half, half] {
        kit.beam(vec3(x, 0.0, 0.0), vec3(x, 1.12, 0.0), 0.05, 0.05, PLANK);
        kit.beam(vec3(x, 0.0, 0.26), vec3(x, 1.12, 0.26), 0.05, 0.05, PLANK);
    }
    for up in [0.28, 0.72] {
        kit.block_shaded(vec3(-half - 0.03, up, -0.02), vec3(half + 0.03, up + 0.025, 0.28), PLANK, [0.8, 1.0], true);
    }
    let board = Paint { colour: [238, 232, 214], ..WHITE.aged(0.5) };
    kit.block(vec3(-half - 0.02, 1.08, -0.045), vec3(half + 0.02, 1.36, -0.02), board);
    if !kit.near() {
        return;
    }
    let mut kit = kit.little();
    kit.centred(Hand::Brush, "BENSIN", [0.22, 0.62], &|it| vec3(it.x, 1.165 + it.y, -0.0465), Vec3::NEG_Z, RED);
    let fuel = Paint::new(look::PAINT, [206, 158, 36]).with([240, 0, 0]).aged(0.0);
    let glass = Paint::new(look::PAINT, [150, 170, 160]).with([245, 0, 0]).aged(0.0);
    for bottle in 0..9 {
        let (column, row) = (bottle % 5, bottle / 5);
        let foot = vec3(-0.28 + 0.14 * column as f32 + 0.05 * row as f32, [0.305, 0.745][row], 0.12);
        kit.lathe(foot, &[(0.0, 0.0), (0.044, 0.0), (0.046, 0.19), (0.030, 0.235)], 14, fuel);
        kit.lathe(foot, &[(0.030, 0.235), (0.016, 0.27), (0.015, 0.315)], 14, glass);
        kit.lathe(foot + Vec3::Y * 0.315, &[(0.018, 0.0), (0.018, 0.02), (0.0, 0.021)], 10, RED);
    }
}

/// A roof on two frames of black steel with a bench below it, open to the road.
pub fn pick_up(kit: &mut Kit<'_>, lot: &Lot) {
    let half = 0.5 * lot.width;
    kit.hook(vec3(half - 0.3, 2.5, lot.depth - 0.3));
    kit.way_in(-half, half);
    for x in [-1.6, 1.6] {
        kit.lamp(vec3(x, 2.5, 1.0), Lamp::WHITE * 4.0, 7.0);
    }
    let (left, right) = (-2.9, 2.9);
    let (front, back) = (0.45, 1.95);
    // A little above the edge of the pavement, on which its front stands.
    let floor = 0.15;
    let slab = Paint::new(look::CONCRETE, [128, 128, 126]).with([3, 0, 0]).aged(0.3);
    kit.block(vec3(left - 0.45, 0.0, front - 0.40), vec3(right + 0.45, floor, back + 0.35), slab);
    let mut kit = kit.at(Vec3::Y * floor, 0.0);
    if kit.detail >= Detail::Far {
        kit.block(vec3(left - 0.3, 2.45, front - 0.35), vec3(right + 0.3, 2.65, back + 0.25), ORANGE);
        kit.block(vec3(left, 0.4, back - 0.03), vec3(right, 2.3, back + 0.03), BLACK);
        return bench(&mut kit, vec3(0.0, 0.0, back - 0.42), 3.4);
    }
    // Each frame is one bar: up at the back, and over the bench to the front.
    let bow: Vec<Vec3> = [(1.95, 0.0), (1.95, 1.2), (1.95, 2.05), (1.88, 2.34), (1.68, 2.52), (1.40, 2.60), (0.8, 2.66), (0.1, 2.70)].map(|(z, y)| vec3(0.0, y, z)).to_vec();
    for x in [left + 0.15, 0.0, right - 0.15] {
        let line: Vec<Vec3> = bow.iter().map(|it| *it + Vec3::X * x).collect();
        for pair in line.windows(2) {
            kit.beam(pair[0], pair[1], 0.07, 0.12, BLACK);
        }
    }
    // The roof follows it, orange above and light below.
    let roof = |u: f32, v: f32| {
        let along = v * (bow.len() - 3) as f32 + 2.0;
        let index = (along as usize).min(bow.len() - 2);
        let at = bow[index].lerp(bow[index + 1], along - index as f32);
        vec3(left - 0.25 + (right - left + 0.5) * u, at.y, at.z)
    };
    let centre = vec3(0.0, 1.4, 1.0);
    kit.surface([1, 10], vec2(6.3, 2.6), &|u, v| roof(u, v) + (roof(u, v) - centre).normalize() * vec3(0.0, 0.09, 0.09), &|it| it - centre, 1.0, ORANGE);
    kit.surface([1, 10], vec2(6.3, 2.6), &|u, v| roof(u, v) + (roof(u, v) - centre).normalize() * vec3(0.0, 0.065, 0.065), &|it| centre - it, 0.6, WHITE);
    kit.block(vec3(left - 0.25, 2.68, 0.04), vec3(right + 0.25, 2.84, 0.12), ORANGE);
    for x in [left - 0.25, right + 0.25] {
        let edge: Vec<Vec3> = bow[2..].iter().map(|it| *it + vec3(x, 0.05, 0.02)).collect();
        for pair in edge.windows(2) {
            kit.beam(pair[0], pair[1], 0.05, 0.10, ORANGE.shaded(0.9));
        }
    }
    back_wall(&mut kit, [left, right], back);
    bench(&mut kit, vec3(0.35, 0.0, back - 0.42), 3.6);
    totem(&mut kit.at(vec3(left - 0.82, -floor, 0.7), 0.0));
    if kit.sees(0.1) {
        let mut kit = kit.little();
        let light = Paint::new(look::LAMP, [255, 238, 214]);
        kit.block_shaded(vec3(left + 0.5, 2.555, 1.05), vec3(right - 0.5, 2.585, 1.13), light, [1.0; 2], true);
        kit.centred(Hand::Heavy, "RydeGo PICK-UP", [0.15, 3.0], &|it| vec3(it.x, 2.708 + it.y, 0.0385), Vec3::NEG_Z, BLACK);
        waiting_line(&mut kit);
    }
}

/// Black panels with the name, a map of the island, and how it works.
fn back_wall(kit: &mut Kit<'_>, [left, right]: [f32; 2], back: f32) {
    let z = back - 0.02;
    let orange = ORANGE.with([40, 0, 0]);
    kit.block(vec3(left + 0.22, 0.2, z), vec3(right - 0.22, 2.22, z + 0.05), BLACK);
    kit.block(vec3(left + 0.216, 0.196, z - 0.004), vec3(right - 0.216, 0.5, z + 0.054), orange);
    if !kit.sees(0.2) {
        return;
    }
    // One sees the name from the car park as well.
    let behind = z + 0.053;
    kit.centred(Hand::Heavy, "RydeGo", [0.9, 3.6], &|it| vec3(-it.x, 0.95 + it.y, behind), Vec3::Z, orange);
    let fine = kit.sees(0.1);
    let mut kit = kit.little();
    let face = z - 0.002;
    let mut line = |hand: Hand, text: &str, size: [f32; 2], x: f32, y: f32, paint: Paint| {
        kit.centred(hand, text, size, &|it| vec3(x + it.x, y + it.y, face), Vec3::NEG_Z, paint);
    };
    line(Hand::Heavy, "RydeGo", [0.62, 2.3], 0.35, 1.52, orange);
    if fine {
        line(Hand::Print, "Naik motor atau mobil, tinggal pesan.", [0.105, 2.3], 0.35, 1.33, WHITE);
        line(Hand::Print, "Bikes and cars at your call.", [0.085, 2.3], 0.35, 1.20, WHITE.shaded(0.7));
    }
    // Two posters behind glass.
    for (x, title) in [(-1.95, "CARA PESAN"), (2.25, "PETA NIRWANA")] {
        let (low, high, half) = (1.02, 2.08, 0.36);
        kit.block(vec3(x - half, low, z - 0.03), vec3(x + half, high, z), WHITE);
        let face = z - 0.032;
        kit.block(vec3(x - half - 0.001, high - 0.19, z - 0.0315), vec3(x + half + 0.001, high + 0.001, z - 0.02), orange);
        if !fine {
            continue;
        }
        kit.centred(Hand::Heavy, title, [0.085, 0.62], &|it| vec3(x + it.x, high - 0.125 + it.y, face), Vec3::NEG_Z, BLACK);
        if x < 0.0 {
            for (row, text) in ["1  Buka RydeGo", "2  Pilih tujuan", "3  Tunggu di garis", "4  Cek nomor plat", "5  Pakai helm!"].into_iter().enumerate() {
                let y = high - 0.33 - 0.135 * row as f32;
                kit.text(Hand::Print, text, 0.066, &|it| vec3(x - half + 0.05 + it.x, y + it.y, face), Vec3::NEG_Z, BLACK);
            }
        } else {
            island(&mut kit.at(vec3(x, 1.44, face + 0.001), 0.0));
        }
    }
}

/// A small map of the island: its shore, its roads and the place where one stands.
fn island(kit: &mut Kit<'_>) {
    let sea = Paint { colour: [150, 200, 220], ..WHITE };
    let land = Paint { colour: [186, 208, 150], ..WHITE };
    kit.block(vec3(-0.32, -0.36, 0.0), vec3(0.32, 0.38, 0.004), sea);
    let shore: Vec<Vec3> = [
        (-0.27, 0.10), (-0.20, 0.22), (-0.05, 0.27), (0.10, 0.25), (0.22, 0.16), (0.27, 0.02), (0.18, -0.08), (0.08, -0.12), (0.05, -0.20),
        (0.09, -0.28), (0.0, -0.31), (-0.06, -0.25), (-0.03, -0.16), (-0.12, -0.10), (-0.22, -0.02),
    ]
    .map(|(x, y)| vec3(x, y, -0.001))
    .to_vec();
    kit.fan(&shore, Vec3::NEG_Z, 0.95, land);
    let road = YELLOW.shaded(0.95);
    for line in [&[(-0.01, -0.22), (0.0, -0.1), (0.03, 0.04), (0.0, 0.2)][..], &[(-0.2, 0.05), (-0.08, 0.02), (0.03, 0.04), (0.2, 0.05)][..]] {
        for pair in line.windows(2) {
            let (a, b) = (vec2(pair[0].0, pair[0].1), vec2(pair[1].0, pair[1].1));
            let aside = (b - a).normalize().perp() * 0.007;
            kit.face([a - aside, b - aside, b + aside, a + aside].map(|it| it.extend(-0.002)), Vec3::NEG_Z, 0.95, road);
        }
    }
    let here: Vec<Vec3> = (0..14).map(|it| Vec2::from_angle(it as f32 / 14.0 * TAU) * 0.024 + vec2(-0.02, -0.17)).map(|it| it.extend(-0.003)).collect();
    kit.fan(&here, Vec3::NEG_Z, 0.95, RED);
}

/// The board that one sees from the doors of the terminal.
fn totem(kit: &mut Kit<'_>) {
    kit.block(vec3(-0.36, 0.0, -0.07), vec3(0.36, 3.55, 0.07), BLACK);
    kit.block(vec3(-0.37, 2.62, -0.08), vec3(0.37, 3.56, 0.08), ORANGE);
    if !kit.sees(0.1) {
        return;
    }
    let mut kit = kit.little();
    for side in [0.0, PI] {
        let mut kit = kit.at(Vec3::ZERO, side);
        let mut line = |hand: Hand, text: &str, size: [f32; 2], y: f32, z: f32, paint: Paint| {
            kit.centred(hand, text, size, &|it| vec3(it.x, y + it.y, -z), Vec3::NEG_Z, paint);
        };
        line(Hand::Heavy, "Ryde", [0.30, 0.62], 3.16, 0.082, BLACK);
        line(Hand::Heavy, "Go", [0.42, 0.62], 2.80, 0.082, WHITE);
        line(Hand::Heavy, "PICK-UP", [0.17, 0.60], 2.36, 0.072, WHITE);
        line(Hand::Print, "Titik jemput", [0.10, 0.60], 2.20, 0.072, WHITE.shaded(0.8));
        // Two wheels and an arrow down to the line.
        let arrow = [(-0.06, 1.95), (0.06, 1.95), (0.06, 1.62), (0.16, 1.62), (0.0, 1.42), (-0.16, 1.62), (-0.06, 1.62)];
        let half: Vec<Vec3> = arrow.iter().map(|&(x, y)| vec3(x, y, -0.072)).collect();
        kit.face([half[0], half[1], half[2], half[6]], Vec3::NEG_Z, 0.95, ORANGE);
        kit.tri([half[3], half[4], half[5]], Vec3::NEG_Z, 0.95, ORANGE);
    }
}

/// Where one stands and waits: a line along the kerb with soles painted behind it.
fn waiting_line(kit: &mut Kit<'_>) {
    // The pavement in front of the shelter is a little lower than its floor.
    let y = -0.034;
    let paint = Paint::new(look::PAINT, [240, 112, 26]).with([20, 0, 0]).aged(0.5);
    kit.level([-3.2, -1.66, 3.2, -1.54], y, 1.0, paint);
    let white = Paint::new(look::PAINT, [232, 230, 222]).with([20, 0, 0]).aged(0.5);
    let at = |x: f32| move |it: Vec2| vec3(x + it.x, y, -1.40 + it.y);
    kit.centred(Hand::Heavy, "TUNGGU DI SINI", [0.24, 2.4], &at(-1.75), Vec3::Y, white);
    kit.centred(Hand::Heavy, "WAIT HERE", [0.24, 2.4], &at(1.9), Vec3::Y, white);
}

/// A bench whose back is away from the street.
pub fn bench(kit: &mut Kit<'_>, foot: Vec3, wide: f32) {
    let seat = Paint::new(look::WOOD, [150, 104, 64]).aged(0.3);
    let half = 0.5 * wide;
    let slats = if kit.near() { 4 } else { 1 };
    let deep = 0.42 / slats as f32;
    for slat in 0..slats {
        let z = -0.22 + deep * slat as f32;
        let (low, high) = (foot + vec3(-half, 0.41, z), foot + vec3(half, 0.45, z + deep - if slats > 1 { 0.012 } else { 0.0 }));
        kit.block_shaded(low, high, seat, [0.6, 1.0], true);
    }
    for x in [-half + 0.25, half - 0.25] {
        kit.block(foot + vec3(x - 0.03, 0.0, -0.18), foot + vec3(x + 0.03, 0.41, 0.16), BLACK);
    }
}
