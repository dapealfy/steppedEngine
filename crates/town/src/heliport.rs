//! The heliport of Langit Heli Tours, at the end of the apron that one passes first on the way to
//! the terminal: three pads in a row, an office in a container, and a sign at the road.
//!
//! x runs west, y up and z south, as on the rest of the airfield, from the drop-off.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use glam::{Vec2, Vec3, vec2, vec3};
use studio_core::Lamp;

use crate::lettering::Hand;
use crate::mesh::{Kit, Paint, joinery, look};
use crate::{Lot, Prop};

/// The middle of each pad.
const PADS: [Vec2; 3] = [vec2(-330.0, 60.5), vec2(-354.0, 60.5), vec2(-378.0, 60.5)];
/// Which way the noses of the helicopters point, clockwise from the south: over the open field, with
/// the doors of their pilots towards whoever comes from the road.
const TURN: f32 = 0.35;
/// How large a pad is, and how high above the airfield one stands on it.
const RADIUS: f32 = 7.4;
const HIGH: f32 = 0.045;
/// The way from the road to the apron, from its one edge to the other.
const LANE: [f32; 2] = [-319.0, -312.4];
const OFFICE: Vec3 = vec3(-341.0, 0.0, 35.4);
const SIGN: Vec3 = vec3(-324.6, 0.0, 5.2);
const SOCK: Vec3 = vec3(-392.2, 0.0, 49.6);
const TANK: Vec3 = vec3(-356.4, 0.0, 47.6);

const WHITE: Paint = Paint::new(look::PAINT, [236, 234, 226]).with([90, 0, 0]).aged(0.15);
const LINE: Paint = Paint::new(look::PAINT, [232, 230, 220]).aged(0.35);
const YELLOW: Paint = Paint::new(look::PAINT, [244, 184, 40]).aged(0.3);
const RED: Paint = Paint::new(look::PAINT, [170, 24, 28]).with([110, 0, 0]).aged(0.15);
const GOLD: Paint = Paint::new(look::PAINT, [226, 164, 44]).with([110, 0, 0]).aged(0.15);
const INK: Paint = Paint::new(look::PAINT, [26, 30, 38]).with([110, 0, 0]).aged(0.15);
const STEEL: Paint = Paint::new(look::PAINT, [84, 90, 94]).with([120, 0, 0]).aged(0.25);
const RUBBER: Paint = Paint::new(look::PAINT, [24, 24, 25]).with([30, 0, 0]).aged(0.4);
const ORANGE: Paint = Paint::new(look::PAINT, [236, 92, 24]).with([60, 0, 0]).aged(0.25);
const TAR: Paint = Paint::new(look::CONCRETE, [70, 71, 70]).with([1, 0, 0]);
const SLAB: Paint = Paint::new(look::CONCRETE, [168, 164, 154]).with([3, 0, 0]);
const PATH: Paint = Paint::new(look::PAVERS, [166, 150, 128]).aged(0.35);

/// What part of the island is kept clear of trees for it, as the middle of a rectangle and half its
/// size: one sees the helicopters from the road, and drives up to them.
pub(crate) const CLEAR: [f32; 4] = [-353.0, 21.0, 45.0, 21.0];

/// Where the helicopters stand on an airfield, and which way their noses point, east and south.
pub fn pads(lot: &Lot) -> [(Vec3, Vec2); 3] {
    let scale = (lot.width / 1050.0).min(lot.depth / 300.0);
    let nose = lot.into * TURN.cos() + lot.right() * TURN.sin();
    PADS.map(|pad| {
        let at = lot.at(pad.x * scale, pad.y * scale);
        (vec3(at.x, lot.level + HIGH * scale, at.y), nose)
    })
}

