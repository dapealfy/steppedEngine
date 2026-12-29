//! The hall: a level floor, a low stage with a torn screen, and the seats, which somebody has
//! pushed to the walls. One lets current into it at a box beside the stage.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use glam::{Vec2, Vec3, vec2, vec3};

use super::{ARCHES, BACK_DOOR, BETWEEN, BLACK, BRASS, CONCRETE, CORAL, CREAM, DARK, FLOOR, HALL_DAY, HALL_TOP, IRON, REAR, ROOM, STAGE, STAGE_HIGH, THICK, VELVET, VENT, VENTS, WHITE, WOOD, hooks};
use crate::Prop;
use crate::dice::Dice;
use crate::lettering::Hand;
use crate::masks::disc;
use crate::mesh::{Kit, Paint, look};

pub(super) const LOW: Paint = Paint::new(look::WOOD, [112, 60, 44]).aged(0.5);
pub(super) const EDGE: f32 = 1.62;
pub(super) const HIGH: Paint = Paint::new(look::PLASTER, [182, 168, 130]).aged(0.24);
const BOARDS: Paint = Paint::new(look::PLASTER, [168, 162, 144]).aged(0.28);
const CEMENT: Paint = Paint::new(look::CONCRETE, [138, 130, 120]).aged(0.6);
/// Where boards of the ceiling have come down.
const GONE: [f32; 4] = [2.44, 24.4, 4.88, 26.84];
/// The middles of the pillars along both walls, how wide they are and how far they stand out.
const PILLARS: [f32; 4] = [14.0, 20.4, 26.9, 33.3];
const PILLAR: [f32; 2] = [0.56, 0.16];
/// The front of the frame around the stage, how deep it is, and its lower edge above it.
const FRAME: [f32; 3] = [33.36, 0.32, 6.55];
/// Where the current comes in: the middle of its box on the right wall.
pub(super) const FUSES: Vec3 = vec3(ROOM, 1.72, 35.6);
/// Rows of seats that are screwed together: the middle of each, which way it looks, and how
/// many seats it has.
const ROWS: [(Vec2, f32, usize); 13] = [
    (vec2(-8.86, 16.30), FRAC_PI_2, 5),
    (vec2(-8.88, 19.02), FRAC_PI_2 + 0.02, 4),
    (vec2(-8.84, 22.30), FRAC_PI_2 - 0.02, 6),
    (vec2(-8.86, 25.60), FRAC_PI_2, 5),
    (vec2(-8.12, 22.05), FRAC_PI_2 + 0.05, 5),
    (vec2(-8.70, 30.40), FRAC_PI_2 + 0.12, 5),
    (vec2(8.86, 16.20), -FRAC_PI_2, 5),
    (vec2(8.88, 19.25), -FRAC_PI_2 - 0.02, 5),
    (vec2(8.86, 22.90), -FRAC_PI_2, 6),
    (vec2(8.12, 19.00), -FRAC_PI_2 + 0.07, 5),
    (vec2(8.72, 28.90), -FRAC_PI_2 - 0.10, 5),
    (vec2(-1.70, 12.56), 0.0, 5),
    (vec2(1.55, 12.60), 0.03, 4),
];
/// How far it is from one seat to the next, and how deep a row is.
const SEAT: [f32; 2] = [0.55, 0.52];

pub(super) fn hall(kit: &mut Kit<'_>) {
    let [gone_left, gone_near, gone_right, gone_far] = GONE;
    let end = REAR - THICK;
    kit.lit_level([-ROOM, BETWEEN, ROOM, end], FLOOR, false, HALL_DAY, CEMENT);
    for rect in [[-ROOM, BETWEEN, ROOM, gone_near], [-ROOM, gone_far, ROOM, end], [-ROOM, gone_near, gone_left, gone_far], [gone_right, gone_near, ROOM, gone_far]] {
        kit.lit_level(rect, HALL_TOP, true, HALL_DAY, BOARDS);
    }
    pillars(kit);
    stage(kit);
    seats(kit);
    if !kit.sees(0.2) {
        return;
    }
    hole(kit);
    screen(kit);
    windows(kit);
    let mut kit = kit.little();
    fuses(&mut kit);
    ports(&mut kit);
    small(&mut kit);
}

