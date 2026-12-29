//! The gates of the temple, of coral stone. The halves of the one to the middle court end in wings. The one behind it, to the
//! holiest court, has an arch below the face of a spirit.

use std::f32::consts::PI;

use glam::{Vec2, Vec3, vec2, vec3};

use super::stones::{ASHLAR, CEMENT, CORAL, COURSE, LAVA, around};
use crate::carving::Masonry;
use crate::dice::Dice;
use crate::home::gate;
use crate::leaf::{Door, Make};
use crate::mesh::{Kit, Outline, Paint, Step, look};
use crate::parts::{Fill, Opening, Shade, Wall};

/// The way through the arched gate: how wide and how high it is, and how thick the gate is there.
const PASSAGE: [f32; 3] = [1.8, 4.0, 2.4];
/// How wide the band of smooth stones around its arch is, and how far it stands out.
const BAND: [f32; 2] = [0.72, 0.24];
/// The way through the winged gate, and how thick its halves are.
pub(super) const WINGED: [f32; 2] = [2.4, 0.95];
/// The colours of coral stone for what the kit carves.
pub(super) const CARVED: Masonry = Masonry { body: CORAL, trim: Paint::new(look::PARAS, [138, 134, 123]).aged(0.75), foot: CORAL };

impl Kit<'_> {
    /// The gate to the holiest court. It stands on the middle of its passage, with its front towards the street.
    pub(super) fn arched_gate(&mut self, dice: &Dice) {
        let [wide, high, deep] = PASSAGE;
        let (half, back) = (0.5 * wide, 0.5 * deep);
        let trim = CARVED.trim;
        // Its middle, with the arch cut through it, up to where the tower begins.
        const MIDDLE: f32 = 2.35;
        const SHOULDER: f32 = 5.7;
        let bed = if self.near() { Paint { look: look::PARAS, ..CORAL.shaded(0.74) } } else { CORAL };
        let arch = Opening::new(MIDDLE, wide, 0.0, high, Fill::Through).arched(half);
        for (index, (from, to)) in [(vec2(-MIDDLE, -back), vec2(MIDDLE, -back)), (vec2(MIDDLE, back), vec2(-MIDDLE, back))].into_iter().enumerate() {
            self.wall(&Wall { from, to, low: 0.0, high: SHOULDER, paint: ASHLAR, shade: Shade::default(), thick: back }, &[arch]);
            let within = |x: f32, y: f32| {
                let off = vec2((x - MIDDLE).abs(), (y - high + half).max(0.0));
                off.length() < half + BAND[0] - 0.05
            };
            // The rows of blocks lie before a dark bed, but only where no band covers it.
            let out = if index == 0 { -0.006 } else { 0.006 };
            for side in [-1.0, 1.0f32] {
                let edges = [side * (half + BAND[0]), side * MIDDLE];
                let [a, b] = if (side < 0.0) == (index == 0) { [edges[1], edges[0]] } else { edges };
                self.upright(vec2(a, from.y + out), vec2(b, from.y + out), 0.0, SHOULDER, [0.7, 0.9], bed);
            }
            self.rough([from, to], [0.0, SHOULDER], CORAL, &dice.fork(20 + index as u32), &within);
            self.arch_band(half, high - half, from.y, if index == 0 { -1.0 } else { 1.0 }, dice);
        }
        for side in [-1.0, 1.0f32] {
            // Nobody walks into its piers.
            let (a, b) = (side * half, side * MIDDLE);
            self.solid(vec3(a.min(b), -0.2, -back - BAND[1]), vec3(a.max(b), SHOULDER, back + BAND[1]), false);
        }
        self.level([-MIDDLE, -back, MIDDLE, back], SHOULDER, 1.0, CORAL);

        // On each side a tower of its own, which steps back on its way up, and lower walls that lean against it.
        for side in [-1.0, 1.0f32] {
            let place = |kit: &mut Self, [x0, x1]: [f32; 2], [y0, y1]: [f32; 2], half: f32, number: u32| {
                let (a, b) = (side * x0, side * x1);
                kit.coral(vec3(a.min(b), y0, -half), vec3(a.max(b), y1, half), &dice.fork(100 + number + if side < 0.0 { 50 } else { 0 }));
            };
            place(self, [2.30, 4.00], [-0.2, 2.75], 1.12, 0);
            place(self, [2.30, 3.82], [2.95, 4.45], 1.02, 1);
            place(self, [2.30, 3.62], [4.63, 5.60], 0.94, 2);
            place(self, [4.00, 5.05], [-0.2, 2.35], 0.80, 3);
            place(self, [5.05, 5.75], [-0.2, 1.75], 0.62, 4);
            // Carved courses between them, which stand out.
            for ([x0, x1], [y0, y1], half, which) in [
                ([2.30, 4.10], [2.75, 2.95], 1.22, 0),
                ([2.30, 3.92], [4.45, 4.63], 1.12, 2),
                ([2.30, 3.74], [5.60, 5.80], 1.06, 0),
                ([4.00, 5.15], [2.35, 2.55], 0.90, 2),
                ([5.05, 5.85], [1.75, 1.92], 0.72, 0),
            ] {
                let (a, b) = (side * x0, side * x1);
                self.course(vec3(a.min(b), y0, -half), vec3(a.max(b), y1, half), which);
            }
            self.turret(vec3(side * 2.98, 5.80, 0.0), 0.60, 1.55);
            self.turret(vec3(side * 4.55, 2.55, 0.0), 0.44, 1.10);
            self.turret(vec3(side * 5.42, 1.92, 0.0), 0.32, 0.80);
        }

        // The tower in the middle, with the face of a spirit that keeps evil out, and a crown of stone petals.
        self.coral(vec3(-1.42, SHOULDER, -0.96), vec3(1.42, 7.05, 0.96), &dice.fork(7));
        self.coral(vec3(-2.36, SHOULDER, -0.72), vec3(-1.42, 6.30, 0.72), &dice.fork(8));
        self.coral(vec3(1.42, SHOULDER, -0.72), vec3(2.36, 6.30, 0.72), &dice.fork(9));
        self.course(vec3(-1.56, 7.05, -1.10), vec3(1.56, 7.27, 1.10), 2);
        self.course(vec3(-1.70, 7.27, -1.22), vec3(1.70, 7.47, 1.22), 0);
        self.coral(vec3(-1.22, 7.47, -0.80), vec3(1.22, 7.92, 0.80), &dice.fork(10));
        self.course(vec3(-1.34, 7.92, -0.92), vec3(1.34, 8.08, 0.92), 2);
        for turn in [0.0, PI] {
            let mut kit = self.at(vec3(0.0, 5.15, 0.0), turn);
            kit.boma(vec3(0.0, 0.0, -back - 0.06), 2.05);
            for side in [-1.0, 1.0f32] {
                kit.scroll(vec3(side * 1.75, 0.35, -back - 0.04), side, 0.62, trim);
            }
        }
        self.petal_crown(vec3(0.0, 8.08, 0.0), trim);
    }

    /// The band of smooth stones around the arch, on the front of the gate or on its back: courses on both sides of the passage,
    /// and wedges above it.
    fn arch_band(&mut self, half: f32, spring: f32, z: f32, way: f32, dice: &Dice) {
        let [wide, stands] = BAND;
        let front = z + way * stands;
        let steps = self.sides(18).max(6);
        // The line of its inner edge from the foot on the left over the top to the foot on the right.
        let mut line = vec![(Vec2::new(-1.0, 0.0), 0.0)];
        line.extend((0..=steps).map(|it| (Vec2::from_angle(PI * (1.0 - it as f32 / steps as f32)), spring)));
        line.push((Vec2::new(1.0, 0.0), 0.0));
        let at = |(out, y): (Vec2, f32), radius: f32, z: f32| vec3(out.x * radius, y + out.y * radius, z);
        let bed = if self.near() { Paint { look: look::PARAS, ..ASHLAR.shaded(0.72) } } else { ASHLAR };
        for pair in line.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            let outer = half + wide;
            self.face([at(a, half, front), at(b, half, front), at(b, outer, front), at(a, outer, front)], Vec3::Z * way, 0.95, bed);
            let middle = (a.0 + b.0).extend(0.0);
            for (radius, way) in [(outer, middle), (half, -middle)] {
                self.face([at(a, radius, front), at(b, radius, front), at(b, radius, z), at(a, radius, z)], way, 0.75, ASHLAR.shaded(0.94));
            }
        }
        if !self.near() {
            return;
        }
        let mut dice = dice.fork(if way < 0.0 { 61 } else { 62 });
        let mut kit = self.little();
        // Where each course begins: up one side, around the arch, and down the other one.
        let rows = (spring / COURSE).round() as usize;
        let wedges = (PI * (half + 0.4 * wide) / COURSE).round() as usize;
        let mut seams: Vec<(Vec2, f32)> = (0..rows).map(|it| (Vec2::new(-1.0, 0.0), spring * it as f32 / rows as f32)).collect();
        seams.extend((0..=wedges).map(|it| (Vec2::from_angle(PI * (1.0 - it as f32 / wedges as f32)), spring)));
        seams.extend((0..rows).rev().map(|it| (Vec2::new(1.0, 0.0), spring * it as f32 / rows as f32)));
        for (index, pair) in seams.windows(2).enumerate() {
            let (a, b) = (pair[0], pair[1]);
            // Two stones beside each other, and now and then a long one.
            let split = if index % 2 == 0 { dice.range(0.30, 0.48) } else { dice.range(0.52, 0.72) };
            let ends: &[[f32; 2]] = if dice.chance(0.12) { &[[0.0, 1.0]] } else { &[[0.0, split], [split, 1.0]] };
            for [from, to] in ends {
                let gap = dice.range(0.003, 0.007);
                let (inner, outer) = (half + wide * from + gap, half + wide * to - gap);
                let ring = [at(a, inner, front), at(b, inner, front), at(b, outer, front), at(a, outer, front)];
                let middle = 0.25 * (ring[0] + ring[1] + ring[2] + ring[3]);
                let ring = ring.map(|it| it - (it - middle).normalize_or(Vec3::ZERO) * gap);
                let sticks = dice.range(0.006, 0.020);
                kit.laid_stone(ring, Vec3::Z * way, [sticks, 0.004], ASHLAR, &mut dice);
            }
        }
    }

    /// A course of stones that stands out of a tower, with a band of carved leaves or petals on its front and its back.
    fn course(&mut self, low: Vec3, high: Vec3, which: usize) {
        // Old carving has weathered to nearly the colour of the stones around it.
        let trim = CARVED.trim.shaded(1.12).aged(0.5);
        self.block_shaded(low, high, trim, [0.7, 1.0], true);
        if self.sees(0.18) {
            let mut kit = self.little();
            let (a, b) = (vec2(low.x, low.z - 0.007), vec2(high.x, low.z - 0.007));
            kit.band(a, b, low.y, high.y, which, trim);
            let (a, b) = (vec2(high.x, high.z + 0.007), vec2(low.x, high.z + 0.007));
            kit.band(a, b, low.y, high.y, which, trim);
        }
    }

    /// The end of a wall or a tower: slabs that grow smaller, and a round stone on top of them.
    pub(super) fn turret(&mut self, foot: Vec3, half: f32, tall: f32) {
        if !self.sees(half) {
            return;
        }
        let trim = CARVED.trim;
        let mut steps = Vec::new();
        let tiers = if self.sees(0.25) { 4 } else { 2 };
        for tier in 0..tiers {
            let (from, to) = (tier as f32 / tiers as f32, (tier + 1) as f32 / tiers as f32);
            let (y0, y1) = (0.74 * tall * from, 0.74 * tall * to);
            let grow = -0.62 * half * from;
            let step = |share: f32, grow: f32| Step { height: y0 + (y1 - y0) * share, grow, paint: trim };
            steps.extend([step(0.0, grow), step(0.52, grow), step(0.52, grow + 0.13 * half), step(1.0, grow + 0.13 * half)]);
        }
        self.stack(foot, &Outline::rectangle(Vec2::splat(half)), &steps, [0.8, 1.0]);
        let (radius, low) = (0.36 * half, 0.74 * tall);
        let high = tall - low;
        let sides = self.sides(12);
        let shape = [(0.86, 0.0), (0.86, 0.12), (1.0, 0.22), (1.0, 0.72), (0.80, 0.94), (0.0, 1.0)];
        self.lathe(foot + Vec3::Y * (low - 0.01), &shape.map(|(r, y)| (r * radius, y * high)), sides, trim.shaded(0.92));
    }

    /// Petals of stone that stand side by side in three rows, with a knob above them.
    fn petal_crown(&mut self, foot: Vec3, paint: Paint) {
        if !self.near() {
            for (half, low, high) in [(vec2(1.0, 0.55), 0.0, 0.55), (vec2(0.62, 0.40), 0.55, 0.95), (vec2(0.26, 0.24), 0.95, 1.35)] {
                self.block(foot + vec3(-half.x, low, -half.y), foot + vec3(half.x, high, half.y), paint);
            }
            return;
        }
        for (row, (count, wide, tall, low, reach)) in [(7, 0.38, 0.62, 0.0, 1.05), (5, 0.36, 0.60, 0.40, 0.72), (3, 0.34, 0.56, 0.78, 0.40)].into_iter().enumerate() {
            let half = 0.62 - 0.17 * row as f32;
            self.block(foot + vec3(-reach * 0.86, low, -half * 0.8), foot + vec3(reach * 0.86, low + 0.46, half * 0.8), paint.shaded(0.85));
            for one in 0..count {
                let share = 2.0 * one as f32 / (count - 1) as f32 - 1.0;
                for way in [-1.0, 1.0f32] {
                    // Those in the middle are the tallest, and those at the ends turn outwards.
                    let place = foot + vec3(share * reach * 0.92, low, way * half * (1.0 - 0.35 * share * share));
                    let turn = share * 0.9;
                    let turn = if way > 0.0 { PI - turn } else { turn };
                    self.at(place, turn).petal([wide, tall * (1.0 - 0.28 * share.abs())], paint);
                }
            }
        }
        let sides = self.sides(14);
        let shape = [(0.24, 0.0), (0.27, 0.06), (0.17, 0.12), (0.20, 0.20), (0.24, 0.30), (0.21, 0.40), (0.12, 0.46), (0.13, 0.52), (0.0, 0.60)];
        self.lathe(foot + Vec3::Y * 1.18, &shape, sides, paint);
    }

    /// A petal of stone on its foot, which leans a little to the front, with a rib in its middle.
    fn petal(&mut self, [wide, tall]: [f32; 2], paint: Paint) {
        let outline = |v: f32| (1.0 - v.powf(2.6)).max(0.0).powf(0.62) * (0.82 + 0.40 * v);
        for (deep, way) in [(0.0, Vec3::NEG_Z), (0.13, Vec3::Z)] {
            let at = |u: f32, v: f32| {
                let across = 2.0 * u - 1.0;
                let bulge = (1.0 - across * across) * (0.05 + 0.05 * (1.0 - v)) + 0.018 * (1.0 - (across * 5.0).abs()).max(0.0);
                vec3(0.5 * wide * across * outline(v), tall * v, deep - 0.16 * v * v - if deep == 0.0 { bulge } else { 0.0 })
            };
            self.surface([6, 5], vec2(wide, tall), &at, &|_| way, 0.85, paint);
        }
        for side in [-1.0, 1.0] {
            for step in 0..5 {
                let at = |v: f32, z: f32| vec3(0.5 * wide * side * outline(v), tall * v, z - 0.16 * v * v);
                let (a, b) = (step as f32 / 5.0, (step + 1) as f32 / 5.0);
                self.face([at(a, 0.0), at(a, 0.13), at(b, 0.13), at(b, 0.0)], vec3(side, 0.3, 0.0), 0.8, paint);
            }
        }
    }

    /// A curl of stone beside the face above the arch, as wide as `size`.
    fn scroll(&mut self, middle: Vec3, side: f32, size: f32, paint: Paint) {
        if !self.sees(0.4 * size) {
            return;
        }
        let steps = self.sides(16);
        let line: Vec<Vec3> = (0..=steps)
            .map(|it| {
                let share = it as f32 / steps as f32;
                let way = Vec2::from_angle(0.4 + share * 6.6) * size * 0.5 * (1.0 - 0.80 * share);
                middle + vec3(side * way.x, way.y, -0.04 * share)
            })
            .collect();
        let radii: Vec<f32> = (0..=steps).map(|it| size * (0.115 - 0.06 * it as f32 / steps as f32)).collect();
        let sides = self.sides(8);
        self.tube(&line, &radii, sides, paint);
    }

    /// The gate to the middle court at the head of its stairs: two slabs of the same stone, as smooth as if they had been
    /// one, whose tops curl outwards like wings. It stands on the middle of its passage. `falls` is how far the ground lies
    /// lower before it.
    pub(super) fn winged_gate(&mut self, falls: f32, dice: &Dice) {
        let [passage, deep] = WINGED;
        let (half, front) = (0.5 * passage, 0.5 * deep);
        for side in [-1.0, 1.0f32] {
            // At each height how far it reaches from the passage outwards. The tip of the wing hangs over.
            const SLAB: [[f32; 3]; 19] = [
                [-1.0, 0.0, 2.10],
                [0.55, 0.0, 2.10],
                [0.55, 0.0, 1.92],
                [2.45, 0.0, 1.84],
                [2.45, 0.0, 1.98],
                [2.68, 0.0, 1.98],
                [2.68, 0.0, 1.70],
                [3.90, 0.0, 1.52],
                [3.90, 0.0, 1.62],
                [4.06, 0.0, 1.62],
                [4.06, 0.0, 1.40],
                [4.60, 0.02, 1.32],
                [4.98, 0.05, 1.40],
                [5.28, 0.11, 1.62],
                [5.52, 0.20, 1.90],
                [5.74, 0.33, 2.06],
                [5.92, 0.52, 2.05],
                [6.06, 0.80, 1.88],
                [6.12, 1.10, 1.55],
            ];
            let shape = SLAB.map(|[y, near, far]| {
                let (a, b) = (side * (half + near), side * (half + far));
                [y.max(-falls - 0.3), a.min(b), a.max(b)]
            });
            self.cut_out(&shape, [-front, front], CORAL, &dice.fork(if side < 0.0 { 1 } else { 2 }));
            self.solid(vec3(shape[0][1], -falls - 0.3, -front), vec3(shape[0][2], 2.6, front), false);
            // Flames of stone along its back.
            if self.sees(0.3) {
                for (x, y, size) in [(1.72, 2.68, 0.42), (1.46, 4.06, 0.40), (1.30, 4.72, 0.30)] {
                    let mut kit = self.little();
                    kit.leaf(vec3(side * (half + x), y, 0.0), vec2(side, 0.0), size, CARVED.trim);
                }
            }
            // Lower towers lean against it.
            let place = |kit: &mut Self, [x0, x1]: [f32; 2], [y0, y1]: [f32; 2], deep: f32, number: u32| {
                let (a, b) = (side * (half + x0), side * (half + x1));
                kit.coral(vec3(a.min(b), y0, -deep), vec3(a.max(b), y1, deep), &dice.fork(30 + number + if side < 0.0 { 10 } else { 0 }));
            };
            place(self, [2.10, 3.20], [-falls - 0.3, 2.62], 0.62, 0);
            place(self, [3.20, 4.05], [-falls - 0.3, 2.02], 0.52, 1);
            for ([x0, x1], [y0, y1], deep, which) in [([2.10, 3.30], [2.62, 2.82], 0.72, 0), ([3.20, 4.15], [2.02, 2.20], 0.62, 2)] {
                let (a, b) = (side * (half + x0), side * (half + x1));
                self.course(vec3(a.min(b), y0, -deep), vec3(a.max(b), y1, deep), which);
            }
            self.turret(vec3(side * (half + 2.66), 2.82, 0.0), 0.44, 1.30);
            self.turret(vec3(side * (half + 3.64), 2.20, 0.0), 0.36, 1.00);
        }
        // Its gate of iron bars, which spread like the rays of the sun.
        let iron = Paint::new(look::IRON, [44, 44, 46]).aged(0.5);
        self.hang_two(vec3(0.0, 0.03, 0.0), half - 0.02, 1.36, Door::new(Make::Gate(gate::SUN), iron), 0.0);
        // Its stairs, of which each lower one is wider.
        let count = (falls / 0.17).round().max(1.0) as usize;
        let rise = falls / count as f32;
        for step in 0..count {
            let wide = half + 0.34 * step as f32;
            // A little above the paving that it reaches into.
            let top = 0.006 - rise * step as f32;
            let z = -front - 0.36 * step as f32;
            let (low, high) = (vec3(-wide, -falls - 0.3, z - 0.36), vec3(wide, top, if step == 0 { front } else { z }));
            self.solid(low, high, true);
            if self.sees(0.5) {
                self.block(low, high, STEP);
            }
        }
        if !self.sees(0.5) {
            // From afar a slope.
            let far = -front - 0.36 * count as f32;
            self.face([vec3(-half, 0.0, -front), vec3(half, 0.0, -front), vec3(half + 0.3, -falls, far), vec3(-half - 0.3, -falls, far)], Vec3::Y, 0.95, STEP);
        }
    }

    /// The slim black gate behind the stage: two halves in five steps.
    pub(super) fn black_gate(&mut self, passage: f32, tall: f32) {
        for side in [-1.0, 1.0f32] {
            const HALF: [[f32; 2]; 14] = [
                [-0.10, 0.34],
                [0.10, 0.34],
                [0.10, 0.28],
                [0.34, 0.28],
                [0.34, 0.33],
                [0.39, 0.33],
                [0.39, 0.22],
                [0.56, 0.21],
                [0.56, 0.26],
                [0.61, 0.26],
                [0.61, 0.15],
                [0.78, 0.13],
                [0.78, 0.09],
                [1.00, 0.02],
            ];
            let shape = HALF.map(|[y, far]| {
                let (a, b) = (side * 0.5 * passage, side * (0.5 * passage + far * tall));
                [y * tall, a.min(b), a.max(b)]
            });
            let deep = 0.10 * tall;
            self.cut_out(&shape, [-deep, deep], Paint { look: look::CORAL, ..LAVA }, &Dice::new(if side < 0.0 { 9861 } else { 9862 }));
            self.solid(vec3(shape[0][1], -0.2, -deep), vec3(shape[0][2], 0.6 * tall, deep), false);
            if self.sees(0.3) {
                let mut kit = self.little();
                for (y, x) in [(0.39, 0.31), (0.61, 0.24), (0.78, 0.11)] {
                    kit.leaf(vec3(side * (0.5 * passage + x * tall), y * tall, 0.0), vec2(side, 0.0), 0.10 * tall, LAVA);
                }
            }
        }
    }

    /// A board of black stone with letters of gold, as it hangs on what the guardians stand on.
    pub(super) fn black_plate(&mut self, middle: Vec3, [wide, high]: [f32; 2], lines: &[&str]) {
        if !self.near() {
            return;
        }
        let mut kit = self.little();
        let granite = Paint::new(look::PAINT, [26, 27, 30]).aged(0.05).with([190, 0, 0]);
        let gold = Paint::new(look::PAINT, [206, 164, 78]).aged(0.05).with([120, 0, 0]);
        let half = 0.5 * wide;
        kit.block_shaded(middle + vec3(-half, -0.5 * high, -0.02), middle + vec3(half, 0.5 * high, 0.02), granite, [0.8, 0.9], true);
        let size = 0.86 * high / lines.len() as f32;
        for (index, line) in lines.iter().enumerate() {
            let y = middle.y + 0.5 * high - (index as f32 + 0.86) * size * 1.06;
            let at = |it: Vec2| vec3(middle.x + it.x, y + it.y, middle.z - 0.024);
            kit.centred(crate::lettering::Hand::Heavy, line, [size, 0.88 * wide], &at, Vec3::NEG_Z, gold);
        }
    }

    /// A plinth for a statue with mouldings at its foot and its head. Returns how high it is.
    pub(super) fn plinth_of(&mut self, foot: Vec3, half: f32, tall: f32) -> f32 {
        self.firm_post(foot, [2.0 * half, tall]);
        if self.sees(half) {
            let step = |height: f32, grow: f32, paint: Paint| Step { height, grow: grow * half, paint };
            let steps = [
                step(-0.4, 0.22, ASHLAR),
                step(0.13 * tall, 0.22, ASHLAR),
                step(0.13 * tall, 0.10, CARVED.trim),
                step(0.22 * tall, 0.10, CARVED.trim),
                step(0.22 * tall, 0.0, ASHLAR),
                step(0.76 * tall, 0.0, CARVED.trim),
                step(0.76 * tall, 0.10, CARVED.trim),
                step(0.85 * tall, 0.10, CARVED.trim),
                step(0.85 * tall, 0.22, ASHLAR),
                step(tall, 0.22, ASHLAR),
            ];
            self.stack(foot, &Outline::rectangle(Vec2::splat(half)), &steps, [0.7, 1.0]);
        }
        tall
    }

    /// A round knob on a square foot, for the ends of walls.
    pub(super) fn knob(&mut self, foot: Vec3, radius: f32) {
        if self.sees(2.0 * radius) {
            let sides = self.sides(12);
            let shape = [(0.75, 0.0), (0.75, 0.25), (1.0, 0.45), (1.05, 0.95), (0.80, 1.45), (0.30, 1.75), (0.0, 1.8)];
            self.lathe(foot, &shape.map(|(r, y)| (r * radius, y * radius)), sides, CEMENT);
        }
    }

    /// Stones along the edge of something round, each as long as `long`: around a pond or the stage.
    pub(super) fn kerb_ring(&mut self, middle: Vec3, [inner, outer]: [f32; 2], high: f32, paint: Paint) {
        let count = (std::f32::consts::TAU * outer / if self.near() { 0.7 } else { 2.0 }).round().max(12.0) as usize;
        for one in 0..count {
            let [a, b] = [one, one + 1].map(|it| around(std::f32::consts::TAU * it as f32 / count as f32));
            let up = Vec3::Y * high;
            self.face([middle + a * inner + up, middle + b * inner + up, middle + b * outer + up, middle + a * outer + up], Vec3::Y, 1.0, paint);
            for (radius, way) in [(outer, a + b), (inner, -a - b)] {
                self.face_shaded([middle + a * radius - up, middle + b * radius - up, middle + b * radius + up, middle + a * radius + up], way, [0.6, 0.6, 0.9, 0.9], paint);
            }
        }
    }
}

/// What the stairs of the courts are made of.
pub(super) const STEP: Paint = Paint::new(look::PARAS, [176, 171, 157]).aged(0.5);
