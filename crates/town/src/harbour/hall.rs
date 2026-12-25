//! The hall where tickets to Lombok are sold: a tiled roof on posts of concrete, open to three
//! sides, and in the west a room with two windows for those who sell them.

use glam::{Vec2, Vec3, vec2, vec3};
use studio_core::Lamp;
use studio_core::harbour::QUAY;

use super::signs::{self, Rule};
use super::{BLUE, BLUE_STEEL, BULB, CONCRETE, GREY_STEEL, WHITE, WHITE_STEEL};
use crate::dice::Dice;
use crate::layout::Lot;
use crate::mesh::{Detail, Kit, Mesh, Paint, look};
use crate::parts::{Fill, Opening, Shade, Wall};
use crate::props::Prop;
use crate::roof::{Roof, Under};

/// Its floor on the plan, and how high that lies.
const AREA: [f32; 4] = [-31.0, 87.0, -11.0, 99.0];
pub(super) const FLOOR: f32 = QUAY + 0.3;
/// Where the wall with the windows stands, and how thick it is.
const WALL: f32 = -25.5;
const THICK: f32 = 0.16;
/// The middles of both windows along that wall, how wide they are, and from where to where up.
const WINDOWS: [f32; 2] = [90.4, 94.0];
const WIDE: f32 = 1.35;
const HATCH: [f32; 2] = [FLOOR + 1.04, FLOOR + 2.16];
/// The eaves.
const EAVES: f32 = FLOOR + 3.25;

const TILES: Paint = Paint::new(look::TILES, [150, 88, 66]).aged(0.6);
const BOARDS: Paint = Paint::new(look::WOOD, [96, 74, 54]).aged(0.5);
const COUNTER: Paint = Paint::new(look::WOOD, [122, 84, 52]).aged(0.4);
const CURTAIN: Paint = Paint::new(look::PAINT, [104, 126, 138]).aged(0.6).with([110, 0, 0]);

pub(super) fn hall(kit: &mut Kit<'_>) {
    let [x0, z0, x1, z1] = AREA;
    let tiles = Paint::new(look::FLOOR, [168, 158, 142]).aged(0.5);
    kit.block(vec3(x0 - 0.75, QUAY - 0.3, z0 - 0.75), vec3(x1 + 0.75, QUAY + 0.15, z1 + 0.75), CONCRETE);
    kit.block(vec3(x0 - 0.4, QUAY, z0 - 0.4), vec3(x1 + 0.4, FLOOR, z1 + 0.4), tiles);
    roof(kit);
    posts(kit);
    room(kit);
    window_wall(kit);
    lamps(kit);
    if kit.near() {
        fan(&mut kit.at(vec3(-17.6, EAVES - 0.2, 93.0), 0.0));
    }
    for (x, z) in [(-19.4, 89.6), (-19.4, 92.6), (-19.4, 95.6), (-14.6, 91.1), (-14.6, 94.1)] {
        kit.prop(Prop::Bench, vec3(x, FLOOR, z), -std::f32::consts::FRAC_PI_2);
    }
}

fn roof(kit: &mut Kit<'_>) {
    let [x0, z0, x1, z1] = AREA;
    let half = 0.5 * vec2(x1 - x0, z1 - z0) + 1.5;
    kit.hip(&Roof {
        middle: 0.5 * vec2(x0 + x1, z0 + z1),
        half,
        eaves: EAVES,
        rise: 3.1,
        cover: TILES,
        thick: 0.06,
        under: Under::Rafters(BOARDS),
        board: Paint::new(look::WOOD, [52, 92, 128]).aged(0.6),
        ridge: TILES.shaded(0.85),
        crown: None,
    });
    if !kit.sees(0.4) {
        return;
    }
    // Beams on the posts, and trusses from side to side.
    for z in [z0 + 0.3, z1 - 0.3] {
        kit.block_shaded(vec3(x0 + 0.2, EAVES - 0.32, z - 0.13), vec3(x1 - 0.2, EAVES + 0.02, z + 0.13), WHITE, [0.5, 0.4], true);
    }
    for x in [x0 + 0.3, x1 - 0.3] {
        kit.block_shaded(vec3(x - 0.13, EAVES - 0.32, z0 + 0.2), vec3(x + 0.13, EAVES + 0.02, z1 - 0.2), WHITE, [0.5, 0.4], true);
    }
    for x in COLUMNS {
        let (a, b, top) = (vec3(x, EAVES + 0.05, z0 + 0.2), vec3(x, EAVES + 0.05, z1 - 0.2), vec3(x, EAVES + 2.4, 0.5 * (z0 + z1)));
        kit.beam(a, b, 0.12, 0.2, BOARDS);
        for foot in [a, b] {
            kit.beam(foot, top, 0.1, 0.16, BOARDS);
        }
        kit.beam(vec3(x, EAVES, 0.5 * (z0 + z1)), top, 0.12, 0.12, BOARDS);
    }
}