pub(crate) fn heliport(k: &mut Kit<'_>) {
    for (index, at) in PADS.into_iter().enumerate() {
        pad(&mut k.at(vec3(at.x, 0.0, at.y), TURN), index + 1);
    }
    lane(k);
    office(&mut k.at(OFFICE, 0.0));
    sign(&mut k.at(SIGN, FRAC_PI_2));
    sock(&mut k.at(SOCK, 0.0));
    tank(&mut k.at(TANK, 0.12));
    for x in [-342.0, -366.0] {
        flood(&mut k.at(vec3(x, 0.0, 47.8), 0.0));
    }
    for (x, z) in [(-321.4, 46.4), (-321.6, 49.8), (-321.5, 53.4), (-321.3, 57.2)] {
        cone(&mut k.at(vec3(x, 0.03, z), 0.3 * z));
    }
    // Palms at the road, clear of where anybody flies.
    for (x, z, size, luck) in [(-388.5, 13.0, 0.86, 11), (-374.0, 10.5, 0.98, 52), (-357.5, 9.0, 0.90, 37), (-309.6, 24.0, 0.94, 23)] {
        k.plant("coconut_palm", vec3(x, 0.0, z), size, luck);
    }
    for (index, x) in [-386.0, -381.5, -377.2, -371.0, -366.4, -361.0].into_iter().enumerate() {
        k.plant(["shrub", "calathea"][index % 2], vec3(x, 0.0, 12.0 + (index % 3) as f32 * 0.7), 0.7, 3 + index as u32);
    }
}

/// A flat ring around the origin, or a disc if it has no hole.
fn ring(k: &mut Kit<'_>, inner: f32, outer: f32, y: f32, paint: Paint) {
    let sides = k.round(48);
    let at = |side: usize, radius: f32| {
        let way = Vec2::from_angle(TAU * side as f32 / sides as f32) * radius;
        vec3(way.x, y, way.y)
    };
    for side in 0..sides {
        if inner > 0.0 {
            k.face([at(side, inner), at(side, outer), at(side + 1, outer), at(side + 1, inner)], Vec3::Y, 1.0, paint);
        } else {
            k.tri([Vec3::Y * y, at(side, outer), at(side + 1, outer)], Vec3::Y, 1.0, paint);
        }
    }
}

/// A round pad with its H, which a nose along z points away from.
fn pad(k: &mut Kit<'_>, number: usize) {
    ring(k, 0.0, RADIUS, HIGH, TAR);
    if !k.sees(3.2) {
        return;
    }
    let y = HIGH + 0.014;
    ring(k, RADIUS - 0.5, RADIUS - 0.16, y, LINE);
    ring(k, 3.15, 3.62, y, YELLOW);
    for side in [-1.0, 1.0] {
        let x = side * 1.02;
        k.level([x - 0.27, -1.9, x + 0.27, 1.9], y, 1.0, LINE);
    }
    k.level([-0.75, -0.27, 0.75, 0.27], y, 1.0, LINE);
    if k.sees(0.8) {
        // Behind the tail, for whoever looks the way the helicopter does.
        k.centred(Hand::Heavy, &number.to_string(), [1.9, 1.5], &|it| vec3(it.x, y, it.y - 5.75), Vec3::Y, LINE);
    }
    // Lamps that lie flat around its edge.
    if k.sees(0.18) {
        for lamp in 0..12 {
            let way = Vec2::from_angle(TAU * (lamp as f32 + 0.5) / 12.0) * (RADIUS + 0.22);
            k.post(vec3(way.x, 0.03, way.y), vec3(0.19, 0.05, 0.19), STEEL);
            k.post(vec3(way.x, 0.08, way.y), vec3(0.12, 0.05, 0.12), Paint::new(look::LAMP, [96, 255, 150]));
        }
    }
}

