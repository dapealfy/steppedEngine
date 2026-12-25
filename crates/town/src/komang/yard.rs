//! The yard behind her house: a passage from the lane, through which a scooter gets, washing on
//! two lines, a tank with water, and the gallery in front of the rooms.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use glam::{Vec2, Vec3, vec2, vec3};

use super::room::GARDEN;
use super::stall::bucket;
use super::{BLACK, CONCRETE, CREAM, DEEP, FLOOR, GREEN, HALF, HOUSE, IRON, PLANK, STEEL, TERRACE, WHITE};
use crate::Prop;
use crate::dice::Dice;
use crate::home::garden;
use crate::mesh::{Kit, Paint, joinery, look};

/// The wall towards the neighbour on the left, and the low one at the end: how high they are.
const WALL: f32 = 1.95;
const LOW: f32 = 1.12;
/// The same beside the place where people stop, for one has to see the warung from the lane.
const FENCE: f32 = 0.82;
const THIN: f32 = 0.12;
/// The gallery: its edge, and how far it goes.
const GALLERY: [f32; 2] = [0.10, 21.60];
/// The small house in the far corner, where everybody washes, with the tank on it.
const BATH: [f32; 4] = [-4.88, 21.55, -2.95, 23.88];
const BATH_TOP: f32 = 2.12;
/// Where a scooter stands below its own small roof.
const SCOOTER: Vec2 = vec2(-4.12, 13.5);

const MOSSY: Paint = Paint::new(look::PARAS, [168, 162, 146]).aged(0.8);
const SOIL: Paint = Paint::new(look::EARTH, [112, 88, 64]).aged(0.5);

pub(super) fn yard(kit: &mut Kit<'_>) {
    ground(kit);
    walls(kit);
    gallery(kit);
    bath(kit);
    shed(kit);
    let mut green = Dice::new(5);
    let [x0, z0, x1, z1] = GARDEN;
    // Nothing grows in front of the last window: one sees the water from there.
    garden(kit, &mut green, [x0 + 2.4, z0 + 0.8, x1, z1], 2);
    for (x, z, scale, luck) in [(0.35, 23.2, 0.95, 3), (-0.7, 23.35, 0.7, 5)] {
        kit.plant("banana", vec3(x, -0.03, z), scale, luck);
    }
    if !kit.sees(0.2) {
        return;
    }
    washing(kit);
    traces(kit);
}

fn ground(kit: &mut Kit<'_>) {
    let [_, _, _, back] = HOUSE;
    // Earth that is swept every morning, and a path of concrete to the wall at the end.
    kit.level([-HALF, back, -1.35, DEEP], 0.004, 0.8, SOIL);
    kit.level([-1.35, back, GALLERY[0], DEEP], 0.014, 0.75, CONCRETE.shaded(0.96));
    kit.level([GALLERY[0], GALLERY[1], HALF, DEEP], 0.004, 0.7, SOIL.shaded(0.85));
    kit.block(vec3(GALLERY[0], 0.0, back), vec3(1.35, FLOOR, GALLERY[1]), Paint::new(look::CONCRETE, [140, 110, 94]).aged(0.6));
}

/// Around the yard, with a gate to the lane that stands open all day.
fn walls(kit: &mut Kit<'_>) {
    let top = CONCRETE.shaded(0.8);
    let coping = |kit: &mut Kit<'_>, low: Vec3, high: Vec3| {
        kit.block(low, high, MOSSY);
        if kit.sees(0.25) {
            kit.block_shaded(vec3(low.x - 0.03, high.y, low.z - 0.03), vec3(high.x + 0.03, high.y + 0.05, high.z + 0.03), top, [0.9, 1.0], true);
        }
    };
    coping(kit, vec3(-HALF, -0.3, 0.35), vec3(-HALF + THIN, FENCE, HOUSE[1]));
    coping(kit, vec3(-HALF, -0.3, HOUSE[1]), vec3(-HALF + THIN, WALL, DEEP));
    coping(kit, vec3(-HALF + THIN, -0.3, DEEP - THIN), vec3(HALF, LOW, DEEP));
    coping(kit, vec3(HALF - THIN, -0.3, GALLERY[1]), vec3(HALF, WALL, DEEP - THIN));
    kit.block(vec3(HOUSE[2], -0.3, 0.9), vec3(HALF, FENCE, HOUSE[1]), MOSSY.shaded(0.95));
    let pier = |kit: &mut Kit<'_>, x: f32| kit.block(vec3(x - 0.13, 0.0, TERRACE - 0.02), vec3(x + 0.13, 2.15, TERRACE + 0.24), CREAM.shaded(0.86).aged(0.7));
    pier(kit, -HALF + 0.13);
    if !kit.sees(0.2) {
        return;
    }
    // Its one leaf, of iron bars, lies along the wall.
    let mut kit = kit.at(vec3(-HALF + 0.21, 0.05, TERRACE + 0.28), -FRAC_PI_2 + 0.05);
    let (wide, high) = (1.36, 1.85);
    for y in [0.02, 0.60, high] {
        kit.beam(vec3(0.0, y, 0.0), vec3(wide, y, 0.0), 0.035, 0.035, GREEN);
    }
    for bar in 0..=11 {
        let x = wide * bar as f32 / 11.0;
        let thick = if bar % 11 == 0 { 0.035 } else { 0.014 };
        kit.beam(vec3(x, 0.02, 0.0), vec3(x, high, 0.0), thick, thick, GREEN);
    }
    for way in [Vec3::Z, Vec3::NEG_Z] {
        let at = 0.004 * way;
        kit.face([vec3(0.0, 0.02, 0.0) + at, vec3(wide, 0.02, 0.0) + at, vec3(wide, 0.60, 0.0) + at, vec3(0.0, 0.60, 0.0) + at], way, 0.7, GREEN.shaded(0.9));
    }
}