/// Where the posts stand along both sides.
const COLUMNS: [f32; 5] = [WALL, -21.9, -18.3, -14.7, -11.3];

fn posts(kit: &mut Kit<'_>) {
    let [_, z0, _, z1] = AREA;
    for x in COLUMNS {
        for z in [z0 + 0.3, z1 - 0.3] {
            let foot = vec3(x, FLOOR, z);
            kit.firm_box(foot - vec3(0.16, 0.0, 0.16), foot + vec3(0.16, 3.0, 0.16), true);
            if kit.sees(1.2) {
                kit.post(foot, vec3(0.34, 1.05, 0.34), BLUE);
                kit.post(foot + Vec3::Y * 1.05, vec3(0.28, EAVES - 0.32 - FLOOR - 1.05, 0.28), WHITE);
            }
        }
    }
}

/// The room behind the windows, with all that is seen through them.
fn room(kit: &mut Kit<'_>) {
    let [x0, z0, _, z1] = AREA;
    let shade = Shade { ground: Some(FLOOR), eaves: Some(EAVES) };
    let louvres = |middle: f32| Opening::new(middle, 1.1, 1.3, 1.0, Fill::Louvres(Paint::new(look::PAINT, [48, 96, 140])));
    let door = Opening::new(3.9, 0.9, 0.0, 2.1, Fill::Door(Paint::new(look::PAINT, [48, 90, 128])));
    let outside = |from: Vec2, to: Vec2, paint: Paint, high: f32| Wall { from, to, low: FLOOR, high, paint, shade, thick: 0.1 };
    let (south, north) = (z0 + 0.12, z1 - 0.12);
    let corners = [vec2(WALL, north), vec2(x0, north), vec2(x0, south), vec2(WALL, south)];
    let openings: [&[Opening]; 3] = [&[door], &[louvres(3.4), louvres(8.2)], &[louvres(2.7)]];
    for side in 0..3 {
        let (from, to) = (corners[side], corners[side + 1]);
        kit.wall(&outside(from, to, WHITE, EAVES), openings[side]);
    }
    kit.blue_foot([x0, south, WALL, north], [FLOOR, FLOOR + 0.98], [None, None, Some([3.45, 4.35]), None]);
    if !kit.sees(0.2) {
        return;
    }
    // Seen from within.
    let inside = Paint::new(look::PLASTER, [176, 190, 186]).aged(0.5);
    let (a, b) = (x0 + 0.14, WALL - THICK);
    let (south, north) = (south + 0.14, north - 0.14);
    for (from, to) in [(vec2(a, south), vec2(a, north)), (vec2(a, north), vec2(b, north)), (vec2(b, south), vec2(a, south))] {
        kit.upright(from, to, FLOOR, FLOOR + 2.9, [0.35, 0.25], inside);
    }
    kit.ceiling([a, south, b, north], FLOOR + 2.9, 0.2, inside);
    if kit.near() {
        let mut kit = kit.little();
        files(&mut kit, a, [89.0, 91.6]);
        calendar(&mut kit, a + 0.012, 92.75);
        desk(&mut kit);
    }
}