/// The way up from the road, and the paving around the office.
fn lane(k: &mut Kit<'_>) {
    let [a, b] = LANE;
    k.level([a, 0.9, b, 45.2], 0.04, 1.0, TAR);
    k.face([vec3(a, -0.13, -3.6), vec3(b, -0.13, -3.6), vec3(b, 0.04, 1.0), vec3(a, 0.04, 1.0)], Vec3::Y, 1.0, TAR);
    let kerb = Paint::new(look::CONCRETE, [206, 204, 190]).with([3, 0, 0]);
    for x in [a - 0.09, b + 0.09] {
        k.post(vec3(x, 0.0, 22.6), vec3(0.18, 0.09, 43.0), kerb);
    }
    if k.sees(0.5) {
        for piece in 0..10 {
            let z = 3.0 + 4.2 * piece as f32;
            k.level([0.5 * (a + b) - 0.07, z, 0.5 * (a + b) + 0.07, z + 2.0], 0.053, 1.0, LINE);
        }
    }
    k.level([-347.2, 32.2, a - 0.18, 34.2], 0.05, 1.0, PATH);
    k.level([-336.4, 34.2, -334.4, 45.2], 0.05, 1.0, PATH);
}

/// A container with a door and a window, a roof over the bench in front of it, and the name on top.
/// Its front is where z is 0, and faces the road.
fn office(k: &mut Kit<'_>) {
    let (half, deep, low, high) = (3.05, 2.45, 0.24, 2.86);
    k.block(vec3(-half - 0.9, 0.0, -2.3), vec3(half + 0.9, 0.11, deep + 0.4), SLAB);
    let skin = Paint::new(look::IRON, [232, 230, 222]).aged(0.12);
    k.block_shaded(vec3(-half, low, 0.0), vec3(half, high, deep), skin, [0.7, 1.0], true);
    k.block(vec3(-half + 0.2, 0.1, 0.2), vec3(half - 0.2, low, deep - 0.2), INK);
    // Its frame, and a band in the colours of the firm.
    for x in [-half, half] {
        for z in [0.0, deep] {
            k.post(vec3(x, 0.1, z), vec3(0.16, high - 0.04, 0.16), RED);
        }
    }
    for y in [low + 0.06, high] {
        for z in [0.0, deep] {
            k.beam(vec3(-half, y, z), vec3(half, y, z), 0.14, 0.14, RED);
        }
        for x in [-half, half] {
            k.beam(vec3(x, y, 0.0), vec3(x, y, deep), 0.14, 0.14, RED);
        }
    }
    let face = -0.03;
    let glass = |wide: f32, tall: f32, kind: u8| Paint::new(look::JOINERY, [52, 58, 62]).with([(wide * 50.0) as u8, (tall * 50.0) as u8, kind]);
    k.upright(vec2(1.35, face), vec2(2.35, face), low + 0.1, 2.42, [0.7, 0.8], glass(1.0, 2.08, joinery::GLASS_DOOR));
    k.upright(vec2(-2.55, face), vec2(0.75, face), 1.02, 2.38, [0.7, 0.8], glass(1.65, 1.36, joinery::WINDOW));
    k.upright(vec2(2.2, deep - face), vec2(-2.2, deep - face), 1.02, 2.38, [0.8, 0.9], glass(1.45, 1.36, joinery::WINDOW));
    // The step, and the roof in front of it on two posts.
    k.block(vec3(1.15, 0.0, -0.75), vec3(2.55, 0.22, -0.08), SLAB);
    let roof = [vec3(-half, 2.52, -1.75), vec3(half, 2.52, -1.75), vec3(half, 2.78, -0.05), vec3(-half, 2.78, -0.05)];
    k.face(roof, Vec3::Y, 1.0, RED);
    k.face(roof.map(|it| it - Vec3::Y * 0.05), Vec3::NEG_Y, 0.6, WHITE);
    k.beam(vec3(-half, 2.5, -1.75), vec3(half, 2.5, -1.75), 0.07, 0.12, WHITE);
    for x in [-half + 0.08, half - 0.08] {
        k.beam(vec3(x, 0.1, -1.7), vec3(x, 2.48, -1.7), 0.07, 0.07, WHITE);
        k.beam(vec3(x, 2.49, -1.7), vec3(x, 2.75, -0.05), 0.05, 0.08, WHITE);
    }
    k.prop(Prop::Bench, vec3(-1.1, 0.11, -0.62), PI);
    k.prop(Prop::LitterBin, vec3(0.62, 0.11, -0.45), PI);
    // The name on the roof, for the road and for whoever comes from the pads.
    for x in [-2.0, 0.0, 2.0] {
        k.beam(vec3(x, high, 1.0), vec3(x, 3.95, 1.0), 0.06, 0.06, STEEL);
    }
    k.block_shaded(vec3(-2.75, 3.08, 0.94), vec3(2.75, 4.18, 1.06), WHITE, [0.95, 1.0], true);
    k.block_shaded(vec3(-2.75, 3.02, 0.93), vec3(2.75, 3.12, 1.07), RED, [0.95, 1.0], true);
    k.lamp(vec3(0.0, 2.38, -0.9), Lamp::WHITE * 3.2, 7.0);
    if !k.sees(0.6) {
        return;
    }
    for front in [true, false] {
        let mut k = if front { k.at(vec3(0.0, 0.0, 0.94), 0.0) } else { k.at(vec3(0.0, 0.0, 1.06), PI) };
        k.centred(Hand::Heavy, "LANGIT", [0.72, 4.6], &|it| vec3(it.x, 3.55 + it.y, -0.004), Vec3::NEG_Z, INK);
        k.centred(Hand::Heavy, "HELI TOURS", [0.33, 4.6], &|it| vec3(it.x, 3.24 + it.y, -0.004), Vec3::NEG_Z, RED);
    }
    if !k.sees(0.1) {
        return;
    }
    // Slats of the shutter above the door, the air conditioner, and pots with something green.
    let (x, y, z) = (half + 0.10, 1.62, 1.35);
    k.block_shaded(vec3(half + 0.08, y, z - 0.42), vec3(half + 0.42, y + 0.60, z + 0.42), WHITE.aged(0.35), [0.8, 0.95], true);
    let round: Vec<Vec3> = (0..20).map(|it| Vec2::from_angle(TAU * it as f32 / 20.0) * 0.23).map(|it| vec3(half + 0.424, y + 0.30 + it.y, z + 0.09 + it.x)).collect();
    k.fan(&round, Vec3::X, 0.6, INK);
    k.beam(vec3(x, y, z - 0.3), vec3(x, 0.11, z - 0.3), 0.05, 0.05, WHITE);
    for (x, luck) in [(-half + 0.15, 5), (half - 0.05, 9)] {
        k.lathe(vec3(x, 0.11, -2.0), &[(0.17, 0.0), (0.25, 0.40), (0.27, 0.42), (0.27, 0.46), (0.22, 0.46), (0.0, 0.41)], k.round(18), INK);
        k.plant("calathea", vec3(x, 0.52, -2.0), 0.62, luck);
    }
    flights(&mut k.at(vec3(2.72, 0.0, -0.035), 0.0));
}

