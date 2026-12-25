//! What belongs to everybody: temples, the halls where a neighbourhood meets,
//! and the gates of the toll road.

use glam::{Vec2, Vec3, vec2, vec3};
use studio_core::Lamp;

use crate::carving::Masonry;
use crate::dice::Dice;
use crate::layout::Lot;
use crate::mesh::{Kit, Outline, Paint, Step, look};
use crate::parts::{Fill, Opening, Shade, Wall};
use crate::roof::{Crown, Roof, Under};
use crate::style::Style;

impl Kit<'_> {
    /// The roofed gate of a temple: a tower with a door in it, wings that step
    /// down on both sides, and stairs up to the door.
    pub fn tower_gate(&mut self, tall: f32, masonry: &Masonry, door: Paint) {
        self.gate_tower(tall, 0.13 * tall, masonry, Some(door));
    }

    /// The same with a passage of any width. Without a door one walks through it
    /// on level ground.
    pub fn gate_tower(&mut self, tall: f32, passage: f32, masonry: &Masonry, door: Option<Paint>) {
        let Masonry { body, trim, foot } = *masonry;
        let (hw, hd) = (0.105 * tall + 0.5 * passage, 0.12 * tall);
        let head = 0.36 * tall;
        let sill = if door.is_some() { 0.07 * tall } else { 0.0 };
        // Two towers beside the door carry the ones above it.
        for side in [-1.0, 1.0] {
            let half = 0.5 * (hw - 0.5 * passage);
            let x = side * (0.5 * passage + half);
            self.pillar(vec3(x, 0.0, 0.0), vec2(half, hd), head + 0.05 * tall, masonry, 0.0);
            // Wings, lower ones further out.
            for (index, share) in [0.62_f32, 0.42].into_iter().enumerate() {
                let w = 0.05 * tall;
                let x = side * (hw + w * (1.0 + 2.0 * index as f32) + 0.01 * tall);
                self.pillar(vec3(x, 0.0, 0.0), vec2(w, hd * (0.8 - 0.15 * index as f32)), head * share * 1.35, masonry, head * 0.35 * share);
            }
            // Guardians on pedestals, wrapped in cloth of black and white squares.
            if self.sees(0.4) {
                let mut kit = self.at(vec3(side * (hw * 0.95), 0.0, -hd - 0.095 * tall), 0.0);
                kit.guardian(0.2 * tall, masonry);
            }
        }
        self.block_shaded(vec3(-0.5 * passage - 0.02, head * 0.86, -hd * 0.94), vec3(0.5 * passage + 0.02, head + 0.05 * tall, hd * 0.94), body, [0.75, 1.0], door.is_none());
        if let Some(door) = door {
            self.block(vec3(-0.5 * passage, -0.5, -hd * 0.9), vec3(0.5 * passage, sill, hd * 0.9), foot);
            let across = 0.5 * passage;
            for (from, to) in [(vec2(-across, -hd * 0.3), vec2(across, -hd * 0.3)), (vec2(across, hd * 0.3), vec2(-across, hd * 0.3))] {
                let opening = Opening::new(across, passage, 0.0, head * 0.86 - sill, Fill::Door(door));
                self.wall(&Wall { from, to, low: sill, high: head * 0.86, paint: door, shade: Shade::default(), thick: 0.0 }, &[opening]);
            }
            // Stairs between low walls.
            let count = (sill / 0.17).round().max(2.0);
            let run = count * 0.3;
            self.steps(0.0, passage * 1.5, -hd * 0.98, [0.0, sill], trim);
            if self.sees(0.3) {
                for side in [-1.0, 1.0] {
                    let x = side * (passage * 0.75 + 0.13);
                    self.block(vec3(x - 0.12, -0.4, -hd - run), vec3(x + 0.12, sill * 0.75, -hd), trim);
                }
            }
        }
        // The face of a spirit above the door keeps evil out.
        if self.near() {
            let (w, z) = (passage * 0.95, -hd * 0.94 - 0.02);
            let gold = Paint::new(look::PANEL, trim.colour).aged(trim.age);
            self.panel(vec2(-w, z - 0.05), vec2(w, z - 0.05), head * 0.86, head + 0.06 * tall, gold);
            for side in [-1.0, 1.0] {
                let mut kit = self.little();
                kit.leaf(vec3(side * w * 0.9, head, z), vec2(side, -0.3).normalize(), 0.07 * tall, trim);
            }
        }
        // Tier upon tier, each narrower than the one below.
        let mut low = head + 0.05 * tall;
        let mut size = 1.0;
        let mut high = 0.15 * tall;
        for tier in 0..4 {
            let half = vec2(hw * size, hd * (0.35 + 0.65 * size));
            let unit = half.y;
            let notch = if self.sees(0.3) { 1 } else { 0 };
            let outline = Outline::notched(half, vec2(half.x * 0.2, half.y * 0.18), notch);
            let step = |share: f32, grow: f32, paint: Paint| Step { height: share * high, grow: grow * unit, paint };
            let steps = [
                step(0.0, 0.10, trim),
                step(0.10, 0.10, trim),
                step(0.10, 0.0, body),
                step(0.48, 0.0, trim),
                step(0.48, 0.12, trim),
                step(0.60, 0.12, trim),
                step(0.60, 0.24, trim),
                step(0.74, 0.24, body),
                step(0.74, 0.18, trim),
                step(0.82, 0.18, trim),
                step(0.82, 0.36, trim),
                step(1.0, 0.36, trim),
            ];
            self.stack(vec3(0.0, low, 0.0), &outline, &steps, [0.8, 1.0]);
            if self.sees(0.35) {
                let reach = half + 0.3 * unit;
                let mut kit = self.little();
                for (sx, sz) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                    let at = vec3(reach.x * sx, low + high, reach.y * sz);
                    let out = vec2(sx, sz).normalize();
                    if unit > 0.6 {
                        kit.crest(at - vec3(sx, 0.0, sz) * 0.14 * unit, out, 0.62 * unit, trim);
                    } else {
                        kit.leaf(at, out, 0.75 * unit, trim);
                    }
                }
                if kit.near() {
                    for z in [-1.0, 1.0] {
                        let at = vec3(0.0, low + high * 0.95, reach.y * z);
                        if unit > 0.6 {
                            kit.crest(at, vec2(0.0, z), 0.8 * unit, trim);
                        } else {
                            kit.leaf(at, vec2(0.0, z), 0.9 * unit, trim);
                        }
                    }
                }
            }
            low += high;
            size *= 0.74;
            high *= 0.82;
            if tier == 3 {
                self.finial(vec3(0.0, low, 0.0), 0.12 * tall, trim);
            }
        }
    }

    /// A stout figure on a pedestal, with a club, a crown and a cloth around it.
    pub fn guardian(&mut self, tall: f32, masonry: &Masonry) {
        let trim = masonry.trim;
        let base = 0.38 * tall;
        let half = Vec2::splat(0.17 * tall);
        self.pedestal(half, base, masonry);
        if !self.sees(0.3 * tall) {
            return;
        }
        let s = tall * 0.62;
        let up = |y: f32| Vec3::Y * (base + y * s);
        let sides = self.sides(10);
        let squares = Paint::new(look::CLOTH, [236, 234, 228]).with([1, 0, 0]);
        self.lathe(up(0.0), &[(0.24 * s, 0.0), (0.27 * s, 0.10 * s), (0.25 * s, 0.30 * s)], sides, squares);
        self.lathe(up(0.28), &[(0.23 * s, 0.0), (0.26 * s, 0.10 * s), (0.22 * s, 0.24 * s), (0.10 * s, 0.32 * s)], sides, trim);
        self.lathe(up(0.58), &[(0.08, 0.0), (0.12, 0.05), (0.135, 0.12), (0.12, 0.19)].map(|(r, y)| (r * s, y * s)), sides, trim);
        let crown = [(0.125, 0.0), (0.155, 0.02), (0.155, 0.05), (0.115, 0.07), (0.13, 0.10), (0.085, 0.13), (0.10, 0.16), (0.055, 0.19), (0.065, 0.215), (0.02, 0.25), (0.0, 0.32)];
        self.lathe(up(0.75), &crown.map(|(r, y)| (r * s, y * s)), sides, trim);
        if self.near() {
            let mut kit = self.little();
            for side in [-1.0, 1.0] {
                let shoulder = up(0.50) + vec3(side * 0.20 * s, 0.0, 0.0);
                let hand = up(0.30) + vec3(side * 0.20 * s, 0.0, -0.24 * s);
                let elbow = up(0.34) + vec3(side * 0.34 * s, 0.0, -0.04 * s);
                kit.tube(&[shoulder, elbow, hand], &[0.075 * s, 0.065 * s, 0.05 * s], 7, trim);
                kit.lathe(up(0.68) + vec3(side * 0.16 * s, 0.0, 0.0), &[(0.0, -0.05 * s), (0.045 * s, 0.0), (0.0, 0.07 * s)], 6, trim);
            }
            let hand = up(0.30) + vec3(0.20 * s, 0.0, -0.26 * s);
            kit.tube(&[hand - Vec3::Y * 0.28 * s, hand + Vec3::Y * 0.34 * s], &[0.03 * s, 0.065 * s], 7, trim);
            for side in [-1.0, 1.0] {
                let ball = [(0.0, -0.026), (0.024, -0.012), (0.024, 0.012), (0.0, 0.026)].map(|(r, y)| (r * s, y * s));
                kit.lathe(up(0.70) + vec3(side * 0.05 * s, 0.0, -0.125 * s), &ball, 6, trim);
                kit.leaf(up(0.77) + vec3(side * 0.09 * s, 0.0, -0.10 * s), vec2(side * 0.7, -0.7), 0.13 * s, trim);
            }
            kit.lathe(up(0.665) + vec3(0.0, 0.0, -0.135 * s), &[(0.0, -0.03 * s), (0.03 * s, -0.01 * s), (0.0, 0.035 * s)], 6, trim);
        }
    }

    /// A seated giant with a club and bulging eyes, as they guard the ways to
    /// palaces and temples. Its pedestal stands on the origin.
    pub fn giant(&mut self, tall: f32, masonry: &Masonry) {
        let base = 0.32 * tall;
        self.pedestal(Vec2::splat(0.27 * tall), base, masonry);
        if !self.sees(0.4 * tall) {
            return;
        }
        let h = 0.68 * tall;
        let stone = masonry.trim.shaded(1.1);
        let sides = self.sides(14);
        let few = self.sides(10);
        let at = |x: f32, y: f32, z: f32| vec3(x * h, base + y * h, z * h);
        let turned = |profile: &[(f32, f32)]| -> Vec<(f32, f32)> { profile.iter().map(|it| (it.0 * h, it.1 * h)).collect() };
        // Hips in a cloth of black and white squares, a round belly, broad shoulders.
        let squares = Paint::new(look::CLOTH, [236, 234, 228]).with([1, 0, 0]);
        self.lathe(at(0.0, 0.0, 0.0), &turned(&[(0.27, 0.0), (0.315, 0.05), (0.30, 0.15), (0.25, 0.23)]), sides, squares);
        self.lathe(at(0.0, 0.20, -0.01), &turned(&[(0.23, 0.0), (0.275, 0.05), (0.28, 0.12), (0.24, 0.20), (0.245, 0.27), (0.235, 0.33), (0.16, 0.39), (0.09, 0.42)]), sides, stone);
        // One knee is up, the other leg lies folded.
        for (line, thick) in [
            (vec![at(-0.12, 0.11, -0.06), at(-0.21, 0.22, -0.26), at(-0.235, 0.29, -0.36), at(-0.235, 0.22, -0.40), at(-0.225, 0.04, -0.35)], vec![0.115, 0.115, 0.095, 0.085, 0.066]),
            (vec![at(-0.225, 0.035, -0.28), at(-0.235, 0.035, -0.50)], vec![0.062, 0.045]),
            (vec![at(0.12, 0.11, -0.05), at(0.24, 0.10, -0.24), at(0.27, 0.085, -0.36), at(0.24, 0.06, -0.30), at(0.10, 0.05, -0.33)], vec![0.12, 0.115, 0.09, 0.075, 0.055]),
            // Arms: one hand on the knee, the other one holds the club.
            (vec![at(-0.20, 0.555, 0.0), at(-0.335, 0.47, -0.05), at(-0.36, 0.38, -0.16), at(-0.255, 0.365, -0.33)], vec![0.078, 0.080, 0.062, 0.050]),
            (vec![at(0.20, 0.555, 0.0), at(0.345, 0.47, -0.04), at(0.385, 0.38, -0.12), at(0.325, 0.43, -0.27)], vec![0.078, 0.080, 0.062, 0.052]),
            (vec![at(0.33, 0.30, -0.33), at(0.33, 0.60, -0.265), at(0.335, 0.84, -0.21), at(0.335, 0.90, -0.195)], vec![0.026, 0.042, 0.075, 0.03]),
        ] {
            let thick: Vec<f32> = thick.iter().map(|it| it * h).collect();
            self.tube(&line, &thick, few, stone);
        }
        let ball = |kit: &mut Self, middle: Vec3, r: f32| {
            let shape = [(0.0, -1.0), (0.62, -0.78), (0.95, -0.32), (0.95, 0.32), (0.62, 0.78), (0.0, 1.0)];
            kit.lathe(middle, &shape.map(|(a, b)| (a * r * h, b * r * h)), few, stone);
        };
        for (x, y, z, r) in [(-0.21, 0.555, 0.0, 0.088), (0.21, 0.555, 0.0, 0.088), (-0.25, 0.365, -0.34, 0.056), (0.33, 0.43, -0.285, 0.060), (0.0, 0.725, -0.02, 0.142)] {
            ball(self, at(x, y, z), r);
        }
        // Long hair falls down its back.
        self.tube(&[at(0.0, 0.80, 0.07), at(0.0, 0.64, 0.155), at(0.0, 0.42, 0.20), at(0.0, 0.26, 0.24)], &[0.11 * h, 0.14 * h, 0.12 * h, 0.05 * h], few, stone.shaded(0.9));
        self.at(at(0.0, 0.645, -0.085), 0.0).face_of_stone(0.50 * h, stone, stone.shaded(1.12));
        // A crown in tiers, with leaves around it, and a heavy necklace.
        let crown = [(0.140, 0.0), (0.168, 0.015), (0.168, 0.042), (0.125, 0.055), (0.142, 0.085), (0.095, 0.105), (0.112, 0.132), (0.068, 0.150), (0.080, 0.172), (0.034, 0.195), (0.040, 0.212), (0.0, 0.262)];
        self.lathe(at(0.0, 0.805, -0.01), &turned(&crown), sides, stone);
        if self.sees(0.3) {
            for leaf in 0..9 {
                let angle = (-190.0 + 25.0 * leaf as f32).to_radians();
                let way = Vec2::from_angle(angle);
                let place = at(0.15 * way.x, 0.825, -0.01 + 0.15 * way.y);
                self.leaf(place, way, (0.13 - 0.004 * (leaf as f32 - 4.0).abs()) * h, stone);
            }
            for (y, r, thick) in [(0.585, 0.165, 0.026), (0.545, 0.215, 0.020)] {
                let ring: Vec<Vec3> = (0..=14).map(|it| {
                    let way = Vec2::from_angle(it as f32 / 14.0 * std::f32::consts::TAU);
                    at(way.x * r, y - 0.035 * (0.5 - 0.5 * way.y), -0.01 + way.y * r)
                }).collect();
                self.tube(&ring, &[thick * h], self.sides(7), stone.shaded(1.12));
            }
            for (x, y, z, r) in [(-0.335, 0.47, -0.05, 0.088), (0.345, 0.47, -0.04, 0.088)] {
                let ring: Vec<Vec3> = (0..=10).map(|it| {
                    let way = Vec2::from_angle(it as f32 / 10.0 * std::f32::consts::TAU) * r;
                    at(x + way.x, y - 0.4 * way.x.abs(), z + way.y)
                }).collect();
                self.tube(&ring, &[0.018 * h], self.sides(6), stone.shaded(1.12));
            }
        }
    }

    /// A tall tower with a drum in it that calls people together.
    fn drum_tower(&mut self, tall: f32, masonry: &Masonry, style: &Style) {
        let half = Vec2::splat(0.15 * tall);
        let base = 0.52 * tall;
        self.pedestal(half * 1.15, base * 0.45, masonry);
        self.at(vec3(0.0, base * 0.45, 0.0), 0.0).pedestal(half, base * 0.55, masonry);
        let room = 0.2 * tall;
        for (x, z) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
            let foot = vec3(x * half.x * 0.85, base, z * half.y * 0.85);
            self.post(foot, vec3(0.13, room, 0.13), style.wood);
        }
        if self.sees(0.4) {
            let wood = Paint::new(look::WOOD, [128, 84, 50]);
            let middle = vec3(0.0, base + room * 0.18, 0.0);
            self.tube(&[middle, middle + Vec3::Y * room * 0.72], &[0.17, 0.17], self.sides(10), wood);
        }
        let reach = half + 0.55;
        let cover = style.roof;
        let first = base + room;
        let rise = reach.x * 0.55;
        let neck = half * 0.5;
        self.skirt(reach, neck, first, rise, 0.16, cover, style.soffit);
        self.block(vec3(-neck.x, first + rise - 0.05, -neck.y), vec3(neck.x, first + rise + 0.45, neck.y), style.wood);
        let upper = neck + 0.6;
        self.hip(&Roof {
            middle: Vec2::ZERO,
            half: upper,
            eaves: first + rise + 0.45,
            rise: upper.x * 1.1,
            cover,
            thick: 0.14,
            under: Under::Soffit(neck, style.soffit),
            board: style.board,
            ridge: style.ridge,
            crown: Some(Crown { paint: style.crown, finial: 0.8, horns: 0.5 }),
        });
    }

    /// A pole of bamboo that bows over the street, with leaves and an offering
    /// at its tip, as at every house for the great feast.
    pub fn festive_pole(&mut self, foot: Vec3, tall: f32, dice: &mut Dice) {
        if !self.sees(0.9) {
            return;
        }
        let bamboo = Paint::new(look::LEAF, [196, 178, 96]);
        let steps = if self.near() { 12 } else { 6 };
        let lean = dice.range(0.85, 1.1);
        let line: Vec<Vec3> = (0..=steps)
            .map(|step| {
                let t = step as f32 / steps as f32;
                // Straight at first, then it bows down under the weight of its tip.
                let out = lean * 2.6 * t.powi(3) * tall / 8.0;
                let up = tall * (t - 0.30 * t.powi(4));
                foot + vec3(0.0, up, -out)
            })
            .collect();
        let radii: Vec<f32> = (0..=steps).map(|step| 0.055 * (1.0 - 0.85 * step as f32 / steps as f32)).collect();
        let mut kit = self.little();
        let sides = if kit.near() { 6 } else { 3 };
        kit.tube(&line, &radii, sides, bamboo);
        let leaves = [[206, 190, 110], [224, 214, 150], [150, 160, 70], [236, 226, 180]];
        let count = if kit.near() { 26 } else { 8 };
        for leaf in 0..count {
            let t = 0.24 + 0.72 * leaf as f32 / count as f32;
            let at = t * steps as f32;
            let index = (at as usize).min(steps - 1);
            let place = line[index].lerp(line[index + 1], at - index as f32);
            let out = Vec2::from_angle(dice.range(0.0, std::f32::consts::TAU)) * dice.range(0.28, 0.5);
            let drop = dice.range(0.4, 0.75);
            let paint = Paint::new(look::LEAF, dice.pick(&leaves));
            let wide = 0.07;
            let aside = vec3(-out.y, 0.0, out.x).normalize() * wide;
            let mid = place + vec3(out.x, -0.05, out.y);
            let tip = place + vec3(out.x * 1.5, -drop, out.y * 1.5);
            for way in [1.0, -1.0] {
                kit.face([place - aside * 0.4, place + aside * 0.4, mid + aside, mid - aside], Vec3::Y * way, 0.9, paint);
                kit.tri([mid - aside, mid + aside, tip], vec3(out.x, 0.3, out.y) * way, 0.9, paint);
            }
        }
        // The offering that swings from its tip, and the little altar at its foot.
        let tip = line[steps];
        let gold = Paint::new(look::LEAF, [232, 210, 120]);
        kit.lathe(tip - Vec3::Y * 1.15, &[(0.0, 0.0), (0.10, 0.18), (0.20, 0.42), (0.06, 0.50), (0.14, 0.72), (0.02, 1.1)], 6, gold);
        let mat = Paint::new(look::BAMBOO, [196, 170, 110]);
        kit.block_shaded(foot + vec3(-0.18, 1.0, 0.08), foot + vec3(0.18, 1.42, 0.38), mat, [0.8, 1.0], true);
    }
}