/// Pillars along the walls with beams between them, and the frame around the stage.
fn pillars(kit: &mut Kit<'_>) {
    let [wide, out] = PILLAR;
    for z in PILLARS {
        let light = [0.26, 0.30];
        for side in [-1.0, 1.0] {
            let (wall, face) = (side * ROOM, side * (ROOM - out));
            kit.block_shaded(vec3(wall.min(face), FLOOR, z - 0.5 * wide), vec3(wall.max(face), HALL_TOP, z + 0.5 * wide), CORAL.shaded(0.75).aged(0.28), light, false);
            if kit.sees(0.2) {
                shell(&mut kit.at(vec3(face, 3.05, z), side * FRAC_PI_2));
            }
        }
        // Beams and the frame of the stage end above the ceiling, each at a height of its own, where nobody sees their tops.
        kit.block_shaded(vec3(-ROOM, HALL_TOP - 0.36, z - 0.17), vec3(ROOM, HALL_TOP + 0.02, z + 0.17), HIGH.shaded(0.8), [0.26, 0.26], true);
    }
    let [near, deep, head] = FRAME;
    let [left, _, right, _] = STAGE;
    let gold = CREAM.shaded(0.85).aged(0.28);
    for (from, to) in [(left - 0.62, left - 0.04), (right + 0.02, right + 0.60)] {
        kit.block_shaded(vec3(from, FLOOR, near - 0.10), vec3(to, HALL_TOP + 0.01, near + deep - 0.12), gold, [0.27, 0.29], false);
        if kit.near() {
            for groove in 1..4 {
                let x = from + (to - from) * groove as f32 / 4.0;
                kit.little().block_shaded(vec3(x - 0.02, 1.2, near - 0.125), vec3(x + 0.02, head + 0.6, near - 0.10), CORAL, [0.27, 0.29], true);
            }
        }
    }
    kit.block_shaded(vec3(left - 0.62, head, near - 0.02), vec3(right + 0.60, HALL_TOP + 0.01, near + deep), gold, [0.27, 0.27], true);
    if kit.sees(0.2) {
        for y in [head + 0.10, head + 0.26, head + 0.42] {
            kit.little().block_shaded(vec3(left - 0.62, y, near - 0.05), vec3(right + 0.60, y + 0.07, near - 0.02), CORAL, [0.28; 2], true);
        }
    }
}

/// A lamp of glass like half a shell, which is dark. It hangs at the origin and looks to -z.
fn shell(kit: &mut Kit<'_>) {
    let mut kit = kit.little();
    let milk = Paint::new(look::PAINT, [166, 156, 130]).with([130, 0, 0]).aged(0.7);
    let at = |u: f32, v: f32| {
        let turn = PI * u;
        let radius = 0.27 * v;
        vec3(-radius * turn.cos(), 1.25 * radius * turn.sin(), -0.02 - 0.13 * (v * FRAC_PI_2).sin())
    };
    let fine = if kit.near() { [14, 4] } else { [6, 1] };
    kit.surface(fine, vec2(0.6, 0.3), &at, &|_| Vec3::NEG_Z, 0.13, milk);
    kit.block_shaded(vec3(-0.05, -0.10, -0.06), vec3(0.05, 0.03, 0.0), BRASS, [0.12; 2], true);
}

/// The stage of planks, and two steps up to it on its right.
fn stage(kit: &mut Kit<'_>) {
    let [x0, z0, x1, z1] = STAGE;
    let top = FLOOR + STAGE_HIGH;
    let planks = WOOD.shaded(1.1).aged(0.6);
    for [from, to] in [[x0, 0.5 * (x0 + x1)], [0.5 * (x0 + x1), x1]] {
        kit.block_shaded(vec3(from, FLOOR, z0), vec3(to, top - 0.04, z1), LOW.shaded(0.8), [0.24, 0.27], false);
    }
    kit.lit_level([x0 - 0.02, z0 - 0.05, x1 + 0.03, z1], top, false, HALL_DAY, planks);
    kit.upright(vec2(x0 - 0.02, z0 - 0.05), vec2(x1 + 0.03, z0 - 0.05), top - 0.05, top, [0.27; 2], planks.shaded(1.1));
    let rise = STAGE_HIGH / 3.0;
    for step in 0..2 {
        let from = x1 + 0.34 * step as f32;
        kit.block_shaded(vec3(from, FLOOR, 34.6), vec3(from + 0.34, top - rise * (step + 1) as f32, 35.9), planks.shaded(0.9 - 0.05 * step as f32), [0.25, 0.28], false);
    }
}

