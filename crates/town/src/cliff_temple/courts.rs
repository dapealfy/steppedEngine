//! The three courts on the tip of the headland, one behind the other: the outer one for everybody, the middle one behind the
//! winged gate, and the holiest one behind the arched gate, right above the sea.

use std::f32::consts::{FRAC_PI_2, PI};

use glam::{Vec2, Vec3, vec2, vec3};
use studio_core::cliff_temple::{COURT, INNER, INNER_COURT, MIDDLE, MIDDLE_COURT, OUTER_COURT};
use studio_core::harbour::Area;

use super::gates::{CARVED, STEP, WINGED};
use super::halls::{GREY_TILES, Hall, ORANGE, Posts};
use super::shrines::{CHEQUERED, CLAY, IJUK, WHITE, YELLOW};
use super::stones::{CEMENT, CORAL, LAVA, LIMESTONE};
use crate::dice::Dice;
use crate::mesh::{Kit, Paint, look};
use crate::roof::{Crown, Roof, Under};

/// Slabs of pale stone, stained by a hundred rainy seasons.
const SLABS: Paint = Paint::new(look::CONCRETE, [176, 169, 151]).aged(0.72).with([5, 0, 0]);
/// Older ones, which few feet keep clean.
const OLD_SLABS: Paint = Paint::new(look::CONCRETE, [168, 160, 140]).aged(0.92).with([5, 0, 0]);
/// How high the walls around each court are, and how far their feet reach down on the outside.
const WALLS: [f32; 3] = [1.30, 1.42, 1.42];
const FOOT: f32 = 1.5;
/// How wide the ways out to the cliffs are, and where they are.
const EXIT: f32 = 3.0;
const EXITS_AT: f32 = 102.2;

/// The paving of a court, down to below the ground around it.
pub(super) fn floor(kit: &mut Kit<'_>, [x0, z0, x1, z1]: Area, paint: Paint) {
    kit.block(vec3(x0, -1.2, z0), vec3(x1, 0.0, z1), paint);
}

pub(super) fn outer(kit: &mut Kit<'_>) {
    let [x0, z0, x1, z1] = OUTER_COURT;
    let dice = Dice::new(9801);
    let mut kit = kit.at(Vec3::Y * COURT, 0.0);
    floor(&mut kit, OUTER_COURT, SLABS);
    // The walls with their gaps: for the stairs, for the ways to the cliffs, and for the gate to the next court.
    let high = WALLS[0];
    let at = |x: f32, z: f32| vec3(x, 0.0, z);
    let edge = 0.18;
    let gate = 0.5 * WINGED[0] + 4.05;
    let (near, far) = (EXITS_AT - 0.5 * EXIT, EXITS_AT + 0.5 * EXIT);
    let (l, r) = (x0 + edge, x1 - edge);
    for (from, to) in [
        (at(l, z0 + edge), at(-3.45, z0 + edge)),
        (at(3.45, z0 + edge), at(r, z0 + edge)),
        (at(r, z0 + edge), at(r, near)),
        (at(r, far), at(r, z1)),
        (at(r, z1), at(gate, z1)),
        (at(-gate, z1), at(l, z1)),
        (at(l, z1), at(l, far)),
        (at(l, near), at(l, z0 + edge)),
    ] {
        kit.court_wall(from, to, high, FOOT);
    }
    for x in [l, r] {
        for z in [near, far] {
            kit.garden_pillar(at(x, z), 2.25);
        }
    }
    // The split gate at the head of the long stairs, nearly black.
    kit.at(at(0.0, z0 + 0.4), 0.0).split(4.9, 5.6, CORAL, &dice);
    for side in [-1.0, 1.0f32] {
        kit.round_bed(at(side * 9.6, 99.95), 1.15, 0.56, "frangipani", 0.95, &dice);
    }
    // Old trees in beds of stone give shade to those who wait.
    kit.round_bed(at(-9.6, 121.5), 2.3, 0.52, "frangipani", 1.5, &dice);
    kit.round_bed(at(-12.4, 133.6), 1.5, 0.50, "frangipani", 1.15, &dice);
    kit.round_bed(at(11.6, 134.4), 1.7, 0.50, "flame_tree", 0.72, &dice);
    for (x, z, turn) in [(-15.0, 115.5, FRAC_PI_2), (-15.0, 126.8, FRAC_PI_2), (-7.8, 138.9, PI), (7.8, 138.9, PI)] {
        kit.stone_seat(at(x, z), turn, 2.4);
    }
    for (x, z) in [(-4.6, 106.6), (4.6, 106.6), (-4.6, 131.6), (4.6, 131.6)] {
        kit.lantern_of_stone(at(x, z));
    }
    // Monkeys sit on the caps of the pillars, and one goes about on the floor.
    let cap = high + 0.70;
    for (x, z, facing, size) in [(-7.57, z0 + edge, 2.6, 1.0), (11.70, z0 + edge, 0.4, 0.92), (r, 121.7, -1.9, 1.06), (l, 113.3, 1.2, 0.85)] {
        kit.macaque(vec3(x, cap, z), facing, size);
    }
    kit.macaque_walks(at(-2.6, 127.4), 1.9, 1.0);
}

