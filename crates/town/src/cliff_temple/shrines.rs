//! What stands in the holiest court: the meru with its three roofs of black palm fibre, the shrines beside it, a throne of black
//! stone, and what is put up before them on every day of the year: cloth, parasols, and lamps.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use glam::{Vec2, Vec3, vec2, vec3};

use super::stones::LAVA;
use crate::dice::Dice;
use crate::mesh::{Detail, Kit, Outline, Paint, Step, look};

/// Fibre of the sugar palm. It is black, and gets greyer in the sun.
pub(super) const IJUK: Paint = Paint::new(look::THATCH, [56, 53, 50]).aged(0.45);
/// Fired clay, as the caps on such roofs are.
pub(super) const CLAY: Paint = Paint::new(look::PARAS, [172, 98, 68]).aged(0.4);
pub(super) const DARK_WOOD: Paint = Paint::new(look::WOOD, [82, 58, 42]);
const RED_WOOD: Paint = Paint::new(look::WOOD, [142, 52, 38]);
pub(super) const GOLD: Paint = Paint::new(look::PAINT, [190, 148, 66]).aged(0.1).with([120, 0, 0]);
/// Red cloth with flowers of gold thread.
const BROCADE: Paint = Paint::new(look::CLOTH, [138, 24, 32]).with([5, 0, 0]);
pub(super) const YELLOW: Paint = Paint::new(look::CLOTH, [232, 176, 34]);
pub(super) const WHITE: Paint = Paint::new(look::CLOTH, [232, 229, 218]);
pub(super) const CHEQUERED: Paint = Paint::new(look::CLOTH, [236, 234, 228]).with([1, 0, 0]);

/// How far a square with round corners reaches in some direction, if its sides are 1 away from its middle.
fn squarish(angle: f32) -> Vec2 {
    const ROUND: f32 = 5.0;
    let way = Vec2::from_angle(angle);
    way / (way.x.abs().powf(ROUND) + way.y.abs().powf(ROUND)).powf(1.0 / ROUND)
}