/// Shelves with everything that a harbour has written down in thirty years.
fn files(kit: &mut Kit<'_>, wall: f32, [from, to]: [f32; 2]) {
    let mut dice = Dice::new(71);
    let steel = Paint::new(look::PAINT, [104, 114, 110]).aged(0.4).with([70, 0, 0]);
    let deep = 0.36;
    kit.upright(vec2(wall + 0.01, from), vec2(wall + 0.01, to), FLOOR, FLOOR + 2.0, [0.3, 0.3], steel.shaded(0.5));
    for z in [from, to] {
        kit.block(vec3(wall, FLOOR, z - 0.02), vec3(wall + deep, FLOOR + 2.02, z + 0.02), steel);
    }
    for shelf in 0..6 {
        let low = FLOOR + 0.08 + 0.385 * shelf as f32;
        kit.block(vec3(wall, low - 0.03, from), vec3(wall + deep, low, to), steel);
        let mut z = from + 0.05;
        while shelf < 5 && z + 0.12 < to {
            let wide = dice.range(0.045, 0.085);
            if dice.chance(0.06) {
                z += 0.2;
                continue;
            }
            let (front, high) = (wall + deep - dice.range(0.02, 0.06), dice.range(0.27, 0.32));
            let colour = dice.pick(&[[44, 76, 118], [38, 40, 44], [44, 76, 118], [120, 46, 42], [148, 144, 130], [56, 92, 76]]);
            let paint = Paint::new(look::PAINT, colour).aged(0.3).with([50, 0, 0]);
            kit.upright(vec2(front, z), vec2(front, z + wide), low, low + high, [0.35, 0.45], paint);
            kit.upright(vec2(front + 0.002, z + 0.2 * wide), vec2(front + 0.002, z + 0.8 * wide), low + 0.15, low + 0.24, [0.5, 0.5], Paint::new(look::PAINT, [206, 200, 182]));
            z += wide + 0.004;
        }
    }
}

/// A calendar on the wall in the west, with a picture of the sea.
fn calendar(kit: &mut Kit<'_>, x: f32, z: f32) {
    let mut sheet = |z0: f32, z1: f32, y0: f32, y1: f32, layer: f32, colour: [u8; 3]| {
        let x = x + 0.002 * layer;
        kit.upright(vec2(x, z + z0), vec2(x, z + z1), FLOOR + y0, FLOOR + y1, [0.6, 0.6], Paint::new(look::PAINT, colour).with([60, 0, 0]));
    };
    sheet(0.0, 0.46, 1.25, 1.95, 0.0, [226, 222, 208]);
    sheet(0.02, 0.44, 1.60, 1.77, 1.0, [40, 104, 128]);
    sheet(0.02, 0.44, 1.77, 1.92, 1.0, [226, 164, 104]);
    for row in 0..5 {
        for day in 0..7 {
            let (left, low) = (0.035 + 0.057 * day as f32, 1.52 - 0.052 * row as f32);
            sheet(left, left + 0.030, low, low + 0.026, 1.0, if day == 0 { [180, 52, 46] } else { [70, 70, 74] });
        }
    }
}

/// The table behind the windows, with the cash box, tickets, a stamp and a glass of coffee.
fn desk(kit: &mut Kit<'_>) {
    let top = FLOOR + 0.75;
    kit.block(vec3(-28.9, top - 0.05, 92.0), vec3(-28.0, top, 94.6), COUNTER);
    for (x, z) in [(-28.8, 92.1), (-28.1, 92.1), (-28.8, 94.5), (-28.1, 94.5)] {
        kit.post(vec3(x, FLOOR, z), vec3(0.06, 0.7, 0.06), COUNTER);
    }
    let paint = |colour: [u8; 3], shine: u8| Paint::new(look::PAINT, colour).aged(0.3).with([shine, 0, 0]);
    kit.at(vec3(-28.45, top, 92.5), 0.1).block(vec3(-0.14, 0.0, -0.18), vec3(0.14, 0.11, 0.18), paint([60, 92, 78], 90));
    for (z, turn, high, colour) in [(93.1, 0.2, 0.05, [224, 188, 186]), (93.42, -0.1, 0.03, [226, 222, 206]), (93.5, 0.25, 0.045, [186, 204, 212])] {
        kit.at(vec3(-28.4, top, z), turn).block(vec3(-0.06, 0.0, -0.10), vec3(0.06, high, 0.10), paint(colour, 10));
    }
    kit.lathe(vec3(-28.35, top, 93.9), &[(0.032, 0.0), (0.036, 0.10), (0.030, 0.10), (0.029, 0.085), (0.0, 0.085)], 10, paint([54, 36, 24], 160));
    kit.lathe(vec3(-28.5, top, 93.75), &[(0.022, 0.0), (0.022, 0.02), (0.010, 0.03), (0.014, 0.07), (0.0, 0.08)], 8, paint([120, 44, 38], 90));
    // What is needed while somebody stands there lies on the board of the window itself.
    let board = HATCH[0] - 0.005;
    kit.at(vec3(WALL - THICK - 0.14, board, WINDOWS[0] - 0.42), 0.3).block(vec3(-0.05, 0.0, -0.09), vec3(0.05, 0.035, 0.09), paint([224, 188, 186], 10));
    kit.lathe(vec3(WALL - THICK - 0.12, board, WINDOWS[0] + 0.45), &[(0.030, 0.0), (0.034, 0.09), (0.028, 0.09), (0.0, 0.02)], 10, paint([48, 84, 128], 120));
}