/// A temple in two courts: a split gate to the first, a tower gate to the
/// second, where the shrines and the towers of roofs stand.
pub fn temple(kit: &mut Kit<'_>, lot: &Lot) {
    let dice = Dice::new(lot.seed);
    let mut plan = dice.fork(2);
    let style = Style::new(&dice.fork(1), &lot.manner, true);
    // Temples are red and grey, whatever the houses around them are.
    let brick = plan.chance(0.7);
    let paras = Paint::new(look::PARAS, plan.pick(&[[138, 134, 124], [124, 122, 114]])).aged(0.75);
    let masonry = Masonry {
        body: if brick { Paint::new(look::BRICK, plan.pick(&[[172, 90, 62], [160, 82, 58]])).aged(0.6) } else { paras.shaded(1.06) },
        trim: paras,
        foot: Paint::new(look::ROCK, [92, 90, 86]).aged(0.7),
    };
    let (half, depth) = (0.5 * lot.width, lot.depth);
    let grass = Paint::new(look::LAWN, [104, 126, 66]);
    kit.yard(lot, grass);
    let stone = Paint::new(look::PAVERS, [142, 136, 126]).aged(0.7);
    let high = 2.0;
    let front = 0.7;
    let court = 0.36 * depth;
    let tall = plan.range(7.0, 8.6);
    let passage = 2.0;
    let wing = 0.5 * passage + tall * 0.34 + 0.3;
    kit.compound_wall(vec2(-half + 0.2, front), vec2(-wing, front), high, &masonry, true);
    kit.compound_wall(vec2(wing, front), vec2(half - 0.2, front), high, &masonry, true);
    kit.at(vec3(0.0, 0.0, front + 0.3), 0.0).split_gate(passage, tall, &masonry);
    kit.ramp(lot, -1.2, 1.2);
    let edge = half - 0.2;
    for (from, to) in [(vec2(edge, front), vec2(edge, depth - 0.2)), (vec2(edge, depth - 0.2), vec2(-edge, depth - 0.2)), (vec2(-edge, depth - 0.2), vec2(-edge, front))] {
        kit.compound_wall(from, to, high, &masonry, true);
    }
    kit.level([-1.4, front, 1.4, court], 0.03, 0.95, stone);

    // The outer court: a drum tower in one corner, and open halls.
    let side = plan.sign();
    let tower = (0.24 * lot.width).min(6.0);
    kit.at(vec3(side * (half - tower * 0.55), 0.0, front + tower * 0.6), 0.0).drum_tower(plan.range(7.5, 9.0), &masonry, &style);
    let hall = vec2((0.3 * lot.width).clamp(5.0, 10.0), (0.34 * court).clamp(3.6, 6.0));
    let mut halls = style;
    halls.masonry = masonry;
    let turn = if side > 0.0 { -std::f32::consts::FRAC_PI_2 } else { std::f32::consts::FRAC_PI_2 };
    kit.at(vec3(-side * (half - 0.9 - 0.5 * hall.y), 0.0, 0.5 * (front + court) + 0.3), turn).open_pavilion(&mut dice.fork(3), vec2(hall.x.min(court * 0.62), hall.y), &halls, true);

    // The wall between the courts, with the tower gate and two small doors.
    let gate_tall = plan.range(8.2, 10.0);
    let gate = 0.34 * gate_tall;
    kit.compound_wall(vec2(-edge, court), vec2(-gate, court), high + 0.2, &masonry, true);
    kit.compound_wall(vec2(gate, court), vec2(edge, court), high + 0.2, &masonry, true);
    let mut door = style.door;
    door.colour = plan.pick(&[[140, 44, 34], [120, 74, 40]]);
    kit.at(vec3(0.0, 0.0, court), 0.0).tower_gate(gate_tall, &masonry, door);

    // The inner court.
    let (z0, z1) = (court + 1.5, depth - 1.2);
    kit.level([-1.4, court, 1.4, z1 - 4.0], 0.03, 0.95, stone);
    let row = z1 - 2.6;
    kit.level([-half + 1.2, row - 2.6, half - 1.2, z1], 0.05, 0.95, stone);
    let mut gods = dice.fork(5);
    let towers = gods.pick(&[[7, 5], [5, 3], [9, 5], [11, 7]]);
    let main = gods.range(2.0, 2.5);
    kit.at(vec3(-0.17 * lot.width, 0.0, row), 0.0).meru(towers[0], main, &masonry);
    kit.at(vec3(0.17 * lot.width, 0.0, row), 0.0).meru(towers[1], main * 0.9, &masonry);
    kit.at(vec3(0.0, 0.0, row + 0.2), 0.0).throne(gods.range(3.6, 4.6), &masonry);
    let step = 2.3;
    let mut x = 0.17 * lot.width + 3.0;
    while x < half - 1.6 {
        for side in [-1.0, 1.0] {
            let scale = gods.range(0.95, 1.25);
            let cloth = gods.chance(0.7);
            kit.at(vec3(side * x, 0.0, row + 0.2), 0.0).shrine(&mut gods, &masonry, scale, cloth);
        }
        x += step;
    }
    for (index, z) in [(0, 0.35), (1, 0.62)] {
        let z = z0 + (row - 3.0 - z0) * z;
        for side in [-1.0, 1.0] {
            let turn = if side > 0.0 { std::f32::consts::FRAC_PI_2 } else { -std::f32::consts::FRAC_PI_2 };
            if index == 0 && half > 10.0 {
                let size = vec2(4.6, 3.8);
                kit.at(vec3(side * (half - 0.8 - 0.5 * size.y), 0.0, z), turn).open_pavilion(&mut dice.fork(8 + index), size, &halls, false);
            } else {
                let scale = gods.range(0.95, 1.2);
                kit.at(vec3(side * (half - 1.6), 0.0, z + 0.8), turn).shrine(&mut gods, &masonry, scale, true);
            }
        }
    }
    for side in [-1.0, 1.0] {
        kit.parasol(vec3(side * 1.9, 0.0, row - 1.3), &mut gods);
        kit.parasol(vec3(side * 2.2, 0.0, court - 1.6), &mut gods);
        if gods.chance(0.8) {
            kit.festive_pole(vec3(side * (wing + 0.5), 0.0, front - 0.2), gods.range(7.5, 9.0), &mut gods);
        }
    }
    kit.hook(vec3(-edge, high, front));
    let mut green = dice.fork(9);
    for (x, z, asset, scale) in [
        (0.72, 0.13, "slim_tree", 0.7),
        (-0.7, 0.30, "coconut_palm", 0.95),
        (0.62, 0.30, "round_tree", 0.55),
        (0.30, 0.50, "slim_tree", 0.5),
        (-0.36, 0.55, "slim_tree", 0.5),
        (0.4, 0.22, "calathea", 1.2),
        (-0.4, 0.2, "calathea", 1.2),
    ] {
        let luck = green.seed();
        kit.plant(asset, vec3(x * half * -side, -0.03, z * depth), scale * green.range(0.9, 1.1), luck);
    }
}