/// Which flights there are, on a board beside the door.
fn flights(k: &mut Kit<'_>) {
    let (half, low, high) = (0.30, 1.05, 2.05);
    k.block_shaded(vec3(-half, low, -0.02), vec3(half, high, 0.0), INK, [0.8, 0.8], true);
    let mut k = k.little();
    let mut line = |hand: Hand, text: &str, size: f32, y: f32, paint: Paint| {
        k.centred(hand, text, [size, 0.54], &|it| vec3(it.x, y + it.y, -0.023), Vec3::NEG_Z, paint);
    };
    line(Hand::Heavy, "ISLAND FLIGHTS", 0.075, 1.94, GOLD);
    for (row, text) in ["Coast  10 min  900K", "Volcano  25 min  2.1M", "Sunset  15 min  1.4M", "Private  1 hour  6M"].into_iter().enumerate() {
        line(Hand::Print, text, 0.055, 1.80 - 0.13 * row as f32, WHITE);
    }
    line(Hand::Print, "4 seats - 7 am to 6 pm", 0.045, 1.14, WHITE.shaded(0.8));
}

/// The sign at the road. Its front looks at those who come from the roundabout, and there the pads
/// lie to the left.
fn sign(k: &mut Kit<'_>) {
    let half = 1.12;
    for x in [-half + 0.14, half - 0.14] {
        k.post(vec3(x, 0.0, 0.0), vec3(0.12, 3.5, 0.10), STEEL);
    }
    k.block_shaded(vec3(-half, 0.95, -0.09), vec3(half, 3.62, 0.09), WHITE, [0.85, 1.0], true);
    k.block_shaded(vec3(-half - 0.01, 2.52, -0.10), vec3(half + 0.01, 3.63, 0.10), RED, [0.95, 1.0], true);
    k.block_shaded(vec3(-half - 0.01, 2.44, -0.10), vec3(half + 0.01, 2.52, 0.10), GOLD, [0.95, 1.0], true);
    k.lamp(vec3(0.0, 4.1, -1.1), Lamp::WHITE * 2.4, 6.0);
    if !k.sees(0.6) {
        return;
    }
    for front in [true, false] {
        let mut k = if front { k.at(vec3(0.0, 0.0, -0.104), 0.0) } else { k.at(vec3(0.0, 0.0, 0.104), PI) };
        helicopter(&mut k.at(vec3(0.0, 3.17, 0.0), 0.0), if front { 1.0 } else { -1.0 });
        k.centred(Hand::Heavy, "LANGIT", [0.40, 1.9], &|it| vec3(it.x, 2.60 + it.y, 0.0), Vec3::NEG_Z, WHITE);
        let mut k = k.at(Vec3::Z * 0.01, 0.0);
        k.centred(Hand::Heavy, "HELI TOURS", [0.32, 1.9], &|it| vec3(it.x, 2.06 + it.y, 0.0), Vec3::NEG_Z, INK);
        k.centred(Hand::Print, "Island flights", [0.22, 1.7], &|it| vec3(it.x, 1.74 + it.y, 0.0), Vec3::NEG_Z, INK);
        // An arrow to the left, or to the right for those who come back from the terminal.
        let way = if front { -1.0 } else { 1.0 };
        k.block_shaded(vec3(-0.32 - 0.05 * way, 1.24, -0.002), vec3(0.32 - 0.05 * way, 1.40, 0.004), RED, [0.95; 2], true);
        k.fan(&[vec3(way * 0.62, 1.32, -0.003), vec3(way * 0.24, 1.58, -0.003), vec3(way * 0.24, 1.06, -0.003)], Vec3::NEG_Z, 0.95, RED);
    }
}

