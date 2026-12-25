//! What one sees of the harbour from the street: the gate with its name, the guard's hut, and the
//! level ground behind it, where riders wait for somebody to take home.

use std::f32::consts::{FRAC_PI_2, PI};

use glam::{Vec2, Vec3, vec2, vec3};
use studio_core::Lamp;
use studio_core::harbour::{BED, EAST, FORECOURT, KERB, RAMP, TOP, UPPER, WEST};

use super::traces::wear;
use super::{BLUE, BLUE_STEEL, BULB, CONCRETE, GREY_STEEL, TAR, TILED, TIMBER, WHITE, WHITE_STEEL, letters, signs};
use crate::carving::Masonry;
use crate::dice::Dice;
use crate::mesh::{Kit, Paint, look};
use crate::parts::{Fill, Opening, Shade};
use crate::props::Prop;
use crate::roof::{Roof, Under};

const PAVING: Paint = Paint::new(look::PAVERS, [150, 142, 130]).aged(0.55);

/// How high the street lies in front of it, which rises a little to the east.
fn street(x: f32) -> f32 {
    TOP + 0.0078 * x
}

/// Where one drives in from the street: concrete that somebody poured over its kerb and its pavement.
pub(super) fn crossing(kit: &mut Kit<'_>) {
    const ENDS: [f32; 2] = [-3.3, 7.3];
    // How far behind the edge of the asphalt, and how high above it.
    const ROWS: [(f32, f32); 5] = [(-0.60, -0.012), (-0.03, 0.212), (0.10, 0.232), (0.32, 0.180), (1.80, 0.215)];
    let asphalt = |x: f32| TOP - 0.036 + 0.0056 * x;
    let at = |x: f32, row: usize| match ROWS.get(row) {
        Some(&(behind, above)) => vec3(x, asphalt(x) + above, -1.967 - 0.0236 * x + behind),
        None => vec3(x, TOP, 1.2),
    };
    for row in 0..ROWS.len() {
        for (slab, shade) in [0.97, 1.05, 0.93].into_iter().enumerate() {
            let [a, b] = [slab, slab + 1].map(|it| ENDS[0] + (ENDS[1] - ENDS[0]) * it as f32 / 3.0);
            kit.face([at(a, row), at(b, row), at(b, row + 1), at(a, row + 1)], Vec3::Y, 0.95, CONCRETE.shaded(shade));
        }
        // Its sides run out onto the pavement, as concrete does that nobody has boarded in.
        for (x, side) in [(ENDS[0], -1.0), (ENDS[1], 1.0)] {
            let (from, to) = (at(x, row), at(x, row + 1));
            let below = |it: Vec3| vec3(x + 0.45 * side, asphalt(x) - 0.06, it.z);
            kit.face([below(from), below(to), to, from], vec3(side, 1.0, 0.0), 0.85, CONCRETE);
        }
    }
}

/// The gate at the road: the two halves of a split gate, and a board with the name before them.
pub(super) fn gate(kit: &mut Kit<'_>) {
    let middle = 0.5 * (RAMP[0] + RAMP[2]);
    let stone = Paint::new(look::PARAS, crate::style::PARAS[1]).aged(0.6);
    let brick = Paint::new(look::BRICK, crate::style::BRICKS[2]).aged(0.5);
    let masonry = Masonry { body: brick, trim: stone, foot: stone.shaded(0.85) };
    kit.at(vec3(middle, TOP, 4.6), 0.0).split_gate(11.6, 6.6, &masonry);
    kit.way_in(RAMP[0], RAMP[2]);
    // The board stands in front of it, so that whoever comes along the street can read it.
    name_board(&mut kit.at(vec3(middle, TOP, 2.3), 0.0));
    guard_post(&mut kit.at(vec3(RAMP[2] + 2.6, TOP, 8.4), 0.0));
    kit.lamp(vec3(RAMP[2] + 1.0, TOP + 2.35, 7.3), Lamp::WARM * 2.5, 6.0);
    barrier(&mut kit.at(vec3(RAMP[2] + 0.75, TOP, 7.0), 0.0));
}