/// The hall of a neighbourhood: a wide roof on many pillars, open to the street,
/// with a drum tower beside it.
pub fn hall(kit: &mut Kit<'_>, lot: &Lot) {
    let dice = Dice::new(lot.seed);
    let mut plan = dice.fork(2);
    let style = Style::new(&dice.fork(1), &lot.manner, true);
    let masonry = &style.masonry;
    let (half, depth) = (0.5 * lot.width, lot.depth);
    kit.yard(lot, Paint::new(look::PAVERS, [154, 146, 134]).aged(0.5));
    let front = 0.35;
    let gate = 1.6;
    if !lot.in_park {
        kit.fence_in(lot, 1.8, masonry);
        kit.compound_wall(vec2(-half + 0.1, front), vec2(-gate - 1.5, front), 1.1, masonry, true);
        kit.compound_wall(vec2(gate + 1.5, front), vec2(half - 0.1, front), 1.1, masonry, true);
    }
    kit.at(vec3(0.0, 0.0, front + 0.2), 0.0).split_gate(gate * 2.0, 4.2, masonry);
    kit.ramp(lot, -1.6, 1.6);
    let side = plan.sign();
    let tower = 2.0;
    kit.at(vec3(side * (half - tower), 0.0, front + tower + 0.4), 0.0).drum_tower(plan.range(8.0, 9.5), masonry, &style);

    let z0 = 5.4_f32.min(0.3 * depth);
    let deep = (depth - z0 - 1.0).clamp(7.0, 16.0);
    let (x0, x1) = (-half + 1.2, half - 1.2);
    let long = x1 - x0;
    let floor = 0.6;
    kit.block(vec3(x0, -0.5, z0), vec3(x1, floor - 0.01, z0 + deep), masonry.foot);
    kit.level([x0 - 0.04, z0 - 0.04, x1 + 0.04, z0 + deep], floor, 0.62, style.floor);
    kit.steps(0.0, long * 0.6, z0, [0.0, floor], masonry.trim);
    let tall = 3.9;
    let eaves = floor + tall;
    let bays = (long / 3.8).round().max(2.0) as usize;
    let rows = (deep / 4.2).round().max(1.0) as usize;
    for i in 0..=bays {
        for j in 0..=rows {
            if i != 0 && i != bays && j != 0 && j != rows {
                continue;
            }
            let at = vec3(x0 + 0.35 + (long - 0.7) * i as f32 / bays as f32, floor, z0 + 0.35 + (deep - 0.7) * j as f32 / rows as f32);
            kit.pillar(at, Vec2::splat(0.24), tall - 0.2, masonry, 0.0);
        }
    }
    kit.block_shaded(vec3(x0 + 0.05, eaves - 0.35, z0 + 0.1), vec3(x1 - 0.05, eaves, z0 + 0.5), style.trim, [0.6, 0.8], true);
    // A stage with a carved wall at the back.
    let back = z0 + deep - 0.5;
    let wall = Wall { from: vec2(x0 + 0.4, back), to: vec2(x1 - 0.4, back), low: floor, high: eaves, paint: masonry.body, shade: Shade { ground: Some(floor), eaves: Some(eaves) }, thick: 0.1 };
    kit.wall(&wall, &[]);
    kit.wall(&Wall { from: wall.to + vec2(0.0, 0.2), to: wall.from + vec2(0.0, 0.2), ..wall }, &[]);
    kit.block(vec3(-long * 0.3, floor, back - 2.6), vec3(long * 0.3, floor + 0.55, back), style.floor);
    if kit.sees(0.5) {
        kit.panel(vec2(-long * 0.22, back - 0.02), vec2(long * 0.22, back - 0.02), floor + 0.9, eaves - 0.6, Paint { colour: [176, 136, 66], ..masonry.trim });
    }
    let walls = vec2(0.5 * long, 0.5 * deep);
    let over = walls + 1.1;
    let neck = walls * 0.5;
    let rise = (over.min_element() - neck.min_element()) * 0.62;
    let mut roof = kit.at(vec3(0.0, 0.0, z0 + 0.5 * deep), 0.0);
    roof.skirt(over, neck, eaves, rise, 0.12, style.roof, style.soffit);
    roof.walls([-neck.x, -neck.y, neck.x, neck.y], [eaves + rise - 0.1, eaves + rise + 0.8], style.trim, Shade::default(), [&[], &[], &[], &[]]);
    let upper = neck + 0.8;
    roof.hip(&Roof {
        middle: Vec2::ZERO,
        half: upper,
        eaves: eaves + rise + 0.8,
        rise: upper.min_element() * 0.75,
        cover: style.roof,
        thick: 0.08,
        under: Under::Soffit(neck, style.soffit),
        board: style.board,
        ridge: style.ridge,
        crown: Some(Crown { paint: style.crown, finial: 1.1, horns: 0.85 }),
    });
    for (x, z) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
        roof.horn(vec3(over.x * x, eaves + 0.06, over.y * z), vec2(x, z).normalize(), 0.85, style.crown);
    }
    kit.sign(vec3(0.0, eaves - 0.75, z0 + 0.1), 3.6, 46, false);
    let mut extras = dice.fork(6);
    kit.at(vec3(-side * (half - 1.4), 0.0, 1.9), 0.0).shrine(&mut dice.fork(7), masonry, 1.1, true);
    for x in [-1.0, 1.0] {
        kit.festive_pole(vec3(x * (gate + 2.2), 0.0, 0.05), extras.range(6.5, 8.0), &mut extras);
    }
    kit.hook(vec3(x1 - 0.3, eaves - 0.4, z0));
    crate::home::garden(kit, &mut extras, [-half + 1.0, 1.4, half - 1.0, z0 - 1.6], 3);
}