/// The long pavilion of the outer court, and the tower with the drum on the other side.
pub(super) fn long_pavilion(kit: &mut Kit<'_>) {
    let mut kit = kit.at(Vec3::Y * COURT, 0.0);
    let bale = Hall { half: vec2(10.2, 2.9), floor: 0.55, tall: 2.75, posts: [7, 2], kind: Posts::Stone, cover: ORANGE, over: 0.95, rise: 2.35, crown: 0.85 };
    let mut place = kit.at(vec3(11.55, 0.0, 117.6), FRAC_PI_2);
    place.open_hall(&bale);
    // Whoever plays for the ceremonies sits here, and visitors do when nobody plays.
    for (x, z) in [(-7.6, 0.8), (-3.2, 1.3), (1.2, 1.2), (6.0, 0.9)] {
        place.wide_bench(vec3(x, 0.55, z), 1.9);
    }
}

pub(super) fn drum(kit: &mut Kit<'_>) {
    let dice = Dice::new(9802);
    let mut kit = kit.at(vec3(-11.6, COURT, 109.4), -FRAC_PI_2);
    kit.drum_house(&dice);
    kit.canang(vec3(0.3, 0.004, -2.1), 2, &dice);
}

/// The stairs up to the middle court with the winged gate, the stone guardians beside them, and the little shrine where one
/// prays before one goes on.
pub(super) fn winged(kit: &mut Kit<'_>) {
    let dice = Dice::new(9803);
    let mut kit = kit.at(vec3(0.0, MIDDLE, OUTER_COURT[3]), 0.0);
    let falls = MIDDLE - COURT;
    kit.winged_gate(falls, &dice);
    for side in [-1.0, 1.0f32] {
        let foot = vec3(side * 3.05, -falls, -1.75);
        let high = kit.plinth_of(foot, 0.42, 1.30);
        kit.at(foot + Vec3::Y * high, 0.0).gate_guard(1.25);
        let words: &[&str] = if side < 0.0 { &["DILARANG MASUK", "KECUALI", "SEMBAHYANG"] } else { &["NO ENTRY", "EXCEPT FOR", "PRAYERS"] };
        kit.black_plate(foot + vec3(0.0, 0.64, -0.455), [0.62, 0.42], words);
        kit.canang(foot + vec3(0.1, high + 0.004, -0.36), 1, &dice.fork(if side < 0.0 { 3 } else { 4 }));
        kit.fringed(vec3(side * 4.35, -falls, -1.45), 2.75, 0.72, if side < 0.0 { WHITE } else { YELLOW });
    }
    // Wrapped in the cloth that wards off evil.
    let mut shrine = kit.at(vec3(5.75, -falls, -2.6), 0.0);
    shrine.plinth_of(Vec3::ZERO, 0.46, 1.35);
    shrine.wrapped(Vec3::ZERO, Vec2::splat(0.47), [0.30, 1.12], CHEQUERED);
    shrine.little_house(1.35, 0.44);
    let mut table = kit.at(vec3(7.5, -falls, -2.5), 0.0);
    table.solid(vec3(-0.55, 0.0, -0.4), vec3(0.55, 0.95, 0.4), true);
    table.wrapped(Vec3::ZERO, vec2(0.55, 0.40), [0.02, 0.92], YELLOW);
    table.level([-0.56, -0.41, 0.56, 0.41], 0.92, 1.0, YELLOW);
    table.canang(vec3(-0.2, 0.924, 0.0), 2, &dice.fork(8));
    table.offering(vec3(0.24, 0.92, 0.05), 0.62);
}