/// The name of the harbour on a board between two columns, over the heads of the trucks.
fn name_board(kit: &mut Kit<'_>) {
    const REACH: f32 = 5.0;
    let (low, high) = (4.75, 5.95);
    for side in [-1.0, 1.0] {
        let x = side * REACH;
        kit.post(vec3(x, -0.4, 0.0), vec3(0.62, 1.6, 0.62), BLUE);
        kit.post(vec3(x, 1.2, 0.0), vec3(0.5, high - 1.0, 0.5), WHITE);
        kit.post(vec3(x, high + 0.2, 0.0), vec3(0.66, 0.16, 0.66), BLUE);
        kit.post(vec3(x, high + 0.36, 0.0), vec3(0.44, 0.22, 0.44), WHITE);
    }
    letters::board(kit, [-REACH + 0.25, low, REACH - 0.25, high]);
    signs::farewell(&mut kit.at(vec3(0.0, 0.5 * (low + high), 0.095), PI));
    if kit.sees(0.2) {
        // A bent pipe above it, and braces that hold it.
        let arch = |x: f32| high + 0.12 + 0.55 * (1.0 - (x / REACH).powi(2));
        let count = if kit.near() { 14 } else { 6 };
        let line: Vec<Vec3> = (0..=count).map(|it| -REACH + 2.0 * REACH * it as f32 / count as f32).map(|x| vec3(x, arch(x), 0.0)).collect();
        let sides = kit.sides(8);
        kit.tube(&line, &[0.05], sides, BLUE_STEEL);
        for step in 1..8 {
            let x = -REACH + REACH * 0.25 * step as f32;
            kit.little().beam(vec3(x, high, 0.0), vec3(x, arch(x), 0.0), 0.04, 0.04, BLUE_STEEL);
        }
    }
    // Three lamps on bent arms shine onto it, so that it can be read from the street at night.
    for x in [-3.2, 0.0, 3.2] {
        let head = vec3(x, high + 0.42, -1.0);
        kit.shine(head - Vec3::Y * 0.12, Lamp::WARM * 8.0, 8.0, vec3(0.0, -0.75, 0.66), 1.25);
        if kit.sees(0.2) {
            let mut kit = kit.little();
            kit.tube(&[vec3(x, high + 0.05, -0.05), vec3(x, high + 0.5, -0.45), head], &[0.02], 6, GREY_STEEL);
            kit.lathe(head - Vec3::Y * 0.14, &[(0.16, 0.0), (0.10, 0.10), (0.03, 0.16), (0.0, 0.17)], 10, BLUE_STEEL);
            kit.lathe(head - Vec3::Y * 0.17, &[(0.0, 0.0), (0.06, 0.02), (0.07, 0.07)], 8, BULB);
        }
    }
}

/// A hut for the one who opens the barrier.
fn guard_post(kit: &mut Kit<'_>) {
    let half = vec2(1.15, 1.2);
    let tall = 2.55;
    let shade = Shade { ground: Some(0.0), eaves: Some(tall) };
    let window = |middle: f32| [Opening::new(middle, 1.3, 1.0, 1.05, Fill::Window { frame: BLUE_STEEL, panes: [2, 1] })];
    let door = [Opening::new(1.6, 0.8, 0.0, 2.05, Fill::Door(Paint::new(look::PAINT, [40, 92, 142])))];
    let area = [-half.x, -half.y, half.x, half.y];
    kit.block(vec3(-half.x - 0.12, -0.5, -half.y - 0.12), vec3(half.x + 0.12, 0.12, half.y + 0.12), CONCRETE);
    kit.walls(area, [0.0, tall], WHITE, shade, [&window(1.15), &[], &door, &window(1.2)]);
    kit.blue_foot(area, [0.0, 0.95], [None, None, Some([1.2, 2.0]), None]);
    kit.hip(&Roof {
        middle: Vec2::ZERO,
        half: half + 0.5,
        eaves: tall,
        rise: 1.0,
        cover: TILED,
        thick: 0.05,
        under: Under::Soffit(half, WHITE),
        board: Paint::new(look::WOOD, [52, 92, 128]),
        ridge: TILED.shaded(0.85),
        crown: None,
    });
    kit.hook(vec3(half.x, tall + 0.2, -half.y));
    signs::name(&mut kit.at(vec3(0.0, 2.12, -half.y), 0.0), "POS JAGA", [1.3, 0.3]);
    signs::name(&mut kit.at(vec3(-half.x, 1.25, -0.72), FRAC_PI_2), "TAMU HARAP LAPOR", [0.8, 0.2]);
}