/// The roof over the rooms, which reaches over the way to them, and its posts.
fn gallery(kit: &mut Kit<'_>) {
    let back = HOUSE[3];
    let (left, right) = (GALLERY[0] - 0.35, HOUSE[2] + 0.12);
    let (low, high) = (2.52, 3.16);
    let iron = IRON;
    kit.sheet([vec3(right, high, back - 0.05), vec3(right, high, GALLERY[1] + 0.35)], [vec3(left, low, back - 0.05), vec3(left, low, GALLERY[1] + 0.35)], iron, iron.shaded(0.6));
    // Above the last wall one sees under the iron otherwise.
    let slope = (high - low) / (right - left);
    let at = |x: f32| low + slope * (x - left) - 0.06;
    let (z, top) = (GALLERY[1], super::room::TOP);
    let from = left + (top + 0.06 - low) / slope;
    kit.tri([vec3(from, top, z), vec3(HOUSE[2], top, z), vec3(HOUSE[2], at(HOUSE[2]), z)], Vec3::Z, 0.6, CREAM.shaded(0.8).aged(0.8));
    kit.face([vec3(HOUSE[2], top, back), vec3(HOUSE[2], top, z), vec3(HOUSE[2], at(HOUSE[2]), z), vec3(HOUSE[2], at(HOUSE[2]), back)], Vec3::X, 0.6, CREAM.shaded(0.8).aged(0.8));
    // The wall of the house holds its near end: a post there would stand right behind the curtain.
    let post = GALLERY[0] + 0.12;
    for z in [15.05, 18.25, 21.40] {
        kit.stave(vec3(post, FLOOR, z), vec3(0.09, low - FLOOR + 0.02, 0.09), PLANK);
    }
    if !kit.sees(0.2) {
        return;
    }
    kit.block_shaded(vec3(post - 0.04, low - 0.04, back), vec3(post + 0.04, low + 0.05, GALLERY[1]), PLANK.shaded(0.9), [0.5, 0.5], true);
    if !kit.near() {
        return;
    }
    for z in 0..11 {
        let z = back + 0.3 + 0.97 * z as f32;
        kit.beam(vec3(left + 0.05, at(left + 0.05) - 0.01, z), vec3(1.32, at(1.32) - 0.01, z), 0.05, 0.05, PLANK.shaded(0.8));
    }
    // Sandals stand where somebody is at home.
    let mut kit = kit.little();
    for (x, z, turn, colour) in [(1.10, 13.35, 0.3, [44, 60, 110]), (1.05, 16.50, -0.4, [150, 48, 60]), (0.98, 16.72, 0.2, [36, 36, 38])] {
        for side in [-0.06, 0.06] {
            let mut kit = kit.at(vec3(x, FLOOR, z + side), FRAC_PI_2 + turn + side);
            let sole: Vec<Vec3> = [(-0.035, -0.12), (0.03, -0.12), (0.042, 0.0), (0.045, 0.10), (0.0, 0.135), (-0.04, 0.10), (-0.036, 0.0)].map(|(x, z)| vec3(x, 0.018, z)).to_vec();
            kit.fan(&sole, Vec3::Y, 0.6, Paint::new(look::PAINT, colour).aged(0.5));
            let strap = Paint::new(look::PAINT, [200, 196, 186]).aged(0.5);
            kit.tube(&[vec3(-0.04, 0.018, 0.0), vec3(0.0, 0.045, 0.06), vec3(0.04, 0.018, 0.0)], &[0.006], 5, strap);
        }
    }
}