/// The seats, and what stops whoever runs into them.
fn seats(kit: &mut Kit<'_>) {
    let [apart, deep] = SEAT;
    let mut dice = Dice::new(47);
    for (middle, turn, count) in ROWS {
        let mut kit = kit.at(vec3(middle.x, FLOOR, middle.y), turn);
        let half = 0.5 * apart * count as f32;
        kit.solid(vec3(-half, 0.0, -0.5 * deep), vec3(half, 0.92, 0.5 * deep), true);
        for seat in 0..count {
            let (at, torn) = (vec3(-half + apart * (seat as f32 + 0.5), 0.0, 0.0), dice.unit());
            kit.prop_shaded(Prop::CinemaSeat, at, 0.0, dice.range(0.20, 0.26));
            if kit.near() && torn < 0.45 {
                split(&mut kit, at, torn < 0.25, &mut dice);
            }
        }
    }
}

/// Where the cover of a seat has split, on its back or on its cushion, one sees the foam.
fn split(kit: &mut Kit<'_>, seat: Vec3, back: bool, dice: &mut Dice) {
    // Both lean: their lower edge, how far they go back on every metre upwards, and their middle.
    let (foot, lean, middle) = if back { (vec2(0.412, -0.037), 0.245, 0.38) } else { (vec2(0.312, 0.074), 0.172, 0.20) };
    let (at, turn) = (vec2(dice.range(-0.12, 0.12), middle + dice.range(-0.06, 0.06)), dice.range(-1.4, 1.4));
    let (long, wide) = (dice.range(0.03, 0.08), dice.range(0.006, 0.014));
    let place = |along: f32, across: f32| {
        let it = at + Vec2::from_angle(turn).rotate(vec2(along * long, across * wide));
        seat + vec3(it.x, foot.x + it.y, foot.y - lean * it.y)
    };
    let foam = Paint::new(look::CLOTH, [172, 142, 88]).aged(0.8);
    let rim = [place(-1.0, 0.0), place(-0.3, -1.0), place(0.5, -0.6), place(1.0, 0.1), place(0.4, 0.9), place(-0.4, 0.7)];
    kit.little().fan(&rim, vec3(0.0, lean, 1.0).normalize(), 0.18, foam);
}

/// Laths and the dark below the roof, where the ceiling is gone.
fn hole(kit: &mut Kit<'_>) {
    let [x0, z0, x1, z1] = GONE;
    let (low, high) = (HALL_TOP, HALL_TOP + 0.55);
    for (from, to) in [(vec2(x1, z0), vec2(x0, z0)), (vec2(x0, z0), vec2(x0, z1)), (vec2(x0, z1), vec2(x1, z1)), (vec2(x1, z1), vec2(x1, z0))] {
        kit.upright(from, to, low, high, [0.25, 0.1], WOOD.shaded(0.6));
    }
    let mut kit = kit.little();
    for lath in 0..5 {
        let x = x0 + 0.30 + 0.46 * lath as f32;
        kit.beam(vec3(x, low + 0.06, z0), vec3(x, low + 0.06, z1), 0.05, 0.05, WOOD);
    }
    // One board still hangs on two nails, and one lath has let go.
    let board = [vec3(x0, low, z0 + 0.1), vec3(x0, low, z0 + 1.3), vec3(x0 + 0.42, low - 1.02, z0 + 1.24), vec3(x0 + 0.40, low - 1.08, z0 + 0.12)];
    kit.face(board, Vec3::X, 0.22, BOARDS);
    kit.face(board, Vec3::NEG_X, 0.12, BOARDS.shaded(0.8));
    kit.beam(vec3(x1 - 0.5, low + 0.06, z1), vec3(x1 - 0.7, low - 1.25, z1 - 0.9), 0.05, 0.03, WOOD);
}

