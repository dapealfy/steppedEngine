//! Everything with a roof but the shrines: open pavilions where one rests in the shade, the drum tower, and the shelters at the
//! lookouts.

use std::f32::consts::{FRAC_PI_2, TAU};

use glam::{Vec2, Vec3, vec2, vec3};

use super::gates::CARVED;
use super::shrines::{CLAY, DARK_WOOD, GOLD};
use super::stones::{CEMENT, LAVA, LIMESTONE};
use crate::dice::Dice;
use crate::mesh::{Kit, Outline, Paint, Step, look};
use crate::parts::{Fill, Opening, Shade, Wall};
use crate::roof::{Crown, Roof, Under};

/// Tiles of fired clay, as orange as they come from the kiln, and those that wind and salt have made pale.
pub(super) const ORANGE: Paint = Paint::new(look::TILES, [196, 104, 62]).aged(0.35);
/// Shingles of concrete.
pub(super) const GREY_TILES: Paint = Paint::new(look::FINE_TILES, [150, 146, 138]).aged(0.5);
const FLOOR: Paint = Paint::new(look::PAVERS, [176, 164, 146]).aged(0.35);

/// What carries a roof.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Posts {
    /// Of wood, on a stone each.
    Wood,
    /// Of masonry, with carved panels.
    Stone,
}

/// An open pavilion.
#[derive(Clone, Copy)]
pub(super) struct Hall {
    /// Half of its floor.
    pub half: Vec2,
    /// How high its floor lies, and how high its posts are above it.
    pub floor: f32,
    pub tall: f32,
    /// How many of them there are along x and along z.
    pub posts: [usize; 2],
    pub kind: Posts,
    pub cover: Paint,
    /// How far its roof reaches beyond the floor, and how high that rises.
    pub over: f32,
    pub rise: f32,
    /// How tall the ornament on its ridge is.
    pub crown: f32,
}