pub(super) fn middle(kit: &mut Kit<'_>) {
    let [x0, z0, x1, z1] = MIDDLE_COURT;
    let dice = Dice::new(9804);
    let mut kit = kit.at(Vec3::Y * MIDDLE, 0.0);
    floor(&mut kit, MIDDLE_COURT, OLD_SLABS);
    let at = |x: f32, z: f32| vec3(x, 0.0, z);
    let edge = 0.18;
    let (l, r) = (x0 + edge, x1 - edge);
    for (from, to) in [(at(r, z0 + 0.35), at(r, z1)), (at(r, z1), at(5.95, z1)), (at(-5.95, z1), at(l, z1)), (at(l, z1), at(l, z0 + 0.35))] {
        kit.court_wall(from, to, WALLS[1], FOOT);
    }
    kit.round_bed(at(-6.1, 146.4), 1.25, 0.50, "frangipani", 1.1, &dice);
    kit.round_bed(at(-6.5, 162.6), 1.15, 0.50, "frangipani", 0.9, &dice);
    for (x, z) in [(-3.3, 144.0), (3.3, 144.0)] {
        kit.lantern_of_stone(at(x, z));
    }
    // A small shrine of wood before the gate, with shingles as dark as its posts.
    let mut shrine = kit.at(at(3.9, 168.2), 0.0);
    shrine.plinth_of(Vec3::ZERO, 0.62, 0.95);
    shrine.little_house(0.95, 0.62);
    kit.fringed(at(-3.6, 168.6), 2.9, 0.78, YELLOW);
    kit.fringed(at(5.6, 167.8), 2.7, 0.70, WHITE);
    kit.stone_seat(at(-8.1, 153.0), FRAC_PI_2, 2.4);
}

/// The pavilion of the middle court, where priests prepare what they need.
pub(super) fn middle_pavilion(kit: &mut Kit<'_>) {
    let mut kit = kit.at(vec3(5.95, MIDDLE, 154.4), FRAC_PI_2);
    kit.open_hall(&Hall { half: vec2(6.6, 2.05), floor: 0.60, tall: 2.6, posts: [5, 2], kind: Posts::Stone, cover: ORANGE, over: 0.80, rise: 1.85, crown: 0.75 });
    kit.wide_bench(vec3(-3.4, 0.60, 0.7), 1.9);
    kit.wide_bench(vec3(2.9, 0.60, 0.8), 1.9);
    kit.offering(vec3(-3.7, 1.08, 0.7), 0.6);
    kit.offering(vec3(-3.0, 1.08, 0.65), 0.5);
}

/// The arched gate, with a stone Ganesha on each side of its passage.
pub(super) fn arched(kit: &mut Kit<'_>) {
    let dice = Dice::new(9805);
    let mut kit = kit.at(vec3(0.0, INNER, MIDDLE_COURT[3]), 0.0);
    kit.arched_gate(&dice);
    // One broad low step of pale stone leads to it, and its passage is paved with the same.
    let falls = INNER - MIDDLE;
    kit.solid(vec3(-2.6, -0.5, -3.2), vec3(2.6, 0.0, 1.3), true);
    kit.block(vec3(-2.6, -falls - 0.3, -3.2), vec3(2.6, 0.006, 1.3), STEP);
    for side in [-1.0, 1.0f32] {
        let foot = vec3(side * 1.92, 0.0, -2.30);
        let high = kit.plinth_of(foot, 0.46, 1.15);
        kit.at(foot + Vec3::Y * high, -side * 0.12).ganesha(1.75);
        kit.canang(foot + vec3(0.12, high + 0.004, -0.40), 1, &dice.fork(if side < 0.0 { 3 } else { 4 }));
    }
    kit.canang(vec3(0.62, 0.010, -2.9), 2, &dice.fork(9));
}