/// Behind it everybody washes. The tank on it feeds the tap in front.
fn bath(kit: &mut Kit<'_>) {
    let [x0, z0, x1, z1] = BATH;
    let paint = Paint::new(look::PLASTER, [150, 170, 160]).aged(0.8);
    kit.block(vec3(x0, 0.0, z0), vec3(x1, BATH_TOP, z1), paint);
    kit.block_shaded(vec3(x0 - 0.02, BATH_TOP, z0 - 0.10), vec3(x1 + 0.10, BATH_TOP + 0.10, z1), CONCRETE, [0.8, 1.0], true);
    let foot = vec3(-3.95, BATH_TOP + 0.10, 22.75);
    let mut dice = Dice::new(4);
    kit.water_tank(foot, &mut dice);
    if !kit.sees(0.2) {
        return;
    }
    let door = Paint::new(look::JOINERY, [112, 142, 176]).with([36, 95, joinery::PANELLED]).aged(0.6);
    kit.picture(vec2(-3.95, z0 - 0.012), vec2(-3.23, z0 - 0.012), 0.03, 1.93, [0.0, 0.0, 0.72, 1.9], door);
    for [a, b, c, d] in [[-4.01, 0.0, -3.95, 1.99], [-3.23, 0.0, -3.17, 1.99], [-3.95, 1.93, -3.23, 1.99]] {
        kit.block_shaded(vec3(a, b, z0 - 0.03), vec3(c, d, z0), PLANK, [0.6, 0.6], true);
    }
    // Holes for the steam.
    for hole in 0..5 {
        let x = -4.78 + 0.13 * hole as f32;
        kit.block(vec3(x, 1.62, z0 - 0.004), vec3(x + 0.07, 1.80, z0), BLACK);
    }
    if !kit.near() {
        return;
    }
    let mut kit = kit.little();
    let pipe = Paint::new(look::PAINT, [186, 188, 188]).with([90, 0, 0]).aged(0.6);
    let x = x1 + 0.03;
    kit.tube(&[vec3(foot.x + 0.3, BATH_TOP + 0.16, 22.75), vec3(x, BATH_TOP + 0.16, 22.75), vec3(x, 0.62, 22.75), vec3(x, 0.62, 22.0), vec3(x + 0.10, 0.62, 22.0)], &[0.013], 8, pipe);
    kit.tube(&[vec3(x + 0.10, 0.625, 22.0), vec3(x + 0.13, 0.60, 22.0), vec3(x + 0.13, 0.56, 22.0)], &[0.012], 8, STEEL);
    kit.beam(vec3(x + 0.10, 0.655, 21.965), vec3(x + 0.10, 0.655, 22.035), 0.012, 0.008, Paint { colour: [186, 44, 38], ..STEEL });
    bucket(&mut kit, vec3(x + 0.16, 0.014, 22.0), [188, 60, 120]);
}

/// A small roof of iron along the wall, below which one of them keeps a scooter.
fn shed(kit: &mut Kit<'_>) {
    let wall = -HALF + THIN;
    let (near, far) = (SCOOTER.y - 1.25, SCOOTER.y + 1.25);
    let iron = IRON.shaded(0.8);
    kit.sheet([vec3(wall, 2.34, near), vec3(wall, 2.34, far)], [vec3(-3.22, 2.10, near), vec3(-3.22, 2.10, far)], iron, iron.shaded(0.6));
    for z in [near + 0.1, far - 0.1] {
        kit.stave(vec3(-3.30, 0.0, z), vec3(0.06, 2.07, 0.06), PLANK);
        kit.stave(vec3(wall + 0.05, 0.0, z), vec3(0.06, 2.28, 0.06), PLANK);
    }
    kit.level([wall, near, -3.22, far], 0.016, 0.5, CONCRETE.shaded(0.85));
}

/// What somebody has washed, on two lines along the yard.
#[derive(Clone, Copy)]
enum Piece {
    Shirt,
    Trousers,
    /// How wide and how long it is, and what is woven into it, as [`look::CLOTH`] has it.
    Flat(f32, f32, u8),
}