/// The screen: two pieces of cloth with a tear between them, and what is left of its curtains.
fn screen(kit: &mut Kit<'_>) {
    let z = STAGE[3] - 0.32;
    let (left, right, low, high) = (-5.4, 4.8, 1.75, 6.15);
    let cloth = Paint::new(look::CLOTH, [206, 200, 182]).aged(0.7);
    let lit = |y: f32| 0.25 + 0.012 * (y - low);
    // Somebody has cut it from as high as one reaches with a ladder, and the piece to the right
    // of the cut hangs down: how far to the right both sides are, from the lower edge upwards.
    let tear = [(low, 0.34, 2.86), (2.15, 0.44, 2.52), (2.62, 0.40, 2.04), (3.1, 0.58, 1.74), (3.55, 0.55, 1.36), (4.05, 0.72, 1.16), (4.5, 0.70, 0.94), (5.02, 0.86, 0.94), (5.4, 0.90, 0.90), (high, 0.90, 0.90)];
    for pair in tear.windows(2) {
        let [(y0, a0, b0), (y1, a1, b1)] = [pair[0], pair[1]];
        for (from, to) in [([left, left], [a0, a1]), ([b0, b1], [right, right])] {
            for (out, way, shade) in [(0.0, Vec3::NEG_Z, 1.0), (0.004, Vec3::Z, 0.5)] {
                let places = [vec3(from[0], y0, z + out), vec3(to[0], y0, z + out), vec3(to[1], y1, z + out), vec3(from[1], y1, z + out)];
                kit.face_shaded(places, way, [lit(y0), lit(y0), lit(y1), lit(y1)], cloth.shaded(shade));
            }
        }
    }
    // That piece hangs from the edge of the cut in folds, down to the stage.
    let flap = |u: f32, v: f32| {
        let edge = vec2(0.94, 5.02).lerp(vec2(2.86, low), u);
        let foot = FLOOR + STAGE_HIGH + 0.02 + 0.5 * (1.0 - u).powi(2);
        let y = edge.y - (edge.y - foot) * v * (0.55 + 0.45 * u);
        vec3(edge.x + 0.10 * v * (1.0 - u), y, z - 0.02 - 0.16 * v.sqrt() - 0.045 * v * (u * 34.0).sin())
    };
    let fine = if kit.near() { [30, 5] } else { [8, 2] };
    kit.surface(fine, vec2(2.0, 2.4), &flap, &|_| Vec3::NEG_Z, 0.25, cloth.shaded(0.72));
    for [x0, y0, x1, y1] in [[left - 0.12, low - 0.12, right + 0.12, low], [left - 0.12, high, right + 0.12, high + 0.12], [left - 0.12, low, left, high], [right, low, right + 0.12, high]] {
        kit.block_shaded(vec3(x0, y0, z - 0.05), vec3(x1, y1, z + 0.03), BLACK, [0.16; 2], true);
    }
    for x in [left + 0.3, -0.4, right - 0.3] {
        kit.beam(vec3(x, FLOOR + STAGE_HIGH, z + 0.06), vec3(x, low, z + 0.06), 0.08, 0.08, WOOD);
    }
    // Velvet on the left. On the right it has come down, and only its rail is there.
    let floor = FLOOR + STAGE_HIGH;
    let fine = if kit.near() { [44, 5] } else { [11, 1] };
    let folds = |from: f32, wide: f32, foot: f32, times: f32| {
        move |u: f32, v: f32| vec3(from + wide * u, 7.0 - (7.0 - foot) * v, z - 0.42 - (0.05 + 0.05 * v) * (u * times * TAU).sin())
    };
    let whole = folds(left - 1.15, 1.75, floor + 0.03, 8.0);
    kit.surface(fine, vec2(1.75, 6.0), &whole, &|_| Vec3::NEG_Z, 0.26, VELVET);
    let rest = folds(right + 0.35, 0.65, 4.6, 3.0);
    kit.surface(fine, vec2(0.65, 2.4), &rest, &|_| Vec3::NEG_Z, 0.27, VELVET);
    let sides = kit.sides(8);
    kit.little().tube(&[vec3(left - 1.2, 7.02, z - 0.42), vec3(right + 1.1, 7.02, z - 0.42)], &[0.03], sides, IRON);
    // What came down lies in a heap at the wall.
    let heap = |u: f32, v: f32| {
        let (x, y) = (4.55 + 1.3 * u, (PI * u).sin().max(0.0) * (PI * v).sin().max(0.0));
        vec3(x, floor + 0.30 * y.sqrt() + 0.03 * (u * 19.0).sin() * y, z - 0.85 + 0.75 * v)
    };
    kit.surface(if kit.near() { [18, 8] } else { [6, 3] }, vec2(1.3, 0.8), &heap, &|_| Vec3::Y, 0.27, VELVET.shaded(1.1));
}