/// A small one in flat white, whose nose points to the left if `way` is above zero.
fn helicopter(k: &mut Kit<'_>, way: f32) {
    let mut shape = |places: &[(f32, f32)]| {
        let places: Vec<Vec3> = places.iter().map(|&(x, y)| vec3(-way * x, y, 0.0)).collect();
        k.fan(&places, Vec3::NEG_Z, 0.95, WHITE);
    };
    let body: Vec<(f32, f32)> = (0..18).map(|it| Vec2::from_angle(TAU * it as f32 / 18.0)).map(|it| (0.18 + 0.27 * it.x, 0.17 * it.y)).collect();
    shape(&body);
    shape(&[(0.0, 0.10), (0.0, -0.06), (-0.66, 0.02), (-0.66, 0.09)]);
    shape(&[(-0.62, 0.0), (-0.72, 0.24), (-0.80, 0.24), (-0.74, 0.0)]);
    shape(&[(0.15, 0.14), (0.15, 0.26), (0.21, 0.26), (0.21, 0.14)]);
    shape(&[(-0.42, 0.24), (-0.42, 0.275), (0.78, 0.275), (0.78, 0.24)]);
    shape(&[(-0.10, -0.25), (-0.10, -0.215), (0.48, -0.215), (0.48, -0.25)]);
    for x in [0.06, 0.30] {
        shape(&[(x, -0.13), (x + 0.03, -0.13), (x + 0.03, -0.23), (x, -0.23)]);
    }
}