/// A boom in red and white that stays open.
fn barrier(kit: &mut Kit<'_>) {
    if !kit.sees(0.5) {
        return;
    }
    let red = Paint::new(look::PAINT, [176, 40, 36]).aged(0.4).with([70, 0, 0]);
    kit.post(vec3(0.0, -0.1, 0.0), vec3(0.34, 1.15, 0.34), Paint::new(look::PAINT, [198, 150, 40]).aged(0.5).with([60, 0, 0]));
    let way = vec3(-0.17, 0.985, 0.0);
    for part in 0..8 {
        let from = vec3(0.0, 0.92, -0.24) + way * 0.62 * part as f32;
        kit.beam(from, from + way * 0.62, 0.05, 0.10, if part % 2 == 0 { red } else { WHITE_STEEL });
    }
    kit.post(vec3(0.12, 0.42, -0.24), vec3(0.2, 0.4, 0.16), GREY_STEEL);
}

/// The level ground behind the gate, with a view over the harbour from both sides of the drive.
pub(super) fn forecourt(kit: &mut Kit<'_>) {
    let sides = [(WEST - BED, RAMP[0] - KERB, FORECOURT[0]), (RAMP[2] + KERB, EAST + BED, FORECOURT[1])];
    for (from, to, end) in sides {
        // The pavement of the street runs over into it.
        let places = [vec3(from, street(from), -0.4), vec3(to, street(to), -0.4), vec3(to, TOP, 3.0), vec3(from, TOP, 3.0)];
        kit.face(places, Vec3::Y, 0.95, PAVING);
        kit.level([from, 3.0, to, end], TOP, 0.95, PAVING);
        // Stairs go down along the wall in the west.
        let open = if from < 0.0 { WEST + 2.4 } else { from + 0.3 };
        kit.guard(vec3(open, TOP, end - 0.25), vec3(to - 0.2, TOP, end - 0.25));
        // A low wall along the street, open beside the gate for whoever comes on foot.
        let (a, b) = if from < 0.0 { (from, to - 6.2) } else { (from + 7.0, to) };
        low_wall(kit, vec2(a, 0.35), vec2(b, 0.35));
    }
    kit.revetment(vec2(RAMP[0] - KERB, FORECOURT[0]), vec2(WEST, FORECOURT[0]), [UPPER - 0.4; 2], [TOP; 2]);
    kit.revetment(vec2(EAST + BED, FORECOURT[1]), vec2(RAMP[2] + KERB, FORECOURT[1]), [TOP - 1.2; 2], [TOP; 2]);
    for (x, z, turn) in [(-14.6, 1.2, PI), (16.5, 1.2, PI), (-20.0, 20.8, 0.0), (22.0, 15.8, 0.0)] {
        kit.street_lamp(vec3(x, TOP, z), turn);
    }
    let mut dice = Dice::new(83);
    for (asset, x, z, scale) in [
        ("round_tree", -18.0, 8.5, 0.8),
        ("frangipani", -29.0, 5.0, 1.0),
        ("round_tree", 21.0, 7.5, 0.85),
        ("coconut_palm", 30.0, 13.0, 0.9),
        ("coconut_palm", -33.5, 15.0, 1.0),
        ("frangipani", 28.5, 4.0, 0.9),
    ] {
        kit.plant(asset, vec3(x, TOP - 0.05, z), scale, dice.seed());
    }
    riders_stand(&mut kit.at(vec3(-15.5, TOP, 14.8), 0.0));
    for (x, z, turn) in [(-17.4, 12.0, 3.2), (-16.5, 11.9, 3.05), (-15.6, 12.1, 3.3), (-14.6, 12.0, 3.12), (-13.6, 12.2, 3.35)] {
        kit.at(vec3(x, TOP, z), turn).bay(Vec3::ZERO);
    }
    prices(kit);
    trodden(kit, &mut dice);
}