pub(super) fn inner(kit: &mut Kit<'_>) {
    let [x0, z0, x1, z1] = INNER_COURT;
    let dice = Dice::new(9806);
    let mut kit = kit.at(Vec3::Y * INNER, 0.0);
    floor(&mut kit, [x0, z0 + 0.012, x1, z1], OLD_SLABS);
    let at = |x: f32, z: f32| vec3(x, 0.0, z);
    let edge = 0.18;
    let (l, r) = (x0 + edge, x1 - edge);
    // Towards the sea they are lower, so that the shrines are seen from the boats.
    for (from, to, high) in [(at(r, z0 + 0.4), at(r, z1 - edge), WALLS[2]), (at(r, z1 - edge), at(l, z1 - edge), 0.95), (at(l, z1 - edge), at(l, z0 + 0.4), WALLS[2])] {
        kit.court_wall(from, to, high, FOOT);
    }
    kit.at(at(0.0, 184.0), 0.0).altar(vec2(2.3, 0.55), 1.05, &dice);
    for (x, size) in [(-1.7, 0.72), (-0.6, 0.62), (0.75, 0.70), (1.8, 0.58)] {
        kit.offering(at(x, 184.12) + Vec3::Y * 1.05, size);
    }
    for (index, (x, z, tall)) in [(-3.4, 184.6, 2.9), (3.4, 184.6, 2.9), (-2.7, 187.2, 3.2), (2.7, 187.2, 3.2), (-6.9, 187.6, 2.7), (6.9, 189.4, 2.7), (-1.9, 180.6, 2.5), (1.9, 180.6, 2.5)].into_iter().enumerate() {
        kit.fringed(at(x, z), tall, 0.74, if index % 2 == 0 { YELLOW } else { WHITE });
    }
    for (x, z) in [(-7.0, 175.2), (7.0, 175.2)] {
        kit.round_bed(at(x, z), 0.85, 0.42, "frangipani", 0.85, &dice);
    }
    for (x, z, cloth) in [(-7.3, 181.0, WHITE), (7.3, 181.6, YELLOW), (-7.3, 194.6, YELLOW), (7.3, 195.2, WHITE)] {
        kit.banner(at(x, z), 5.6, cloth);
    }
    for (x, z) in [(-3.0, 176.4), (3.0, 176.4)] {
        kit.lantern_of_stone(at(x, z));
    }
}

pub(super) fn meru(kit: &mut Kit<'_>) {
    kit.at(vec3(0.0, INNER, 191.4), 0.0).black_meru(&Dice::new(9807));
}

/// The two smaller shrines beside the meru, and the throne of black stone.
pub(super) fn shrines(kit: &mut Kit<'_>) {
    let dice = Dice::new(9808);
    kit.at(vec3(-5.35, INNER, 191.2), 0.0).black_shrine(1.12, CLAY, &dice);
    kit.at(vec3(5.45, INNER, 192.6), 0.0).black_shrine(1.02, LAVA.shaded(1.3), &dice.fork(1));
    kit.at(vec3(5.55, INNER, 184.8), 0.0).black_throne(4.6);
}