/// It says where the wind comes from, which on this coast is the sea most of the time.
fn sock(k: &mut Kit<'_>) {
    k.post(Vec3::ZERO, vec3(0.7, 0.16, 0.7), SLAB);
    k.tube(&[vec3(0.0, 0.1, 0.0), vec3(0.0, 5.9, 0.0)], &[0.07, 0.04], k.sides(10), WHITE);
    if !k.sees(0.5) {
        return;
    }
    let along = vec3(0.86, -0.20, -0.47).normalize();
    let from = vec3(0.0, 5.62, 0.0) + along * 0.12;
    for piece in 0..5 {
        let at = |share: f32| from + along * 0.46 * share + Vec3::NEG_Y * 0.016 * share * share;
        let radius = |share: f32| 0.33 - 0.036 * share;
        let (a, b) = (piece as f32, piece as f32 + 1.0);
        k.tube(&[at(a), at(b)], &[radius(a), radius(b)], k.sides(14), if piece % 2 == 0 { ORANGE } else { LINE });
    }
}

/// A wheel whose axle runs along x, closed at both sides.
fn wheel(k: &mut Kit<'_>, middle: Vec3, radius: f32, wide: f32) {
    let sides = k.sides(16);
    let half = Vec3::X * 0.5 * wide;
    k.tube(&[middle - half, middle + half], &[radius], sides, RUBBER);
    for side in [-1.0, 1.0] {
        let round = |radius: f32, out: f32| -> Vec<Vec3> {
            (0..sides).map(|it| Vec2::from_angle(TAU * it as f32 / sides as f32) * radius).map(|it| middle + (half + Vec3::X * out) * side + vec3(0.0, it.x, it.y)).collect()
        };
        k.fan(&round(radius, 0.0), Vec3::X * side, 0.8, RUBBER);
        k.fan(&round(0.55 * radius, 0.004), Vec3::X * side, 0.8, WHITE);
    }
}

/// A tank on wheels, from which they are filled. It lies along x.
fn tank(k: &mut Kit<'_>) {
    let (half, radius, high) = (1.25, 0.52, 1.02);
    k.solid(vec3(-half, 0.0, -0.6), vec3(half + 0.5, 1.5, 0.6), false);
    let sides = k.round(24);
    let paint = WHITE;
    k.tube(&[vec3(-half, high, 0.0), vec3(half, high, 0.0)], &[radius], sides, paint);
    for side in [-1.0, 1.0] {
        let round: Vec<Vec3> = (0..sides).map(|it| Vec2::from_angle(TAU * it as f32 / sides as f32) * radius).map(|it| vec3(side * half, high + it.x, it.y)).collect();
        k.fan(&round, Vec3::X * side, 0.85, paint);
    }
    k.tube(&[vec3(-0.30, high, 0.0), vec3(-0.12, high, 0.0)], &[radius + 0.004], sides, RED);
    if !k.sees(0.3) {
        return;
    }
    for z in [-0.42, 0.42] {
        k.beam(vec3(-half, 0.48, z), vec3(half + 0.1, 0.48, z), 0.09, 0.10, STEEL);
        wheel(k, vec3(-0.45, 0.29, z * 1.55), 0.29, 0.18);
    }
    for x in [-0.95, 0.95] {
        k.beam(vec3(x, 0.52, -0.42), vec3(x, 0.52, 0.42), 0.10, 0.10, STEEL);
    }
    // The bar it is pulled by, the pump in its box, the hose, and the lid on top.
    k.beam(vec3(half, 0.46, 0.0), vec3(half + 1.25, 0.34, 0.0), 0.08, 0.08, STEEL);
    k.block_shaded(vec3(half + 0.04, 0.54, -0.36), vec3(half + 0.46, 1.32, 0.36), RED, [0.8, 0.95], true);
    k.lathe(vec3(-0.7, high + radius - 0.03, 0.0), &[(0.20, 0.0), (0.20, 0.09), (0.0, 0.10)], k.sides(14), STEEL);
    if !k.sees(0.1) {
        return;
    }
    let coil: Vec<Vec3> = (0..=54).map(|it| Vec2::from_angle(TAU * it as f32 / 18.0) * (0.19 + 0.0014 * it as f32)).map(|it| vec3(half + 0.50, 0.94 + it.x, it.y)).collect();
    k.tube(&coil, &[0.021], 6, RUBBER);
    let mut k = k.little();
    for front in [true, false] {
        let side = if front { -1.0 } else { 1.0 };
        // Letters bend around the tank.
        let at = |it: Vec2| {
            let angle = (it.y - 0.09) / radius;
            vec3(-side * it.x + 0.55, high + (radius + 0.005) * angle.sin(), side * (radius + 0.005) * angle.cos())
        };
        k.centred(Hand::Heavy, "JET A-1", [0.30, 1.1], &at, Vec3::Z * side, INK);
    }
}