/// The wall towards those who wait, with the windows, the sign above them and the times of the boats.
fn window_wall(kit: &mut Kit<'_>) {
    let [_, z0, _, z1] = AREA;
    let shade = Shade { ground: Some(FLOOR), eaves: Some(EAVES + 0.4) };
    let (south, north) = (z0 + 0.12, z1 - 0.12);
    let hatches = |from: f32, way: f32| WINDOWS.map(|z| Opening::new((z - from) * way, WIDE, HATCH[0] - FLOOR, HATCH[1] - HATCH[0], Fill::Through));
    let front = Wall { from: vec2(WALL, south), to: vec2(WALL, north), low: FLOOR, high: EAVES - 0.05, paint: WHITE, shade, thick: THICK };
    kit.wall(&front, &hatches(south, 1.0));
    if kit.sees(0.2) {
        let mut both = hatches(north, -1.0);
        both.reverse();
        let back = Wall { from: vec2(WALL - THICK, north), to: vec2(WALL - THICK, south), paint: Paint::new(look::PLASTER, [176, 190, 186]).aged(0.5), high: FLOOR + 2.9, thick: 0.0, ..front };
        kit.wall(&back, &both);
    }
    if !kit.sees(0.5) {
        return;
    }
    for z in WINDOWS {
        // The board on which money and tickets change hands, and the box the shutter rolls into.
        let half = 0.5 * WIDE;
        kit.block_shaded(vec3(WALL - THICK - 0.28, HATCH[0] - 0.05, z - half - 0.08), vec3(WALL + 0.30, HATCH[0] - 0.005, z + half + 0.08), COUNTER, [0.7, 0.9], true);
        kit.block_shaded(vec3(WALL, HATCH[1], z - half - 0.10), vec3(WALL + 0.24, HATCH[1] + 0.27, z + half + 0.10), CURTAIN, [0.6, 0.85], true);
        for side in [-1.0, 1.0] {
            let rail = vec3(WALL + 0.05, 0.0, z + side * (half + 0.035));
            kit.little().beam(rail + Vec3::Y * HATCH[0], rail + Vec3::Y * HATCH[1], 0.07, 0.07, GREY_STEEL);
        }
    }
    curtain(kit, WINDOWS[1], 0.0);
    let mut sign = kit.at(vec3(WALL + 0.02, 0.0, 92.2), -std::f32::consts::FRAC_PI_2);
    sign.block_shaded(vec3(-1.6, FLOOR + 2.62, -0.05), vec3(1.6, FLOOR + 3.12, 0.0), BLUE_STEEL, [0.7, 0.8], true);
    sign.raised("LOKET", vec3(0.0, FLOOR + 2.70, -0.05), 0.34, 0.03, WHITE_STEEL);
    // Whatever else hangs there: z along the wall, and the height above the floor.
    let mut on_the_wall = |z: f32, high: f32, draw: &dyn Fn(&mut Kit<'_>)| {
        draw(&mut kit.at(vec3(WALL, FLOOR + high, z), -std::f32::consts::FRAC_PI_2));
    };
    on_the_wall(91.42, 1.60, &signs::opens);
    on_the_wall(96.9, 1.08, &signs::times);
    on_the_wall(88.35, 2.62, &signs::clock);
    on_the_wall(87.95, 1.62, &signs::poster);
    on_the_wall(88.95, 1.62, &|kit| signs::rule(kit, Rule::NoSmoking));
    on_the_wall(92.86, 1.60, &|kit| signs::rule(kit, Rule::LifeJacket));
    let [_, z0, x1, z1] = AREA;
    signs::name(&mut kit.at(vec3(x1 - 0.14, EAVES - 0.75, 0.5 * (z0 + z1)), -std::f32::consts::FRAC_PI_2), "RUANG TUNGGU", [2.6, 0.42]);
}