/// Frames of iron in the high windows, whose glass is gone in places.
fn windows(kit: &mut Kit<'_>) {
    let [half, low, high] = VENT;
    let mut kit = kit.little();
    for side in [-1.0, 1.0] {
        let x = side * (ROOM + 0.5 * THICK);
        for z in VENTS {
            for y in [low + 0.02, 0.5 * (low + high), high - 0.02] {
                kit.beam(vec3(x, y, z - half), vec3(x, y, z + half), 0.03, 0.03, IRON);
            }
            for at in 0..=4 {
                let z = z - half + 0.5 * half * at as f32;
                kit.beam(vec3(x, low, z), vec3(x, high, z), 0.025, 0.025, IRON);
            }
        }
    }
}

/// The grey box that lets the current in, with its lever and rows of fuses of porcelain.
fn fuses(kit: &mut Kit<'_>) {
    let mut kit = kit.at(FUSES, FRAC_PI_2);
    // Its own frame: x to the right as one looks at it, and the wall behind it at z = 0.
    let grey = Paint::new(look::PAINT, [96, 104, 100]).with([70, 0, 0]).aged(0.85);
    kit.block_shaded(vec3(-0.42, -0.52, -0.16), vec3(0.42, 0.52, 0.0), grey, [0.14, 0.18], true);
    kit.face([vec3(-0.38, -0.48, -0.161), vec3(0.38, -0.48, -0.161), vec3(0.38, 0.48, -0.161), vec3(-0.38, 0.48, -0.161)], Vec3::NEG_Z, 0.12, BLACK);
    let porcelain = Paint::new(look::PAINT, [204, 200, 186]).with([190, 0, 0]).aged(0.5);
    for fuse in 0..10 {
        let at = vec2(-0.28 + 0.14 * (fuse % 5) as f32, 0.30 - 0.20 * (fuse / 5) as f32);
        if fuse == 7 {
            disc(&mut kit, at, Vec2::splat(0.030), [-0.166, 0.004], [DARK, DARK]);
            continue;
        }
        disc(&mut kit, at, Vec2::splat(0.048), [-0.19, 0.029], [porcelain, porcelain]);
        disc(&mut kit, at, Vec2::splat(0.020), [-0.205, 0.015], [BRASS, porcelain]);
    }
    // The lever, which is down.
    let red = Paint::new(look::PAINT, [170, 36, 28]).with([120, 0, 0]).aged(0.4);
    kit.block_shaded(vec3(-0.16, -0.32, -0.20), vec3(0.16, -0.10, -0.16), porcelain.shaded(0.8), [0.16; 2], true);
    for x in [-0.09, 0.09] {
        kit.beam(vec3(x, -0.18, -0.20), vec3(x, -0.36, -0.30), 0.022, 0.012, BRASS);
    }
    kit.tube(&[vec3(-0.13, -0.37, -0.305), vec3(0.13, -0.37, -0.305)], &[0.018], 8, red);
    // Its lid stands open, and pipes lead the wires away.
    kit.beam(vec3(-0.43, 0.0, -0.16), vec3(-0.72, 0.0, -0.44), 0.014, 1.0, grey);
    for x in [-0.25, -0.05, 0.20] {
        kit.tube(&[vec3(x, 0.52, -0.06), vec3(x, HALL_TOP - FUSES.y - 0.4, -0.06)], &[0.02], 6, grey.shaded(0.8));
    }
    kit.block_shaded(vec3(-0.30, 0.60, -0.012), vec3(0.30, 0.76, 0.0), Paint::new(look::PAINT, [214, 176, 48]).with([60, 0, 0]).aged(0.7), [0.16; 2], true);
    kit.centred(Hand::Heavy, "AWAS LISTRIK", [0.095, 0.55], &|it| vec3(it.x, 0.65 + it.y, -0.015), Vec3::NEG_Z, BLACK);
}