fn washing(kit: &mut Kit<'_>) {
    let (long, high) = (3.70, 1.98);
    let white = [222, 220, 210];
    let first = [(Piece::Flat(0.95, 1.05, 0), [150, 64, 58]), (Piece::Shirt, white), (Piece::Shirt, [58, 82, 120]), (Piece::Flat(0.52, 0.86, 2), [196, 206, 196])];
    let second = [(Piece::Trousers, [52, 66, 92]), (Piece::Shirt, [196, 156, 62]), (Piece::Flat(1.05, 1.0, 1), white), (Piece::Trousers, [92, 88, 74])];
    // They are out of the way of the scooter, and of whoever looks after it from behind.
    for (x, pieces, own) in [(-2.60, first, 0.0), (-2.0, second, 2.0)] {
        // Here x runs along the line, towards the house.
        let mut kit = kit.at(vec3(x, 0.0, 20.75), FRAC_PI_2);
        for end in [0.0, long] {
            kit.stave(vec3(end, 0.0, 0.0), vec3(0.06, high + 0.05, 0.06), PLANK);
        }
        let mut kit = kit.little();
        // The line hangs through a little.
        let line = |x: f32| {
            let t = x / long;
            vec3(x, high - 0.16 * 4.0 * t * (1.0 - t), 0.0)
        };
        let places: Vec<Vec3> = (0..=8).map(|it| line(long * it as f32 / 8.0)).collect();
        kit.tube(&places, &[0.003], 4, BLACK.shaded(1.6));
        let mut x = 0.18;
        for (index, (piece, colour)) in pieces.into_iter().enumerate() {
            let wide = match piece {
                Piece::Shirt => 0.66,
                Piece::Trousers => 0.42,
                Piece::Flat(wide, ..) => wide,
            };
            let middle = line(x + 0.5 * wide);
            let mut kit = kit.at(middle, 0.0);
            hangs(&mut kit, piece, Paint::new(look::CLOTH, colour).aged(0.3), own + index as f32 * 1.7);
            if kit.near() {
                for side in [-0.38, 0.38] {
                    kit.block(vec3(side * wide - 0.006, -0.05, -0.012), vec3(side * wide + 0.006, 0.025, 0.012), PLANK.shaded(1.4));
                }
            }
            x += wide + 0.13;
        }
    }
}

/// One piece of it below the middle of where it is pinned.
fn hangs(kit: &mut Kit<'_>, piece: Piece, paint: Paint, own: f32) {
    let wave = |x: f32, down: f32| 0.030 * down.max(0.0).sqrt() * (9.0 * x + own).sin() + 0.02 * down * (4.0 * x + 2.0 * own).cos();
    let fine = if kit.near() { [12, 6] } else { [4, 2] };
    let mut cloth = |size: Vec2, at: &dyn Fn(f32, f32) -> Vec2, paint: Paint| {
        for way in [1.0, -1.0] {
            let place = |u: f32, v: f32| {
                let flat = at(u, v);
                vec3(flat.x, -flat.y, wave(flat.x, flat.y) + 0.002 * way)
            };
            kit.surface(fine, size, &place, &|_| Vec3::Z * way, 0.9, paint);
        }
    };
    match piece {
        Piece::Flat(wide, long, woven) => cloth(vec2(wide, long), &|u, v| vec2(wide * (u - 0.5), long * v), paint.with([woven, 0, 0])),
        Piece::Trousers => {
            cloth(vec2(0.42, 0.24), &|u, v| vec2(0.42 * (u - 0.5), 0.24 * v), paint);
            for side in [-1.0, 1.0] {
                cloth(vec2(0.2, 0.75), &|u, v| vec2(side * (0.108 + 0.02 * v) + (0.205 - 0.03 * v) * (u - 0.5), 0.23 + 0.74 * v), paint.shaded(0.96));
            }
        }
        // It is pinned at its shoulders, and its sleeves hang down.
        Piece::Shirt => {
            let neck = |u: f32| 0.075 * (1.0 - ((u - 0.5) / 0.19).powi(2)).max(0.0);
            cloth(vec2(0.5, 0.68), &|u, v| vec2((0.50 + 0.03 * v) * (u - 0.5), neck(u) + (0.68 - neck(u)) * v), paint);
            for side in [-1.0, 1.0] {
                cloth(vec2(0.18, 0.2), &|u, v| vec2(side * (0.245 + (0.15 - 0.05 * u) * v), 0.005 + 0.19 * u + 0.15 * v), paint.shaded(0.94));
            }
        }
    }
}