impl Kit<'_> {
    /// Builds one around the origin. Its stairs lead to the street.
    pub(super) fn open_hall(&mut self, it: &Hall) {
        let Hall { half, floor, tall, posts, kind, cover, over, rise, crown } = *it;
        let step = |height: f32, grow: f32, paint: Paint| Step { height, grow, paint };
        let foot = [step(-0.6, 0.10, CARVED.trim), step(0.35 * floor, 0.10, CARVED.trim), step(0.35 * floor, 0.0, LIMESTONE), step(floor - 0.12, 0.0, CARVED.trim), step(floor - 0.12, 0.07, CARVED.trim), step(floor, 0.07, FLOOR)];
        let plain = [step(-0.6, 0.04, LIMESTONE), step(floor, 0.04, FLOOR)];
        self.stack(Vec3::ZERO, &Outline::rectangle(half), if self.sees(0.3) { &foot } else { &plain }, [0.65, 0.95]);
        // No rain gets to its floor.
        self.level([-half.x, -half.y, half.x, half.y], floor + 0.005, 0.5, FLOOR);
        let eaves = floor + tall;
        let [across, along] = posts;
        for i in 0..across {
            for j in 0..along {
                if i > 0 && j > 0 && i + 1 < across && j + 1 < along {
                    continue;
                }
                let share = |index: usize, count: usize| if count > 1 { 2.0 * index as f32 / (count - 1) as f32 - 1.0 } else { 0.0 };
                let place = vec3(share(i, across) * (half.x - 0.32), floor, share(j, along) * (half.y - 0.32));
                match kind {
                    Posts::Wood => self.wooden(place, tall),
                    Posts::Stone => self.carved_column(place, 0.19, tall),
                }
            }
        }
        let (bx, bz) = (half.x - 0.32, half.y - 0.32);
        let wide = if kind == Posts::Stone { 0.26 } else { 0.13 };
        for (a, b) in [((-bx, -bz), (bx, -bz)), ((bx, -bz), (bx, bz)), ((bx, bz), (-bx, bz)), ((-bx, bz), (-bx, -bz))] {
            // Each ends in the middle of the one that it meets.
            let (a, b) = (vec3(a.0, eaves - 0.09, a.1), vec3(b.0, eaves - 0.09, b.1));
            self.beam(a, b, wide, 0.20, if kind == Posts::Stone { CARVED.trim } else { DARK_WOOD });
        }
        self.steps(0.0, 1.8, -half.y - 0.07, [0.0, floor], CEMENT);
        let half = half + over;
        self.hip(&Roof {
            middle: Vec2::ZERO,
            half,
            eaves: eaves - 0.06,
            rise,
            cover,
            thick: 0.07,
            under: Under::Rafters(Paint::new(look::WOOD, [150, 112, 78])),
            board: DARK_WOOD,
            ridge: cover.shaded(0.86),
            crown: Some(Crown { paint: if cover.look == look::TILES { CLAY } else { CEMENT }, finial: crown, horns: 0.55 * crown }),
        });
    }

    /// A post of dark wood on a stone, with carved ends and rings of gold.
    pub(super) fn wooden(&mut self, foot: Vec3, tall: f32) {
        self.firm_post(foot, [0.20, tall]);
        if !self.sees(0.3) {
            return;
        }
        self.post(foot, vec3(0.30, 0.22, 0.30), LAVA.shaded(1.4));
        self.post(foot + Vec3::Y * 0.22, vec3(0.15, tall - 0.24, 0.15), DARK_WOOD.shaded(1.3));
        if self.near() {
            let mut kit = self.little();
            for share in [0.18, 0.52, 0.86] {
                kit.post(foot + Vec3::Y * (share * tall), vec3(0.175, 0.09, 0.175), GOLD);
            }
            let head = foot + Vec3::Y * (tall - 0.18);
            for way in [Vec3::X, Vec3::NEG_X, Vec3::Z, Vec3::NEG_Z] {
                kit.beam(head - Vec3::Y * 0.34, head + way * 0.36, 0.06, 0.08, DARK_WOOD);
            }
        }
    }

    /// A square column of masonry with a foot, a head and a carved panel on each side.
    pub(super) fn carved_column(&mut self, foot: Vec3, half: f32, tall: f32) {
        self.firm_post(foot, [2.4 * half, tall]);
        if !self.sees(0.5) {
            return;
        }
        let trim = CARVED.trim;
        let step = |height: f32, grow: f32, paint: Paint| Step { height, grow: grow * half, paint };
        let steps = [step(0.0, 0.45, trim), step(0.22, 0.45, trim), step(0.22, 0.25, trim), step(0.36, 0.25, trim), step(0.36, 0.0, LIMESTONE), step(tall - 0.42, 0.0, trim), step(tall - 0.42, 0.22, trim), step(tall - 0.26, 0.22, trim), step(tall - 0.26, 0.48, trim), step(tall - 0.004, 0.48, trim)];
        self.stack(foot, &Outline::rectangle(Vec2::splat(half)), &steps, [0.75, 0.6]);
        if self.near() {
            let mut kit = self.little();
            for turn in 0..4 {
                let mut kit = kit.at(foot, turn as f32 * FRAC_PI_2);
                kit.panel(vec2(-0.72 * half, -half - 0.008), vec2(0.72 * half, -half - 0.008), 0.52, tall - 0.56, trim);
            }
        }
    }

    /// The tower where the drum of the temple hangs: a carved foot of black stone, a platform with a railing, and a huge round
    /// roof of palm fibre.
    pub(super) fn drum_house(&mut self, dice: &Dice) {
        const HALF: f32 = 1.42;
        const DECK: f32 = 3.5;
        const TALL: f32 = 2.15;
        let step = |height: f32, grow: f32, paint: Paint| Step { height, grow, paint };
        let steps = [
            step(-0.5, 0.34, LAVA),
            step(0.32, 0.34, LAVA),
            step(0.32, 0.20, LAVA),
            step(0.62, 0.20, LAVA),
            step(0.62, 0.04, CARVED.body),
            step(2.35, 0.04, LAVA),
            step(2.35, 0.14, LAVA),
            step(2.62, 0.14, LAVA),
            step(2.62, 0.02, CARVED.body),
            step(3.02, 0.02, LAVA),
            step(3.02, 0.20, LAVA),
            step(3.24, 0.20, LAVA),
            step(3.24, 0.36, LAVA),
            step(DECK, 0.36, DARK_WOOD),
        ];
        self.stack(Vec3::ZERO, &Outline::notched(Vec2::splat(HALF), Vec2::splat(0.18), usize::from(self.sees(0.3))), &steps, [0.7, 0.95]);
        self.solid(vec3(-1.5, -0.3, -1.5), vec3(1.5, DECK + 1.0, 1.5), false);
        if self.sees(0.5) {
            let mut kit = self.little();
            for turn in 0..4 {
                let mut kit = kit.at(Vec3::ZERO, turn as f32 * FRAC_PI_2);
                let z = -HALF - 0.052;
                kit.panel(vec2(-0.62, z), vec2(0.62, z), 0.78, 2.22, LAVA.shaded(1.15));
                kit.band(vec2(-HALF, z - 0.092), vec2(HALF, z - 0.092), 2.37, 2.60, 1, LAVA.shaded(1.15));
                for side in [-1.0, 1.0f32] {
                    kit.leaf(vec3(side * (HALF + 0.32), DECK - 0.03, -HALF - 0.32), vec2(side, -1.0).normalize(), 0.42, LAVA);
                }
                // Its railing of turned balusters.
                let at = |x: f32, y: f32| vec3(x, DECK + y, -HALF - 0.08);
                kit.beam(at(-HALF - 0.08, 0.84), at(HALF + 0.08, 0.84), 0.09, 0.07, DARK_WOOD.shaded(1.3));
                kit.beam(at(-HALF - 0.08, 0.08), at(HALF + 0.08, 0.08), 0.08, 0.06, DARK_WOOD.shaded(1.3));
                if kit.near() {
                    let shape = [(0.020, 0.10), (0.034, 0.22), (0.018, 0.34), (0.036, 0.48), (0.018, 0.64), (0.024, 0.82)];
                    for one in 0..12 {
                        kit.lathe(at(-HALF + (one as f32 + 0.5) * HALF / 6.0, 0.0), &shape, 8, DARK_WOOD.shaded(1.4));
                    }
                }
            }
        }
        for (half, wide) in [(HALF - 0.02, 0.13), (0.62, 0.11)] {
            for (x, z) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0f32)] {
                if self.sees(0.5) {
                    self.post(vec3(x * half, DECK, z * half), vec3(wide, TALL, wide), DARK_WOOD.shaded(1.2));
                }
            }
        }
        // The drum is the hollow trunk of a tree, with a slit in it.
        if self.sees(0.4) {
            let mut kit = self.little();
            let sides = kit.sides(14);
            kit.lathe(vec3(0.0, DECK + 0.45, 0.0), &[(0.0, 0.0), (0.17, 0.02), (0.20, 0.10), (0.21, 1.15), (0.16, 1.28), (0.05, 1.36), (0.03, 1.72)], sides, DARK_WOOD);
            kit.block_shaded(vec3(-0.022, DECK + 0.66, -0.226), vec3(0.022, DECK + 1.44, -0.18), Paint::new(look::INSIDE, [40, 32, 26]), [0.3, 0.3], false);
        }
        let top = self.ijuk(Vec3::Y * (DECK + TALL + 0.16), Vec2::splat(2.75), 0.24, 2.35, 0.50, dice);
        self.cap(Vec3::Y * (top - 0.03), 0.26, CLAY);
    }

    /// The square hall in the garden: arches of masonry around it, and a grey roof in two tiers.
    pub(super) fn arched_hall(&mut self) {
        const HALF: f32 = 3.4;
        const FLOOR_AT: f32 = 0.45;
        const TALL: f32 = 3.5;
        let step = |height: f32, grow: f32, paint: Paint| Step { height, grow, paint };
        self.stack(Vec3::ZERO, &Outline::rectangle(Vec2::splat(HALF)), &[step(-0.6, 0.5, CEMENT), step(FLOOR_AT, 0.5, FLOOR)], [0.7, 0.95]);
        for turn in 0..4 {
            let mut kit = self.at(Vec3::Y * FLOOR_AT, turn as f32 * FRAC_PI_2);
            let arch = [-1.0, 1.0].map(|side: f32| Opening::new(HALF + side * 1.55, 2.1, 0.0, 2.75, Fill::Through).arched(0.75));
            for (from, to, at) in [(vec2(-HALF, 0.0), vec2(HALF, 0.0), -HALF), (vec2(HALF - 0.32, 0.0), vec2(-HALF + 0.32, 0.0), -HALF + 0.32)] {
                let shift = vec2(0.0, at);
                let inside = at > -HALF;
                let arch = if inside { arch.map(|it| Opening { left: it.left - 0.32, ..it }) } else { arch };
                kit.wall(&Wall { from: from + shift, to: to + shift, low: 0.0, high: TALL, paint: LIMESTONE.shaded(if inside { 0.8 } else { 1.0 }), shade: Shade::default(), thick: 0.16 }, &arch);
            }
            if kit.sees(0.3) {
                let mut kit = kit.little();
                kit.band(vec2(-HALF - 0.02, -HALF - 0.012), vec2(HALF + 0.02, -HALF - 0.012), 2.98, 3.34, 1, CARVED.trim);
                kit.block_shaded(vec3(-HALF - 0.10, 3.36, -HALF - 0.10), vec3(HALF + 0.10, TALL, -HALF + 0.05), CARVED.trim, [0.7, 0.8], true);
                for x in [-HALF + 0.24, 0.0, HALF - 0.24] {
                    kit.panel(vec2(x - 0.16, -HALF - 0.012), vec2(x + 0.16, -HALF - 0.012), 0.5, 2.6, CARVED.trim);
                }
            }
            // Its piers stop whoever walks into them.
            for (a, b) in [(-HALF, -2.6), (-0.5, 0.5), (2.6, HALF)] {
                kit.solid(vec3(a, 0.0, -HALF), vec3(b, TALL, -HALF + 0.32), false);
            }
            kit.steps(0.0, 1.9, -HALF - 0.5, [-FLOOR_AT, 0.0], CEMENT);
        }
        let eaves = FLOOR_AT + TALL;
        // The lower roof ends below the upper one.
        self.skirt(Vec2::splat(HALF + 0.95), Vec2::splat(1.7), eaves + 0.02, 1.35, 0.12, GREY_TILES, DARK_WOOD);
        self.ceiling([-HALF - 0.9, -HALF - 0.9, HALF + 0.9, HALF + 0.9], eaves + 0.004, 0.5, Paint::new(look::PLASTER, [196, 190, 176]));
        self.block_shaded(vec3(-1.55, eaves + 1.1, -1.55), vec3(1.55, eaves + 2.05, 1.55), LIMESTONE, [0.7, 0.6], false);
        self.hip(&Roof {
            middle: Vec2::ZERO,
            half: Vec2::splat(2.25),
            eaves: eaves + 1.98,
            rise: 1.55,
            cover: GREY_TILES,
            thick: 0.07,
            under: Under::Soffit(Vec2::splat(1.5), DARK_WOOD),
            board: DARK_WOOD,
            ridge: CEMENT,
            crown: Some(Crown { paint: CEMENT, finial: 0.9, horns: 0.5 }),
        });
    }

    /// A shelter at the edge of the cliffs, open to the wind, with a bench around it.
    pub(super) fn shelter(&mut self, dice: &Dice) {
        const HALF: f32 = 1.65;
        const TALL: f32 = 2.55;
        for (x, z) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0f32)] {
            self.capped_post(vec3(x * HALF, 0.0, z * HALF), 0.17, 1.0, LIMESTONE, CEMENT);
            self.firm_post(vec3(x * HALF, 1.0, z * HALF), [0.18, TALL - 1.0]);
            if self.sees(0.4) {
                self.post(vec3(x * HALF, 1.2, z * HALF), vec3(0.15, TALL - 1.21, 0.15), DARK_WOOD.shaded(1.3));
            }
        }
        for (a, b) in [((-HALF, -HALF), (HALF, -HALF)), ((HALF, -HALF), (HALF, HALF)), ((HALF, HALF), (-HALF, HALF)), ((-HALF, HALF), (-HALF, -HALF))] {
            self.beam(vec3(a.0, TALL - 0.09, a.1), vec3(b.0, TALL - 0.09, b.1), 0.13, 0.18, DARK_WOOD.shaded(1.2));
        }
        // Seats of cement on three sides of it.
        for turn in [1.0, 2.0, 3.0] {
            let mut kit = self.at(Vec3::ZERO, turn * FRAC_PI_2);
            let (low, high) = (vec3(-HALF + 0.26, -0.1, -HALF - 0.2), vec3(HALF - 0.26, 0.45, -HALF + 0.24));
            kit.solid(low, high, true);
            if kit.sees(0.5) {
                kit.block(low, high, CEMENT);
            }
        }
        let half = Vec2::splat(HALF + 0.85);
        self.hip(&Roof {
            middle: Vec2::ZERO,
            half,
            eaves: TALL - 0.05,
            rise: 1.75,
            cover: Paint::new(look::TILES, [186, 84, 52]).aged(0.3).shaded(dice.fork(4).range(0.92, 1.08)),
            thick: 0.07,
            under: Under::Rafters(Paint::new(look::WOOD, [150, 112, 78])),
            board: DARK_WOOD,
            ridge: ORANGE.shaded(0.8),
            crown: Some(Crown { paint: CLAY, finial: 0.7, horns: 0.42 }),
        });
    }

    /// A pillar between two pieces of a garden wall, stacked like the towers of a small shrine.
    pub(super) fn garden_pillar(&mut self, foot: Vec3, tall: f32) {
        self.firm_post(foot, [0.62, tall]);
        if !self.sees(0.55) {
            return;
        }
        let trim = CARVED.trim;
        let step = |share: f32, grow: f32, paint: Paint| Step { height: share * tall, grow, paint };
        let steps = [step(-0.25, 0.08, trim), step(0.12, 0.08, trim), step(0.12, 0.0, CARVED.body), step(0.44, 0.0, trim), step(0.44, 0.07, trim), step(0.50, 0.07, trim), step(0.50, 0.13, trim), step(0.56, 0.13, trim), step(0.56, -0.05, CARVED.body), step(0.72, -0.05, trim), step(0.72, 0.04, trim), step(0.78, 0.04, trim), step(0.78, -0.12, trim), step(0.90, -0.12, trim), step(0.90, -0.06, trim), step(0.95, -0.06, trim), step(0.95, -0.20, trim), step(1.0, -0.20, trim)];
        self.stack(foot, &Outline::rectangle(Vec2::splat(0.31)), &steps, [0.7, 1.0]);
        self.knob(foot + Vec3::Y * (tall - 0.01), 0.10);
    }

    /// A tree in a round bed with a rim of stones, on grass or on a pavement.
    pub(super) fn round_bed(&mut self, middle: Vec3, radius: f32, high: f32, asset: &'static str, scale: f32, dice: &Dice) {
        let mut dice = dice.fork((middle.x * 13.0 + middle.z * 7.0).abs() as u32 + 5);
        self.plant(asset, middle + Vec3::Y * (high - 0.16), scale, dice.seed());
        for _ in 0..4 {
            let way = Vec2::from_angle(dice.range(0.0, TAU)) * dice.range(0.35, 0.75) * radius;
            self.plant(dice.pick(&["calathea", "fern", "shrub", "anthurium"]), middle + vec3(way.x, high - 0.08, way.y), dice.range(0.3, 0.5), dice.seed());
        }
        self.firm_post(middle, [1.8 * radius, high]);
        if !self.sees(0.8) {
            return;
        }
        self.drum_of(middle, radius, [-0.3, high], [0.0, TAU], 1.0, LIMESTONE);
        if self.sees(0.3) {
            self.ring_of(middle + Vec3::Y * high, [radius - 0.14, radius], [0.0, TAU], CEMENT);
            self.drum_of(middle, radius - 0.14, [high - 0.1, high], [0.0, TAU], -1.0, CEMENT);
        }
        self.ring_of(middle + Vec3::Y * (high - 0.08), [0.0, radius - 0.10], [0.0, TAU], Paint::new(look::EARTH, [98, 80, 60]));
    }
}