/// Holes for the light of the projector, high above the way in.
fn ports(kit: &mut Kit<'_>) {
    let wall = BETWEEN + 0.5 * THICK;
    for (x, half) in [(-1.7, 0.16), (0.0, 0.24), (1.7, 0.16)] {
        let (low, high) = (5.55 - half, 5.55 + half);
        for [x0, y0, x1, y1] in [[x - half - 0.06, low - 0.06, x + half + 0.06, low], [x - half - 0.06, high, x + half + 0.06, high + 0.06], [x - half - 0.06, low, x - half, high], [x + half, low, x + half + 0.06, high]] {
            kit.block_shaded(vec3(x0, y0, wall), vec3(x1, y1, wall + 0.07), CORAL, [0.12; 2], true);
        }
        kit.face([vec3(x - half, low, wall + 0.003), vec3(x + half, low, wall + 0.003), vec3(x + half, high, wall + 0.003), vec3(x - half, high, wall + 0.003)], Vec3::Z, 0.03, DARK);
    }
}

/// Hooks for strings of lamps, the sign over the way out, and what lies on the floor.
fn small(kit: &mut Kit<'_>) {
    for at in hooks() {
        let wall = at.with_x(at.x.signum() * ROOM);
        kit.tube(&[wall - Vec3::Y * 0.03, at - Vec3::Y * 0.03, at + Vec3::Y * 0.03], &[0.011], 6, IRON);
    }
    let [from, to, high] = BACK_DOOR;
    let (middle, wall) = (0.5 * (from + to), REAR - THICK);
    kit.block_shaded(vec3(middle - 0.42, FLOOR + high + 0.22, wall - 0.10), vec3(middle + 0.42, FLOOR + high + 0.50, wall), Paint::new(look::PAINT, [40, 92, 66]).with([90, 0, 0]).aged(0.7), [0.13; 2], true);
    kit.centred(Hand::Heavy, "KELUAR", [0.24, 0.76], &|it| vec3(middle + it.x, FLOOR + high + 0.28 + it.y, wall - 0.103), Vec3::NEG_Z, WHITE);
    for (x, text) in [(-ARCHES[0], "PINTU 1"), (ARCHES[0], "PINTU 2")] {
        kit.centred(Hand::Heavy, text, [0.26, 1.1], &|it| vec3(x - it.x, FLOOR + ARCHES[2] + 0.22 + it.y, BETWEEN + 0.5 * THICK + 0.004), Vec3::Z, CREAM.shaded(0.8));
    }
    if !kit.near() {
        return;
    }
    // Where the rows were screwed to the floor there are two holes for every leg.
    let mut spots = kit.in_shade(0.20);
    for row in 0..18 {
        for leg in 0..24 {
            if (row * 5 + leg * 3) % 7 == 0 {
                continue;
            }
            let at = vec3(-7.2 + 0.55 * leg as f32 + if leg > 11 { 1.75 } else { 0.0 }, FLOOR + 0.003, 14.4 + 1.02 * row as f32);
            spots.face([vec3(-0.035, 0.0, -0.03), vec3(0.035, 0.0, -0.03), vec3(0.035, 0.0, 0.03), vec3(-0.035, 0.0, 0.03)].map(|it| at + it), Vec3::Y, 1.0, CEMENT.shaded(0.35));
        }
    }
    // Rain has stood below the hole in the ceiling, and brought leaves and plaster with it.
    let [x0, z0, x1, z1] = GONE;
    let middle = vec2(0.5 * (x0 + x1), 0.5 * (z0 + z1));
    for (size, lift, shade) in [(1.9, 0.0040, 0.72), (1.5, 0.0055, 0.58)] {
        let rim: Vec<Vec3> = (0..20).map(|it| it as f32 * TAU / 20.0).map(|turn| middle + Vec2::from_angle(turn) * size * (1.0 + 0.16 * (3.0 * turn + size).sin() + 0.07 * (7.0 * turn).cos())).map(|it| vec3(it.x, FLOOR + lift, it.y)).collect();
        spots.fan(&rim, Vec3::Y, 1.25, CEMENT.shaded(shade));
    }
    let mut dice = Dice::new(83);
    for bit in 0..90 {
        let near = bit % 3 != 0;
        let at = if near { middle + Vec2::from_angle(dice.range(0.0, TAU)) * dice.range(0.1, 1.7) } else { vec2(dice.range(-7.0, 7.4), dice.range(13.4, 33.0)) };
        let size = dice.range(0.03, if near { 0.09 } else { 0.06 });
        let colour = if near { dice.pick(&[[126, 104, 58], [92, 92, 50], [168, 160, 140]]) } else { dice.pick(&[[186, 178, 158], [150, 122, 84], [176, 84, 70]]) };
        let way = Vec2::from_angle(dice.range(0.0, TAU));
        let four = [vec2(-1.0, 0.0), vec2(0.0, -0.45), vec2(1.0, 0.0), vec2(0.0, 0.45)].map(|it| at + way.rotate(it * size));
        let lift = dice.range(0.008, 0.02);
        spots.face(std::array::from_fn(|it| vec3(four[it].x, FLOOR + lift * (1.0 + 0.5 * (it % 2) as f32), four[it].y)), Vec3::Y, 0.95, Paint::new(look::PAINT, colour).with([15, 0, 0]).aged(0.6));
    }
}