/// What has become of its paving.
fn trodden(kit: &mut Kit<'_>, dice: &mut Dice) {
    wear(
        kit,
        TOP,
        &[
            [-35.0, 0.62, -9.4, 0.62],
            [15.8, 0.62, 33.4, 0.62],
            [-30.0, 21.55, -3.4, 21.55],
            [9.0, 16.55, 33.4, 16.55],
            [-17.0, 16.1, -14.0, 16.1],
        ],
        &[],
        dice,
    );
    for (x, z, wide, deep, tar) in [(-10.4, 9.2, 3.4, 2.2, false), (-25.0, 15.6, 2.4, 3.2, true), (17.6, 11.4, 3.0, 2.0, false), (-30.6, 9.8, 2.0, 2.0, false)] {
        kit.patch(vec3(x, TOP, z), vec2(wide, deep), if tar { TAR } else { CONCRETE.shaded(0.92) }, dice);
    }
    for (x, z, wide, deep, shade) in [(-15.4, 11.6, 4.6, 1.5, 0.74), (-22.6, 6.0, 1.6, 1.2, 0.82), (13.6, 12.6, 2.2, 1.6, 0.8), (24.8, 9.8, 1.4, 1.9, 0.84)] {
        kit.stain(vec3(x, TOP, z), vec2(wide, deep), (PAVING, shade), dice);
    }
    for (x, z, wide, deep) in [(-7.8, 13.4, 2.0, 1.2), (12.4, 14.0, 1.6, 1.0), (-28.4, 18.2, 1.3, 1.8)] {
        kit.puddle(vec3(x, TOP, z), vec2(wide, deep), dice);
    }
}

/// Where riders wait in the shade for somebody to take home: a floor of bamboo to sit and sleep on,
/// below a roof of iron sheets.
fn riders_stand(kit: &mut Kit<'_>) {
    let half = vec2(1.6, 1.05);
    let (front, back) = (-half.y - 0.45, half.y + 0.25);
    let roof = |z: f32| 2.62 - 0.42 * (z - front) / (back - front);
    kit.firm_box(vec3(-half.x + 0.1, 0.0, -0.1), vec3(half.x - 0.1, 0.45, half.y - 0.05), true);
    kit.lamp(vec3(0.0, 2.1, 0.0), Lamp::WARM * 2.5, 5.0);
    let iron = Paint::new(look::IRON, [122, 126, 118]).aged(0.8);
    let out = half.x + 0.3;
    let sheet = [vec3(-out, roof(front), front), vec3(out, roof(front), front), vec3(out, roof(back), back), vec3(-out, roof(back), back)];
    kit.face(sheet, Vec3::Y, 1.0, iron);
    kit.face(sheet.map(|it| it - Vec3::Y * 0.02), Vec3::NEG_Y, 0.4, iron.shaded(0.7));
    if !kit.sees(0.5) {
        return;
    }
    let sides = kit.sides(7);
    for x in [-half.x, half.x] {
        for z in [-half.y, half.y] {
            kit.tube(&[vec3(x, -0.1, z), vec3(x, roof(z) - 0.05, z)], &[0.055], sides, TIMBER);
        }
        kit.beam(vec3(x, roof(front) - 0.07, front + 0.06), vec3(x, roof(back) - 0.07, back - 0.06), 0.06, 0.09, TIMBER);
    }
    let bamboo = Paint::new(look::BAMBOO, [170, 148, 98]).aged(0.5);
    for z in [-half.y, half.y] {
        kit.beam(vec3(-out, roof(z) - 0.12, z), vec3(out, roof(z) - 0.12, z), 0.07, 0.07, TIMBER);
    }
    for z in [-0.1, half.y - 0.1] {
        kit.beam(vec3(-half.x, 0.37, z), vec3(half.x, 0.37, z), 0.08, 0.08, TIMBER);
    }
    for pole in 0..12 {
        let z = -0.12 + 0.098 * pole as f32;
        kit.little().tube(&[vec3(-half.x + 0.02, 0.425, z), vec3(half.x - 0.02, 0.425, z)], &[0.045], 6, bamboo.shaded(0.9 + 0.05 * (pole % 4) as f32));
    }
    // Split bamboo behind their backs.
    for row in 0..6 {
        let y = 0.62 + 0.115 * row as f32;
        kit.little().beam(vec3(-half.x, y, half.y - 0.04), vec3(half.x, y, half.y - 0.04), 0.015, 0.07, bamboo);
    }
    signs::name(&mut kit.at(vec3(0.0, roof(front) - 0.46, front + 0.05), 0.0), "PANGKALAN OJEK", [2.5, 0.32]);
    kit.extra(Prop::Helmet, vec3(1.15, 0.47, 0.55), 2.4);
    if kit.near() {
        pastime(&mut kit.little());
    }
}