impl Kit<'_> {
    /// A roof of palm fibre, as thick and as round as a cushion. `half` is how far its eaves are from the middle, and `neck`
    /// how far that is where it ends at the top. `foot` lies at the height of its eaves. Returns the height of its neck.
    pub(super) fn ijuk(&mut self, foot: Vec3, half: Vec2, neck: f32, rise: f32, thick: f32, dice: &Dice) -> f32 {
        let parts = match self.detail {
            Detail::Near => [44, 15],
            Detail::Middle => [24, 9],
            Detail::Far => [12, 6],
            Detail::Distant => [8, 4],
        };
        // From the neck down over the bulge, around its thick edge, and back to the walls below.
        let edge = 0.74;
        let mut dice = dice.fork(3);
        let shift = [dice.range(0.0, TAU), dice.range(0.0, TAU)];
        let near = self.near();
        let least = half.min_element();
        let line = |v: f32| -> Vec2 {
            if v < edge {
                let share = FRAC_PI_2 * v / edge;
                vec2(neck + (least - neck) * share.sin().powf(1.12), rise * share.cos().powf(0.90))
            } else {
                let share = (v - edge) / (1.0 - edge);
                let angle = 0.35 * PI - share * 1.15 * PI;
                let radius = 0.5 * thick;
                vec2(least - radius + radius * angle.cos() * 1.05 - 0.25 * thick * share * share, -radius + radius * angle.sin() - 0.1 * thick * share)
            }
        };
        let at = |u: f32, v: f32| {
            let angle = u * TAU + 0.25 * PI;
            let it = line(v);
            let out = squarish(angle);
            // Nobody cuts it quite even.
            let uneven = if near { 0.012 * least * ((angle * 7.0 + shift[0]).sin() + 0.7 * (angle * 17.0 + shift[1]).sin()) * v } else { 0.0 };
            let reach = vec2(it.x + half.x - least, it.x + half.y - least) * out;
            let share = if v < edge { v / edge } else { 1.0 };
            let reach = reach.lerp(out * it.x, 1.0 - share);
            foot + vec3(reach.x, it.y + 0.6 * uneven, reach.y) + vec3(out.x, 0.0, out.y) * uneven
        };
        let long = (rise * rise + (least - neck) * (least - neck)).sqrt() + 1.2 * thick;
        let middle = foot - Vec3::Y * 0.6 * least;
        self.surface(parts, vec2(4.0 * (half.x + half.y), long), &at, &|it| it - middle, 0.86, IJUK);
        // Below it one sees the boards on which it lies.
        if self.sees(1.2) {
            let ring: Vec<Vec3> = (0..parts[0]).map(|it| at(it as f32 / parts[0] as f32, 1.0)).collect();
            self.fan(&ring, Vec3::NEG_Y, 0.45, DARK_WOOD);
        }
        if near {
            // Ends of it hang out of its edge everywhere.
            let count = (6.6 * (half.x + half.y) / 0.045) as usize;
            let mut kit = self.little();
            for one in 0..count {
                let (u, v) = ((one as f32 + dice.unit()) / count as f32, dice.range(0.83, 0.95));
                let from = at(u, v);
                let angle = u * TAU + 0.25 * PI;
                let out = vec3(angle.cos(), 0.0, angle.sin());
                let aside = vec3(-angle.sin(), 0.0, angle.cos()) * dice.range(0.006, 0.016);
                let tip = from - Vec3::Y * dice.range(0.05, 0.16) + out * dice.range(-0.01, 0.03) + aside * dice.range(-2.0, 2.0);
                kit.tri([from - aside, from + aside, tip], out, 0.7, IJUK.shaded(dice.range(0.75, 1.15)));
            }
        }
        foot.y + rise
    }

    /// The cap of fired clay or stone on such a roof.
    pub(super) fn cap(&mut self, foot: Vec3, size: f32, paint: Paint) {
        let sides = self.sides(14);
        let shape = [(1.05, -0.12), (1.05, 0.10), (0.86, 0.16), (0.74, 0.52), (0.80, 0.60), (0.80, 0.72), (0.52, 0.86), (0.36, 1.02), (0.40, 1.16), (0.24, 1.40), (0.0, 1.52)];
        self.lathe(foot, &shape.map(|(r, y)| (r * size, y * size)), sides, paint);
    }

    /// The chamber of a shrine: posts, and walls of red lattice between frames of gold.
    fn chamber(&mut self, foot: Vec3, half: Vec2, tall: f32) {
        self.block_shaded(foot - vec3(half.x, 0.0, half.y), foot + vec3(half.x, tall, half.y), RED_WOOD, [0.55, 0.4], false);
        if !self.sees(0.3) {
            return;
        }
        let mut kit = self.little();
        for turn in 0..4 {
            let (across, deep) = if turn % 2 == 0 { (half.x, half.y) } else { (half.y, half.x) };
            let mut kit = kit.at(foot, turn as f32 * FRAC_PI_2);
            let z = -deep;
            let count = (2.0 * across / 0.8).round().max(2.0) as usize;
            let wide = 2.0 * across / count as f32;
            // The one at its end belongs to the next side.
            for post in 0..count {
                let x = -across + wide * post as f32;
                kit.block_shaded(vec3(x - 0.05, 0.0, z - 0.05), vec3(x + 0.05, tall, z + 0.03), DARK_WOOD, [0.7, 0.5], false);
                if kit.near() {
                    for y in [0.14, 0.5 * tall, tall - 0.20] {
                        kit.block_shaded(vec3(x - 0.062, y, z - 0.062), vec3(x + 0.062, y + 0.06, z - 0.01), GOLD, [0.8, 0.8], true);
                    }
                }
            }
            for y in [0.0, tall - 0.14] {
                kit.block_shaded(vec3(-across, y, z - 0.04), vec3(across, y + 0.12, z + 0.02), GOLD.shaded(0.86), [0.75, 0.6], true);
            }
            if kit.near() {
                // A lattice of slats that cross each other, before a dark red ground.
                for bay in 0..count {
                    let (x0, x1) = (-across + wide * bay as f32 + 0.05, -across + wide * (bay + 1) as f32 - 0.05);
                    let (y0, y1) = (0.12, tall - 0.14);
                    let cells = ((x1 - x0) / 0.17).round().max(1.0);
                    let pitch = (x1 - x0) / cells;
                    let rows = ((y1 - y0) / pitch).round().max(1.0);
                    let rise = (y1 - y0) / rows;
                    for line in 0..(cells + rows) as usize {
                        for lean in [-1.0, 1.0f32] {
                            // From where it enters the field to where it leaves it, counted in cells.
                            let line = line as f32 + 0.5;
                            let (a, b) = ((line - rows).max(0.0), line.min(cells));
                            let place = |s: f32| {
                                let x = if lean > 0.0 { x0 + s * pitch } else { x1 - s * pitch };
                                vec3(x, y0 + (line - s) * rise, z - 0.012 - if lean > 0.0 { 0.008 } else { 0.0 })
                            };
                            kit.beam(place(a), place(b), 0.012, 0.022, RED_WOOD.shaded(1.25));
                        }
                    }
                }
            }
        }
    }

    /// Cloth of red and gold around something square, from one height to another, with a hem below.
    pub(super) fn wrapped(&mut self, foot: Vec3, half: Vec2, [low, high]: [f32; 2], cloth: Paint) {
        if !self.sees(0.5) {
            return;
        }
        let half = half + 0.012;
        let at = [vec2(-half.x, -half.y), vec2(half.x, -half.y), vec2(half.x, half.y), vec2(-half.x, half.y)].map(|it| it + vec2(foot.x, foot.z));
        for side in 0..4 {
            let (from, to) = (at[side], at[(side + 1) % 4]);
            self.upright(from, to, foot.y + low + 0.10, foot.y + high, [0.75, 0.95], cloth);
            let out = crate::mesh::out_of(from, to) * 0.006;
            self.upright(from + out, to + out, foot.y + low, foot.y + low + 0.10, [0.7, 0.75], YELLOW.shaded(0.9));
        }
    }

    /// A tower of black roofs over a shrine for the mountain and its goddess. It stands on the ground at the origin, and is
    /// about 9 m tall.
    pub(super) fn black_meru(&mut self, dice: &Dice) {
        const BASE: f32 = 1.6;
        self.plinth_of(Vec3::ZERO, 2.05, BASE);
        self.wrapped(Vec3::ZERO, Vec2::splat(2.05), [0.42, 1.16], BROCADE);
        // Stairs up to its door.
        self.steps(0.0, 1.3, -2.48, [0.0, 1.1], LAVA.shaded(1.4));
        let chamber = Vec2::splat(1.42);
        self.chamber(Vec3::Y * BASE, chamber, 1.75);
        self.solid(vec3(-1.45, BASE, -1.45), vec3(1.45, BASE + 1.8, 1.45), false);
        // A door of carved gold in the middle of its front.
        if self.sees(0.4) {
            let gold = Paint::new(look::PANEL, [196, 150, 62]);
            let mut kit = self.little();
            kit.block_shaded(vec3(-0.44, BASE, -1.56), vec3(0.44, BASE + 1.52, -1.41), DARK_WOOD, [0.7, 0.6], true);
            for side in [-1.0, 1.0f32] {
                let (a, b) = (side * 0.03, side * 0.38);
                kit.panel(vec2(a.min(b), -1.572), vec2(a.max(b), -1.572), BASE + 0.08, BASE + 1.42, gold);
            }
        }
        let mut eaves = BASE + 2.00;
        let tiers = [(3.10, 1.05, 1.62, 0.46, 0.86, 0.72), (1.88, 0.72, 0.78, 0.38, 0.62, 0.34), (1.52, 0.20, 1.18, 0.34, 0.0, 0.0)];
        for (tier, (half, neck, rise, thick, box_half, box_tall)) in tiers.into_iter().enumerate() {
            let top = self.ijuk(Vec3::Y * eaves, Vec2::splat(half), neck, rise, thick, &dice.fork(tier as u32));
            if box_tall > 0.0 {
                self.windowed(Vec3::Y * (top - 0.12), box_half, box_tall + 0.12);
                eaves = top + box_tall + 0.12;
            } else {
                self.cap(Vec3::Y * (top - 0.03), 0.23, CLAY);
            }
        }
    }

    /// The dark box of wood that carries the next roof, with small carved windows.
    fn windowed(&mut self, foot: Vec3, half: f32, tall: f32) {
        self.block_shaded(foot - vec3(half, 0.0, half), foot + vec3(half, tall + 0.2, half), DARK_WOOD, [0.7, 0.45], false);
        if !self.sees(0.3) {
            return;
        }
        let mut kit = self.little();
        for turn in 0..4 {
            let mut kit = kit.at(foot, turn as f32 * FRAC_PI_2);
            let count = (2.0 * half / 0.42).round() as usize;
            let wide = 2.0 * half / count as f32;
            for bay in 0..count {
                let x = -half + wide * bay as f32;
                let (low, high) = (0.14, tall - 0.04);
                kit.panel(vec2(x + 0.07, -half - 0.008), vec2(x + wide - 0.07, -half - 0.008), low, high, Paint::new(look::PANEL, [116, 84, 60]));
                kit.block_shaded(vec3(x - 0.03, 0.0, -half - 0.035), vec3(x + 0.03, tall, -half), DARK_WOOD.shaded(0.8), [0.7, 0.5], false);
            }
            kit.block_shaded(vec3(-half - 0.06, 0.0, -half - 0.06), vec3(half + 0.06, 0.09, -half), DARK_WOOD.shaded(1.2), [0.8, 0.6], true);
        }
    }

    /// A smaller shrine with one round roof of palm fibre.
    pub(super) fn black_shrine(&mut self, size: f32, cap: Paint, dice: &Dice) {
        let base = 1.25 * size;
        let half = 0.86 * size;
        self.plinth_of(Vec3::ZERO, half, base);
        self.wrapped(Vec3::ZERO, Vec2::splat(half), [0.28 * base, 0.74 * base], BROCADE);
        let tall = 1.12 * size;
        self.chamber(Vec3::Y * base, Vec2::splat(0.62 * size), tall);
        self.solid(vec3(-0.65 * size, base, -0.65 * size), vec3(0.65 * size, base + tall, 0.65 * size), false);
        let top = self.ijuk(Vec3::Y * (base + tall + 0.14 * size), Vec2::splat(1.34 * size), 0.20 * size, 1.30 * size, 0.30 * size, dice);
        self.cap(Vec3::Y * (top - 0.03), 0.21 * size, cap);
    }

    /// A tower of black stone in tiers that grow smaller, with an ear at each corner: the seat of a god under the open sky.
    pub(super) fn black_throne(&mut self, tall: f32) {
        let half = 0.27 * tall;
        let base = 0.34 * tall;
        self.plinth_of(Vec3::ZERO, half, base);
        self.wrapped(Vec3::ZERO, Vec2::splat(half), [0.24 * base, 0.78 * base], BROCADE);
        let mut low = base;
        let mut reach = 0.92 * half;
        for tier in 0..5 {
            let high = tall * [0.13, 0.115, 0.10, 0.09, 0.075][tier];
            let step = |share: f32, grow: f32| Step { height: share * high, grow: grow * reach, paint: LAVA };
            let steps = [step(0.0, -0.16), step(0.40, -0.16), step(0.40, -0.04), step(0.56, -0.04), step(0.56, 0.12), step(0.86, 0.12), step(0.86, 0.04), step(1.0, 0.04)];
            self.stack(Vec3::Y * low, &Outline::rectangle(Vec2::splat(reach)), &steps, [0.75, 1.0]);
            low += high;
            if self.sees(0.3) {
                let mut kit = self.little();
                for (x, z) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0f32)] {
                    let at = vec3(x * reach * 1.06, low - 0.14 * high, z * reach * 1.06);
                    kit.leaf(at, vec2(x, z).normalize(), 0.62 * high, LAVA);
                }
            }
            reach *= 0.79;
        }
        let sides = self.sides(14);
        let r = 0.86 * reach;
        self.lathe(Vec3::Y * (low - 0.01), &[(r, 0.0), (1.12 * r, 0.35 * r), (1.0 * r, 0.9 * r), (0.62 * r, 1.15 * r), (0.72 * r, 1.45 * r), (0.55 * r, 2.0 * r), (0.0, 2.4 * r)], sides, LAVA);
        self.solid(vec3(-0.8 * half, base, -0.8 * half), vec3(0.8 * half, tall, 0.8 * half), false);
    }

    /// A parasol with a fringe for the gods, or for whoever dances for them.
    pub(super) fn fringed(&mut self, foot: Vec3, tall: f32, radius: f32, cloth: Paint) {
        self.firm_post(foot, [0.08, tall]);
        if !self.sees(0.8) {
            return;
        }
        let top = foot + Vec3::Y * tall;
        let sides = self.round(20).max(8);
        let mut kit = self.little();
        let few = kit.sides(8);
        kit.tube(&[foot - Vec3::Y * 0.1, top], &[0.024, 0.018], few, DARK_WOOD);
        let drop = 0.42 * radius;
        kit.lathe(top - Vec3::Y * drop, &[(radius, 0.0), (0.97 * radius, 0.05 * radius), (0.55 * radius, 0.28 * radius), (0.10 * radius, 0.41 * radius), (0.0, 0.43 * radius)], sides, cloth);
        // The cloth hangs down around it, with a trim of gold and threads below that.
        let hem = [(1.0, 0.0, -0.15, cloth), (1.004, -0.15, -0.18, GOLD.shaded(1.1)), (0.996, -0.18, -0.30, cloth.shaded(0.88))];
        for (grow, high, low, paint) in hem {
            kit.lathe(top - Vec3::Y * drop, &[(grow * radius, low * radius), (grow * radius, high * radius)], sides, paint);
        }
        if kit.near() {
            // Ribs of bamboo below it, and a knob of gold on top.
            for rib in 0..12 {
                let way = Vec2::from_angle(rib as f32 / 12.0 * TAU);
                let out = vec3(way.x, 0.0, way.y);
                kit.beam(top - Vec3::Y * 0.05, top - Vec3::Y * (drop + 0.015) + out * radius * 0.97, 0.008, 0.012, DARK_WOOD);
            }
        }
        kit.finial(top - Vec3::Y * 0.02, 0.20, GOLD);
    }

    /// A long flag on a pole of bamboo whose tip hangs over, as they stand beside gates on days of feast.
    pub(super) fn banner(&mut self, foot: Vec3, tall: f32, cloth: Paint) {
        self.firm_post(foot, [0.08, 2.0]);
        if !self.sees(0.5) {
            return;
        }
        let mut kit = self.little();
        let sides = kit.sides(8);
        let bamboo = Paint::new(look::BAMBOO, [188, 168, 112]);
        let line = |share: f32| foot + vec3(0.0, tall * (share - 0.10 * share * share), -0.95 * share.powi(5) * tall * 0.22);
        let places: Vec<Vec3> = (0..=8).map(|it| line(it as f32 / 8.0)).collect();
        kit.tube(&places, &[0.034, 0.03, 0.028, 0.025, 0.022, 0.018, 0.014, 0.010, 0.006], sides, bamboo);
        // The cloth is narrow, longest at the pole, and ends in a point.
        let steps = 10;
        for step in 0..steps {
            let [a, b] = [step, step + 1].map(|it| it as f32 / steps as f32);
            let wide = |share: f32| 0.46 * (1.0 - share).powf(0.55) + 0.02;
            let at = |share: f32, out: f32| {
                let along = 0.18 + 0.72 * share;
                line(along) + vec3(0.03 + out, 0.0, 0.05 * (share * 9.0).sin() * out)
            };
            let places = [at(a, 0.0), at(a, wide(a)), at(b, wide(b)), at(b, 0.0)];
            kit.face(places, Vec3::NEG_Z, 0.95, cloth);
        }
    }

    /// The table of stone in front of the shrines, where offerings are put down.
    pub(super) fn altar(&mut self, half: Vec2, tall: f32, dice: &Dice) {
        let step = |height: f32, grow: f32, paint: Paint| Step { height, grow, paint };
        let stone = LAVA.shaded(1.35);
        self.solid(vec3(-half.x, -0.1, -half.y), vec3(half.x, tall, half.y), true);
        self.stack(Vec3::ZERO, &Outline::rectangle(half), &[step(-0.3, 0.12, stone), step(0.12, 0.12, stone), step(0.12, 0.0, stone), step(tall - 0.12, 0.0, stone), step(tall - 0.12, 0.10, stone), step(tall, 0.10, stone)], [0.7, 1.0]);
        self.wrapped(Vec3::ZERO, half + 0.10, [tall - 0.46, tall - 0.004], YELLOW);
        for one in 0..5 {
            let x = (one as f32 - 2.0) * 0.38 * half.x;
            self.canang(vec3(x, tall + 0.004, -0.4 * half.y), 1 + one % 2, &dice.fork(one as u32));
        }
    }
}