/// Pots, weeds, a cage without its bird, and everything else that ends up in a yard.
fn traces(kit: &mut Kit<'_>) {
    let mut dice = Dice::new(23);
    kit.pots(vec3(-0.16, 0.0, 12.2), vec3(-0.16, 0.0, 15.0), 4, &mut dice);
    kit.pots(vec3(-0.18, 0.0, 19.6), vec3(-0.18, 0.0, 21.4), 3, &mut dice);
    kit.pots(vec3(-4.6, 0.0, 18.9), vec3(-4.6, 0.0, 20.9), 3, &mut dice);
    for _ in 0..16 {
        let at = vec3(dice.range(-4.8, -4.6), -0.01, dice.range(15.2, 21.2));
        let asset = dice.pick(&["weed", "grass", "fern"]);
        let (scale, luck) = (dice.range(0.2, 0.4), dice.seed() % 8);
        kit.plant(asset, at, scale, luck);
    }
    // Along the back of the house: nothing stands in the way of the scooter.
    kit.prop(Prop::GasBottles, vec3(-2.62, 0.0, HOUSE[3] + 0.44), 0.0);
    kit.prop(Prop::BeerCrates, vec3(-1.76, 0.0, HOUSE[3] + 0.34), 0.0);
    kit.prop(Prop::PlasticCrate, vec3(-1.55, 0.016, 19.9), 0.5);
    kit.prop(Prop::WhiteChair, vec3(0.78, FLOOR, 20.6), PI + 0.5);
    if !kit.near() {
        return;
    }
    let mut kit = kit.little();
    cage(&mut kit, vec3(0.62, 2.20, 15.9));
    // Her broom of palm ribs leans at the corner of the house.
    let foot = vec3(-1.05, 0.02, HOUSE[3] + 0.32);
    kit.tube(&[foot + vec3(0.0, 0.42, -0.10), foot + vec3(0.05, 1.18, -0.29)], &[0.014], 6, PLANK.shaded(1.2));
    for rib in 0..22 {
        let way = Vec2::from_angle(rib as f32 * 2.4) * 0.075 * ((rib as f32 + 1.0) / 22.0).sqrt();
        kit.tube(&[foot + vec3(0.2 * way.x, 0.46, -0.11 + 0.2 * way.y), foot + vec3(way.x, 0.0, way.y)], &[0.004, 0.002], 4, PLANK.shaded(0.9));
    }
    // A small offering before each of the doors, and one in the middle of the way in.
    for (x, z) in [(1.13, 12.15), (1.13, 15.35), (-4.1, 3.0), (-0.1, 2.75)] {
        let y = if x > 0.0 { FLOOR } else { 0.015 };
        offering(&mut kit.at(vec3(x, y, z), 0.3 * z));
    }
}

/// A tray of palm leaf with petals and a stick of incense.
fn offering(kit: &mut Kit<'_>) {
    let leaf = Paint::new(look::LEAF, [128, 156, 62]).aged(0.1);
    kit.block(vec3(-0.06, 0.0, -0.06), vec3(0.06, 0.012, 0.06), leaf.shaded(0.8));
    for (index, colour) in [[236, 98, 148], [250, 214, 66], [244, 240, 232], [226, 70, 60], [250, 170, 60]].into_iter().enumerate() {
        let at = Vec2::from_angle(index as f32 * 1.26) * 0.030;
        kit.lathe(vec3(at.x, 0.012, at.y), &[(0.0, 0.0), (0.017, 0.006), (0.012, 0.014), (0.0, 0.016)], 7, Paint { colour, ..leaf });
    }
    kit.tube(&[vec3(0.01, 0.015, 0.0), vec3(0.03, 0.17, 0.01)], &[0.0016], 4, Paint { colour: [176, 50, 40], ..WHITE });
}

/// A round cage for a bird that hangs below the iron.
fn cage(kit: &mut Kit<'_>, middle: Vec3) {
    let wood = PLANK.shaded(1.25);
    kit.tube(&[middle + Vec3::Y * 0.34, middle + Vec3::Y * 0.38], &[0.003], 4, BLACK);
    kit.lathe(middle - Vec3::Y * 0.20, &[(0.0, 0.0), (0.165, 0.0), (0.170, 0.02), (0.165, 0.045), (0.0, 0.046)], 18, wood.shaded(0.8));
    for bar in 0..24 {
        let way = Vec2::from_angle(bar as f32 / 24.0 * TAU);
        let line = [(0.158, -0.17), (0.158, 0.10), (0.125, 0.22), (0.02, 0.31)].map(|(out, up)| middle + vec3(way.x * out, up, way.y * out));
        kit.tube(&line, &[0.0022], 3, wood);
    }
    kit.lathe(middle + Vec3::Y * 0.09, &[(0.158, 0.0), (0.163, 0.006), (0.158, 0.012)], 18, wood);
    kit.lathe(middle + Vec3::Y * 0.29, &[(0.03, 0.0), (0.02, 0.05), (0.0, 0.055)], 8, wood.shaded(0.8));
}