/// A roof over the lanes of a highway, with a booth on an island between every
/// two of them. The road runs through it from front to back.
pub fn toll_gate(kit: &mut Kit<'_>, lot: &Lot) {
    let dice = Dice::new(lot.seed);
    let style = Style::new(&dice.fork(1), &lot.manner, true);
    let half = 0.5 * lot.width;
    let middle = 0.5 * lot.depth;
    let paras = Paint::new(look::PARAS, [150, 146, 136]).aged(0.3);
    let masonry = Masonry { body: Paint::new(look::BRICK, [172, 90, 62]).aged(0.3), trim: paras, foot: paras };
    let white = Paint::new(look::PLASTER, [222, 218, 208]).aged(0.2);
    // The road lies at the height of the lot, and the islands stand on it. It
    // may rise or fall a little on the way through.
    let grade = ((lot.level - lot.street) / middle).clamp(-0.1, 0.1);
    let road = |z: f32| (z - middle) * grade;
    let clear = 5.6;
    let lanes = 4;
    let lane = 3.6;
    for island in 0..=lanes {
        let x = (island as f32 - 0.5 * lanes as f32) * (lane + 1.3);
        if x.abs() > half - 0.8 {
            continue;
        }
        let concrete = Paint::new(look::CONCRETE, [170, 166, 158]);
        for part in 0..4 {
            let z = middle - 6.0 + 3.0 * part as f32;
            let rise = road(z + 1.5);
            kit.block(vec3(x - 0.65, rise - 0.35, z), vec3(x + 0.65, rise + 0.2, z + 3.0), concrete);
        }
        for z in [-3.2, 3.2] {
            let foot = road(middle + z) + 0.12;
            kit.pillar(vec3(x, foot, middle + z), Vec2::splat(0.32), clear - 0.1 - foot, &masonry, 0.0);
        }
        if island < lanes {
            // Tubes below the roof, over the middle of each lane.
            kit.glows(Lamp { haze: 0.0, ..Lamp::new(vec3(x + 0.5 * (lane + 1.3), clear - 0.2, middle), Lamp::WHITE * 9.0, 13.0) });
        }
        let outer = island == 0 || island == lanes;
        if !outer && kit.sees(0.5) {
            // A booth with windows all around.
            let frame = Paint::new(look::JOINERY, [210, 208, 200]);
            let window = |long: f32| [Opening::new(0.5 * long, long - 0.3, 0.95, 1.05, Fill::Window { frame, panes: [2, 1] })];
            kit.walls([x - 0.6, middle - 1.2, x + 0.6, middle + 1.2], [0.2, 2.7], white, Shade { ground: Some(0.2), eaves: Some(2.8) }, [&window(1.2), &window(2.4), &window(1.2), &window(2.4)]);
            kit.block_shaded(vec3(x - 0.75, 2.7, middle - 1.35), vec3(x + 0.75, 2.85, middle + 1.35), white, [0.7, 1.0], true);
        }
        if kit.near() {
            let mut kit = kit.little();
            let yellow = Paint::new(look::PAINT, [222, 178, 40]).with([80, 0, 0]);
            let black = Paint::new(look::PAINT, [34, 34, 36]).with([60, 0, 0]);
            for ring in 0..4 {
                let z = middle - 5.8 + 0.001 * ring as f32;
                let rise = road(z);
                let paint = if ring % 2 == 0 { yellow } else { black };
                kit.block(vec3(x - 0.45, rise + 0.2 + 0.22 * ring as f32, z - 0.2), vec3(x + 0.45, rise + 0.42 + 0.22 * ring as f32, z + 0.1), paint);
            }
            if island < lanes {
                // A barrier over the lane.
                let pivot = vec3(x + 0.5, 1.05, middle - 2.2);
                kit.post(vec3(x + 0.45, 0.2, middle - 2.2), vec3(0.3, 1.0, 0.3), yellow);
                for part in 0..6 {
                    let from = pivot + Vec3::X * (0.5 * part as f32);
                    let paint = if part % 2 == 0 { Paint::new(look::PAINT, [200, 36, 32]).with([90, 0, 0]) } else { white };
                    kit.beam(from, from + Vec3::X * 0.5, 0.05, 0.1, paint);
                }
            }
        }
    }
    let walls = vec2(half - 0.8, 4.2);
    let low = clear;
    kit.block_shaded(vec3(-walls.x, low, middle - walls.y), vec3(walls.x, low + 0.9, middle + walls.y), white, [0.5, 0.9], true);
    if kit.near() {
        for z in [-1.0, 1.0] {
            let z = middle + z * (walls.y + 0.012);
            let ends = if z < middle { [vec2(-walls.x, z), vec2(walls.x, z)] } else { [vec2(walls.x, z), vec2(-walls.x, z)] };
            kit.band(ends[0], ends[1], low + 0.12, low + 0.78, 0, paras);
        }
    }
    let over = walls + 1.2;
    let neck = vec2(walls.x * 0.72, 1.6);
    let rise = 1.7;
    let mut roof = kit.at(vec3(0.0, 0.0, middle), 0.0);
    roof.skirt(over, neck, low + 0.9, rise, 0.12, style.roof, style.soffit);
    roof.walls([-neck.x, -neck.y, neck.x, neck.y], [low + 0.9 + rise - 0.1, low + 1.7 + rise], white, Shade::default(), [&[], &[], &[], &[]]);
    let upper = neck + 0.9;
    roof.hip(&Roof {
        middle: Vec2::ZERO,
        half: upper,
        eaves: low + 1.7 + rise,
        rise: upper.y * 0.85,
        cover: style.roof,
        thick: 0.08,
        under: Under::Soffit(neck, style.soffit),
        board: style.board,
        ridge: style.ridge,
        crown: Some(Crown { paint: style.crown, finial: 1.4, horns: 1.1 }),
    });
    for (x, z) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
        roof.horn(vec3(over.x * x, low + 0.96, over.y * z), vec2(x, z).normalize(), 1.1, style.crown);
    }
}