/// The shutter of a window, of narrow slats that hang from the box above it.
fn curtain(kit: &mut Kit<'_>, z: f32, open: f32) {
    const SLAT: f32 = 0.074;
    let half = 0.5 * WIDE;
    let [sill, top] = HATCH;
    let foot = sill + (top + 0.05 - sill) * open.clamp(0.0, 1.0);
    if !kit.near() {
        kit.upright(vec2(WALL + 0.05, z - half), vec2(WALL + 0.05, z + half), foot, top, [0.7, 0.6], CURTAIN);
        return;
    }
    // Each slat bulges a little, and so catches the light along its upper half.
    let mut low = foot + 0.05;
    while low < top {
        let high = (low + SLAT).min(top);
        let (edge, bulge) = (WALL + 0.045, WALL + 0.058);
        let middle = 0.5 * (low + high);
        for (a, b, x, y) in [(low, middle, edge, bulge), (middle, high, bulge, edge)] {
            let places = [vec3(x, a, z - half), vec3(x, a, z + half), vec3(y, b, z + half), vec3(y, b, z - half)];
            kit.face(places, Vec3::X, 0.75, CURTAIN);
        }
        low = high;
    }
    kit.upright(vec2(WALL + 0.02, z + half), vec2(WALL + 0.02, z - half), foot, top, [0.3, 0.3], CURTAIN);
    // Its lower edge, with a handle and an eye for the padlock.
    if foot < top {
        kit.block_shaded(vec3(WALL + 0.02, foot, z - half), vec3(WALL + 0.075, foot + 0.055, z + half), GREY_STEEL, [0.7, 0.9], true);
        let grip = vec3(WALL + 0.075, foot + 0.03, z);
        kit.little().tube(&[grip - Vec3::Z * 0.09, grip + vec3(0.045, 0.0, -0.07), grip + vec3(0.045, 0.0, 0.07), grip + Vec3::Z * 0.09], &[0.008], 6, GREY_STEEL);
    }
}

/// The shutter of the window that opens at six, to be drawn as a thing that moves: from 0 for shut to
/// 1 for open. The hall itself is built without it.
pub fn shutter(mesh: &mut Mesh, lot: &Lot, open: f32) {
    let mut kit = Kit::new(mesh, Detail::Near, vec3(lot.front.x, lot.level, lot.front.y), lot.into);
    curtain(&mut kit, WINDOWS[0], open);
}

/// Tubes of light below the beams.
fn lamps(kit: &mut Kit<'_>) {
    let mut kit = kit.little();
    for (x, z) in [(WALL + 1.6, 92.2), (-16.5, 90.0), (-16.5, 96.0)] {
        let high = EAVES - 0.12;
        kit.lamp(vec3(x, high - 0.2, z), Lamp::WARM * 4.0, 8.0);
        if !kit.sees(0.6) {
            continue;
        }
        kit.block_shaded(vec3(x - 0.06, high, z - 0.62), vec3(x + 0.06, high + 0.05, z + 0.62), WHITE_STEEL, [0.5, 0.6], false);
        kit.tube(&[vec3(x, high - 0.03, z - 0.58), vec3(x, high - 0.03, z + 0.58)], &[0.018], 8, BULB);
    }
}

/// A fan with three blades that hangs from the ceiling.
fn fan(kit: &mut Kit<'_>) {
    let mut kit = kit.little();
    let dark = Paint::new(look::PAINT, [84, 78, 66]).aged(0.5).with([110, 0, 0]);
    kit.tube(&[vec3(0.0, 0.25, 0.0), vec3(0.0, -0.32, 0.0)], &[0.014], 6, dark);
    kit.lathe(vec3(0.0, -0.5, 0.0), &[(0.0, 0.0), (0.09, 0.02), (0.13, 0.09), (0.10, 0.16), (0.03, 0.2)], 14, dark);
    for blade in 0..3 {
        let mut kit = kit.at(vec3(0.0, -0.41, 0.0), blade as f32 * std::f32::consts::TAU / 3.0 + 0.4);
        let places = [vec3(-0.05, 0.012, 0.12), vec3(0.05, -0.012, 0.12), vec3(0.08, -0.016, 0.72), vec3(-0.08, 0.016, 0.72)];
        kit.face(places, Vec3::Y, 0.4, dark);
        kit.face(places, Vec3::NEG_Y, 0.4, dark);
    }
}