/// What lies on that floor: a board for chess, coffee, and a bulb above it.
fn pastime(kit: &mut Kit<'_>) {
    let paint = |colour: [u8; 3], shine: u8| Paint::new(look::PAINT, colour).aged(0.3).with([shine, 0, 0]);
    let mut board = kit.at(vec3(-0.45, 0.47, 0.42), 0.18);
    board.block(vec3(-0.2, 0.0, -0.2), vec3(0.2, 0.02, 0.2), paint([106, 74, 46], 60));
    for field in 0..32 {
        let (row, column) = (field / 4, 2 * (field % 4) + (field / 4) % 2);
        let (x, z) = (-0.176 + 0.044 * column as f32, -0.176 + 0.044 * row as f32);
        board.level([x, z, x + 0.044, z + 0.044], 0.0208, 0.95, paint([206, 186, 144], 60));
        // A game that nobody has finished.
        if field % 5 == 1 || field < 3 {
            let colour = if row < 4 { [40, 34, 30] } else { [214, 198, 160] };
            board.lathe(vec3(x + 0.022, 0.0208, z + 0.022), &[(0.013, 0.0), (0.012, 0.006), (0.005, 0.02), (0.009, 0.034), (0.0, 0.044)], 7, paint(colour, 90));
        }
    }
    for (x, z) in [(-0.05, 0.30), (-0.86, 0.52)] {
        kit.lathe(vec3(x, 0.47, z), &[(0.030, 0.0), (0.034, 0.09), (0.029, 0.09), (0.028, 0.06), (0.0, 0.06)], 9, paint([58, 38, 26], 160));
    }
    kit.tube(&[vec3(0.0, 2.42, 0.0), vec3(0.0, 2.22, 0.0)], &[0.006], 4, paint([40, 40, 40], 60));
    kit.lathe(vec3(0.0, 2.12, 0.0), &[(0.0, 0.0), (0.03, 0.02), (0.03, 0.06), (0.012, 0.10)], 8, BULB);
}

/// On the left of whoever drives in: what that costs.
fn prices(kit: &mut Kit<'_>) {
    let foot = vec3(-5.4, TOP, 9.4);
    kit.firm_box(foot - vec3(0.8, 0.0, 0.08), foot + vec3(0.8, 2.0, 0.08), true);
    if !kit.sees(0.5) {
        return;
    }
    for x in [-0.55, 0.55] {
        kit.post(foot + vec3(x, 0.0, 0.05), vec3(0.08, 2.2, 0.08), GREY_STEEL);
    }
    signs::charges(&mut kit.at(foot + Vec3::Y * 1.05, 0.0));
}

/// A knee-high wall in white and blue.
fn low_wall(kit: &mut Kit<'_>, from: Vec2, to: Vec2) {
    let (a, b) = (from.min(to) - vec2(0.0, 0.11), from.max(to) + vec2(0.0, 0.11));
    let base = street(a.x).min(street(b.x)) - 0.4;
    kit.block(vec3(a.x, base, a.y), vec3(b.x, TOP + 0.62, b.y), WHITE);
    kit.block_shaded(vec3(a.x - 0.05, TOP + 0.62, a.y - 0.05), vec3(b.x + 0.05, TOP + 0.74, b.y + 0.05), BLUE, [0.9, 1.0], true);
    if kit.sees(0.5) {
        let count = ((b.x - a.x) / 3.0).round().max(1.0) as usize;
        for one in 0..=count {
            let x = a.x + (b.x - a.x) * one as f32 / count as f32;
            kit.post(vec3(x, base, 0.5 * (a.y + b.y)), vec3(0.36, TOP + 0.86 - base, 0.36), WHITE);
            kit.post(vec3(x, TOP + 0.86, 0.5 * (a.y + b.y)), vec3(0.44, 0.09, 0.44), BLUE);
        }
    }
}