/// The door behind the stage: a leaf of iron that opens to the yard.
pub(super) fn back_door(kit: &mut Kit<'_>, open: f32) {
    let [from, to, high] = BACK_DOOR;
    let mut kit = kit.at(vec3(from + 0.01, FLOOR, REAR - 0.5 * THICK), -open.clamp(0.0, 1.0) * 1.55);
    let mut kit = kit.in_shade(0.3 + 0.4 * open);
    let wide = to - from - 0.02;
    let sheet = Paint::new(look::PAINT, [92, 104, 98]).with([50, 0, 0]).aged(0.95);
    kit.block_shaded(vec3(0.0, 0.012, -0.018), vec3(wide, high - 0.01, 0.018), sheet, [1.0; 2], true);
    for y in [0.08, 1.05, high - 0.14] {
        for z in [-0.034, 0.018] {
            kit.block_shaded(vec3(0.03, y, z), vec3(wide - 0.03, y + 0.06, z + 0.016), sheet.shaded(0.8), [1.0; 2], true);
        }
    }
    kit.tube(&[vec3(wide - 0.20, 0.98, -0.03), vec3(wide - 0.20, 0.98, -0.09), vec3(0.20, 0.98, -0.09), vec3(0.20, 0.98, -0.03)], &[0.016], 8, IRON);
}

/// What the yard behind it has on its floor.
pub(super) fn yard(kit: &mut Kit<'_>, [x0, z0, x1, z1]: [f32; 4]) {
    if !kit.sees(0.2) {
        return;
    }
    let mut dice = Dice::new(19);
    for _ in 0..14 {
        let (asset, scale) = (dice.pick(&["weed", "grass", "fern"]), dice.range(0.3, 0.7));
        let at = vec3(dice.range(x0 + 0.4, x1 - 3.2), 0.0, dice.range(z0 + 0.5, z1 - 0.3));
        kit.plant(asset, at, scale, dice.seed() % 8);
    }
    kit.prop(Prop::Drums, vec3(-8.6, 0.0, z1 - 0.9), 0.4);
    kit.prop(Prop::ChairStack, vec3(-6.9, 0.0, z1 - 0.8), PI + 0.3);
    let rust = CONCRETE.shaded(0.7);
    kit.block(vec3(-4.6, 0.0, z1 - 0.7), vec3(-3.2, 0.4, z1 - 0.2), rust);
}