/// A lamp on a mast that shines down on two pads.
fn flood(k: &mut Kit<'_>) {
    k.post(Vec3::ZERO, vec3(0.5, 0.14, 0.5), SLAB);
    k.tube(&[vec3(0.0, 0.1, 0.0), vec3(0.0, 8.4, 0.0)], &[0.11, 0.07], k.sides(10), STEEL);
    k.beam(vec3(-0.75, 8.35, 0.0), vec3(0.75, 8.35, 0.0), 0.08, 0.08, STEEL);
    for x in [-0.5, 0.5] {
        k.block_shaded(vec3(x - 0.24, 8.12, -0.02), vec3(x + 0.24, 8.44, 0.16), INK, [0.9; 2], true);
        k.block_shaded(vec3(x - 0.20, 8.10, 0.0), vec3(x + 0.20, 8.40, 0.18), Paint::new(look::LAMP, [255, 240, 214]), [0.9; 2], true);
    }
    k.glows(Lamp { cone: Some((vec3(0.0, -0.62, 0.78), 1.15)), haze: 0.6, ..Lamp::new(vec3(0.0, 8.2, 0.4), Lamp::WHITE * 15.0, 34.0) });
}

fn cone(k: &mut Kit<'_>) {
    if !k.sees(0.5) {
        return;
    }
    k.post(Vec3::ZERO, vec3(0.36, 0.03, 0.36), RUBBER);
    let sides = k.sides(14);
    k.lathe(Vec3::ZERO, &[(0.14, 0.03), (0.098, 0.23)], sides, ORANGE);
    k.lathe(Vec3::ZERO, &[(0.098, 0.23), (0.068, 0.37)], sides, LINE);
    k.lathe(Vec3::ZERO, &[(0.068, 0.37), (0.034, 0.53), (0.0, 0.535)], sides, ORANGE);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Mesh;
    use crate::mesh::Detail;

    #[test]
    fn a_helicopter_has_room_on_every_pad_and_ahead_of_it() {
        let mut mesh = Mesh::default();
        // This kit looks to the south, with the west on its right.
        heliport(&mut Kit::new(&mut mesh, Detail::Near, Vec3::ZERO, vec2(0.0, 1.0)));
        let nose = vec2(-TURN.sin(), TURN.cos());
        for corner in &mesh.corners {
            let [x, y, z] = corner.position;
            for pad in PADS {
                let from = vec2(x + pad.x, z - pad.y);
                let far = from.length();
                assert!(far > 8.6 || y < 0.2, "at {x} {y} {z} something stands {far} m from the middle of a pad");
                // On its way up over the field it meets nothing.
                let along = from.dot(nose);
                let ahead = along > 0.0 && (from - nose * along).length() < 9.0;
                assert!(!ahead || y < 0.2, "at {x} {y} {z} something stands in the way of whoever takes off");
            }
        }
        // They stand clear of each other as well.
        for pair in PADS.windows(2) {
            assert!(pair[0].distance(pair[1]) > 2.0 * RADIUS + 5.0);
        }
    }

    #[test]
    fn what_is_drawn_from_further_away_costs_less() {
        let count = |detail: Detail| {
            let mut mesh = Mesh::default();
            heliport(&mut Kit::new(&mut mesh, detail, Vec3::ZERO, vec2(0.0, 1.0)));
            mesh.triangles()
        };
        let counts = Detail::ALL.map(count);
        println!("triangles from near to far: {counts:?}");
        assert!(counts.is_sorted_by(|a, b| a >= b) && counts[0] < 16_000 && counts[3] < 700, "{counts:?}");
    }
}