impl Kit<'_> {
    /// A split gate of stone in steps, whose two halves would fit together. It stands on the middle of its passage.
    fn split(&mut self, passage: f32, tall: f32, paint: Paint, dice: &Dice) {
        const HALF: [[f32; 2]; 16] = [
            [-0.06, 0.40],
            [0.09, 0.40],
            [0.09, 0.34],
            [0.36, 0.33],
            [0.36, 0.38],
            [0.41, 0.38],
            [0.41, 0.27],
            [0.56, 0.26],
            [0.56, 0.31],
            [0.61, 0.31],
            [0.61, 0.20],
            [0.75, 0.18],
            [0.75, 0.22],
            [0.79, 0.22],
            [0.79, 0.12],
            [1.00, 0.03],
        ];
        let deep = 0.085 * tall;
        for side in [-1.0, 1.0f32] {
            let shape = HALF.map(|[y, far]| {
                let (a, b) = (side * 0.5 * passage, side * (0.5 * passage + far * tall));
                [y * tall, a.min(b), a.max(b)]
            });
            self.cut_out(&shape, [-deep, deep], paint, &dice.fork(if side < 0.0 { 41 } else { 42 }));
            self.solid(vec3(shape[0][1], -0.2, -deep), vec3(shape[0][2], 0.7 * tall, deep), false);
            if self.sees(0.3) {
                let mut kit = self.little();
                for (y, x) in [(0.41, 0.35), (0.61, 0.28), (0.79, 0.19)] {
                    kit.leaf(vec3(side * (0.5 * passage + x * tall), y * tall, 0.0), vec2(side, 0.0), 0.085 * tall, CARVED.trim);
                }
            }
        }
    }

    /// A little house for a god on top of a plinth: four posts, a chamber behind them, and a roof of dark shingles.
    fn little_house(&mut self, foot: f32, half: f32) {
        if !self.sees(half) {
            return;
        }
        let wood = Paint::new(look::WOOD, [128, 66, 42]);
        let tall = 1.55 * half;
        self.block_shaded(vec3(-0.82 * half, foot, -0.18 * half), vec3(0.82 * half, foot + tall, 0.82 * half), wood, [0.6, 0.4], false);
        if self.sees(0.1) {
            let mut kit = self.little();
            for (x, z) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0f32)] {
                kit.post(vec3(x * 0.86 * half, foot, z * 0.86 * half), vec3(0.07, tall, 0.07), wood.shaded(0.85));
            }
            kit.panel(vec2(-0.6 * half, -0.18 * half - 0.008), vec2(0.6 * half, -0.18 * half - 0.008), foot + 0.08, foot + 0.9 * tall, Paint::new(look::PANEL, [198, 152, 66]));
        }
        self.hip(&Roof {
            middle: Vec2::ZERO,
            half: Vec2::splat(1.42 * half),
            eaves: foot + tall,
            rise: 1.15 * half,
            cover: IJUK.shaded(1.1),
            thick: 0.09,
            under: Under::Soffit(Vec2::splat(0.8 * half), wood),
            board: Paint::new(look::PAINT, [206, 112, 48]).with([60, 0, 0]),
            ridge: GREY_TILES.shaded(0.6),
            crown: Some(Crown { paint: CLAY, finial: 0.55 * half, horns: 0.0 }),
        });
    }

    /// A seat of stone without a back, on two feet, which stands along x.
    pub(super) fn stone_seat(&mut self, foot: Vec3, turn: f32, long: f32) {
        let mut kit = self.at(foot, turn);
        let half = 0.5 * long;
        kit.solid(vec3(-half, 0.0, -0.22), vec3(half, 0.45, 0.22), true);
        if !kit.sees(0.45) {
            return;
        }
        kit.block_shaded(vec3(-half, 0.36, -0.23), vec3(half, 0.45, 0.23), CEMENT, [0.7, 1.0], true);
        for side in [-1.0, 1.0f32] {
            let x = side * (half - 0.35);
            kit.block(vec3(x - 0.13, -0.1, -0.18), vec3(x + 0.13, 0.36, 0.18), LIMESTONE);
        }
    }

    /// A broad low bench of wood, as they stand in pavilions.
    fn wide_bench(&mut self, foot: Vec3, long: f32) {
        let half = vec2(0.5 * long, 0.55);
        self.solid(foot - vec3(half.x, 0.0, half.y), foot + vec3(half.x, 0.48, half.y), true);
        if !self.sees(0.45) {
            return;
        }
        let wood = Paint::new(look::WOOD, [134, 92, 60]);
        self.block_shaded(foot + vec3(-half.x, 0.40, -half.y), foot + vec3(half.x, 0.48, half.y), wood, [0.6, 0.8], true);
        for (x, z) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0f32)] {
            self.post(foot + vec3(x * (half.x - 0.08), 0.0, z * (half.y - 0.08)), vec3(0.08, 0.40, 0.08), wood.shaded(0.8));
        }
    }

    /// A lantern of stone, which burns all night.
    pub(super) fn lantern_of_stone(&mut self, foot: Vec3) {
        self.at(foot, 0.0).stone_lantern(CARVED.trim);
    }
}
