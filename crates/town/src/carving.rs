//! Balinese ornaments: finials, horns, stacked pillars, gates that are split or
//! roofed, shrines, and the walls between them.

use glam::{Vec2, Vec3, vec2, vec3};

use crate::dice::Dice;
use crate::leaf::{Door, Make};
use crate::mesh::{Detail, Kit, Outline, Paint, Step, look};
use crate::parts::{Fill, Opening, Shade, Wall};
use crate::roof::{Crown, Roof, Under};

/// What the masonry of a compound is made of.
#[derive(Clone, Copy, Debug)]
pub struct Masonry {
    /// The plain parts between the mouldings.
    pub body: Paint,
    /// Mouldings and ornaments.
    pub trim: Paint,
    /// The foot, down to the ground.
    pub foot: Paint,
}

/// Which bands the carved picture holds: from its top to its bottom, as shares
/// of the picture. They match town.rs of studio-assets.
pub const BANDS: [(f32, f32); 4] = [(0.0, 0.40), (0.40, 0.60), (0.60, 0.80), (0.80, 1.0)];
/// How many metres of a band the picture covers from side to side, for each
/// metre of its own height.
const BAND_WIDTH: f32 = 1.0;

impl Kit<'_> {
    /// What stands on the end of a ridge: a vase between leaves, with a point.
    pub fn finial(&mut self, foot: Vec3, tall: f32, paint: Paint) {
        if tall < 0.05 || !self.sees(tall) {
            return;
        }
        let profile = [
            (0.26, 0.0),
            (0.30, 0.06),
            (0.18, 0.13),
            (0.20, 0.18),
            (0.27, 0.30),
            (0.24, 0.40),
            (0.10, 0.48),
            (0.15, 0.54),
            (0.13, 0.62),
            (0.05, 0.70),
            (0.045, 0.86),
            (0.0, 1.0),
        ];
        let few = [(0.28, 0.0), (0.18, 0.13), (0.26, 0.32), (0.08, 0.5), (0.13, 0.58), (0.0, 1.0)];
        let sides = self.sides(8);
        let mut kit = self.little();
        if kit.near() {
            kit.lathe(foot, &profile.map(|(r, y)| (r * tall, y * tall)), sides, paint);
            for quarter in 0..4 {
                let angle = quarter as f32 * std::f32::consts::FRAC_PI_2 + std::f32::consts::FRAC_PI_4;
                let out = Vec2::from_angle(angle);
                let from = foot + vec3(out.x, 0.0, out.y) * 0.18 * tall + Vec3::Y * 0.08 * tall;
                kit.leaf(from, out, 0.42 * tall, paint);
            }
        } else {
            kit.lathe(foot, &few.map(|(r, y)| (r * tall, y * tall)), sides, paint);
        }
    }

    /// A small leaf that bends up and outwards, as on every corner of a temple.
    pub fn leaf(&mut self, from: Vec3, out: Vec2, size: f32, paint: Paint) {
        self.broad_leaf(from, out, size, 1.0, paint);
    }

    /// The same, so many times as wide and as thick.
    fn broad_leaf(&mut self, from: Vec3, out: Vec2, size: f32, broad: f32, paint: Paint) {
        let out = vec3(out.x, 0.0, out.y);
        let aside = vec3(-out.z, 0.0, out.x);
        // Its spine, and how wide and how thick it is there.
        let spine = [(0.0, 0.0, 0.30, 0.10), (0.30, 0.22, 0.26, 0.09), (0.46, 0.58, 0.15, 0.06), (0.40, 0.95, 0.0, 0.0)];
        let at = |index: usize| {
            let (x, y, _, _) = spine[index];
            from + (out * x + Vec3::Y * y) * size
        };
        for index in 0..3 {
            let (a, b) = (at(index), at(index + 1));
            let along = (b - a).normalize_or(Vec3::Y);
            let face = aside.cross(along).normalize_or(out);
            let face = if face.dot(out) < 0.0 { -face } else { face };
            let (wa, ta) = (spine[index].2 * size * broad, spine[index].3 * size * broad);
            let (wb, tb) = (spine[index + 1].2 * size * broad, spine[index + 1].3 * size * broad);
            // Two faces that meet in a ridge in front, and a flat back.
            let (fa, fb) = (a + face * ta, b + face * tb);
            for side in [-1.0, 1.0] {
                let edge = [a + aside * wa * side * 0.5, b + aside * wb * side * 0.5];
                self.face([edge[0], fa, fb, edge[1]], face + aside * side * 0.8, 0.9, paint);
            }
            let back = [
                a - aside * wa * 0.5,
                a + aside * wa * 0.5,
                b + aside * wb * 0.5,
                b - aside * wb * 0.5,
            ];
            self.face(back, -face, 0.7, paint);
        }
    }

    /// A stout ornament of three leaves on a small foot, for the corners of large
    /// gates.
    pub fn crest(&mut self, from: Vec3, out: Vec2, size: f32, paint: Paint) {
        let aside = vec2(-out.y, out.x);
        self.post(from - Vec3::Y * 0.04 * size, vec3(0.62, 0.22, 0.62) * size, paint);
        let foot = from + Vec3::Y * 0.14 * size;
        let lobes: &[(f32, f32, f32)] = if self.near() {
            &[(0.0, 0.92, 1.9), (0.34, 0.62, 1.6), (-0.34, 0.62, 1.6)]
        } else {
            &[(0.0, 0.92, 1.9)]
        };
        for &(shift, tall, wide) in lobes {
            let way = (out + aside * shift * 1.6).normalize();
            let place = foot + vec3(aside.x, 0.0, aside.y) * shift * 0.5 * size + vec3(out.x, 0.0, out.y) * 0.08 * size;
            self.broad_leaf(place, way, tall * size, wide, paint);
        }
    }

    /// The tail of a scorpion at the end of a hip: it runs on outwards, curls up,
    /// and carries leaves on its back.
    pub fn horn(&mut self, from: Vec3, out: Vec2, size: f32, paint: Paint) {
        let out = vec3(out.x, 0.0, out.y);
        let aside = vec3(-out.z, 0.0, out.x);
        let line = [
            (-0.55, 0.30, 0.20),
            (-0.15, 0.10, 0.24),
            (0.22, 0.02, 0.23),
            (0.52, 0.12, 0.19),
            (0.72, 0.38, 0.14),
            (0.72, 0.70, 0.09),
            (0.54, 0.90, 0.05),
        ];
        let few = [line[0], line[2], line[4], line[6]];
        let line: &[(f32, f32, f32)] = if self.near() { &line } else { &few };
        let at = |it: &(f32, f32, f32)| from + (out * it.0 + Vec3::Y * it.1) * size;
        let mut kit = self.little();
        for pair in line.windows(2) {
            let (a, b) = (at(&pair[0]), at(&pair[1]));
            let along = (b - a).normalize_or(out);
            let up = aside.cross(along).normalize_or(Vec3::Y);
            let up = if up.dot(Vec3::Y - out * 0.6) < 0.0 { -up } else { up };
            let (wa, wb) = (pair[0].2 * size * 0.5, pair[1].2 * size * 0.5);
            let ring = |at: Vec3, w: f32| [at - aside * w * 0.6, at - aside * w * 0.6 + up * w * 1.3, at + aside * w * 0.6 + up * w * 1.3, at + aside * w * 0.6];
            let (one, two) = (ring(a, wa), ring(b, wb));
            for side in 0..4 {
                let next = (side + 1) % 4;
                let way = [-aside, up, aside, -up][side];
                kit.face([one[side], one[next], two[next], two[side]], way, 0.9, paint);
            }
        }
        if kit.near() {
            // Leaves along its back.
            for (index, scale) in [(1, 0.36), (2, 0.40), (3, 0.36), (4, 0.28)] {
                let foot = at(&line[index]) + Vec3::Y * line[index].2 * size * 0.55;
                let lean = (out * 0.35).normalize_or(Vec3::X);
                kit.leaf(foot, vec2(lean.x, lean.z) * -1.0, scale * size, paint);
            }
        }
    }

    /// A band of carving on a wall, from edge to edge, and `high` metres tall.
    pub fn band(&mut self, from: Vec2, to: Vec2, low: f32, high: f32, which: usize, paint: Paint) {
        let (top, bottom) = BANDS[which % BANDS.len()];
        let long = from.distance(to);
        // As many whole repeats as fit best.
        let tall = (high - low) / (bottom - top);
        let across = (long / (tall * BAND_WIDTH)).max(0.05);
        let carved = Paint {
            look: look::CARVED,
            ..paint
        };
        self.picture(from, to, low, high, [0.0, top, across, bottom], carved);
    }

    /// A carved panel on a wall, from one edge to the other.
    pub fn panel(&mut self, from: Vec2, to: Vec2, low: f32, high: f32, paint: Paint) {
        let carved = Paint {
            look: look::PANEL,
            ..paint
        };
        // Tall panels show it more than once.
        let count = ((high - low) / from.distance(to)).round().max(1.0);
        self.picture(from, to, low, high, [0.0, 0.0, 1.0, count], carved);
    }

    /// A pillar of masonry with a moulded foot and head, and perhaps a small
    /// roof of steps on top. It stands on the middle of its foot. Returns its height.
    pub fn pillar(&mut self, foot: Vec3, half: Vec2, tall: f32, masonry: &Masonry, cap: f32) -> f32 {
        let Masonry { body, trim, foot: base } = *masonry;
        if !self.sees(4.0 * half.min_element()) {
            let reach = vec3(half.x, 0.0, half.y);
            self.solid(foot - reach, foot + reach + Vec3::Y * tall, true);
            return tall;
        }
        let unit = (half.min_element() * 2.0).min(0.5 * tall);
        let step = |height: f32, grow: f32, paint: Paint| Step { height, grow: grow * unit, paint };
        let outline = Outline::rectangle(half);
        if !self.sees(0.12) || tall < 0.8 {
            let steps = [step(-0.6, 0.06, base), step(0.0, 0.06, trim), step(0.16 * unit, 0.0, body), step(tall - 0.3 * unit, 0.0, trim), step(tall - 0.3 * unit, 0.12, trim), step(tall, 0.12, trim)];
            self.stack(foot, &outline, &steps, [0.7, 1.0]);
        } else {
            let head = tall - 0.62 * unit;
            let steps = [
                step(-0.6, 0.16, base),
                step(0.10 * unit, 0.16, trim),
                step(0.10 * unit, 0.10, trim),
                step(0.20 * unit, 0.10, trim),
                step(0.20 * unit, 0.13, trim),
                step(0.27 * unit, 0.13, trim),
                step(0.27 * unit, 0.05, trim),
                step(0.40 * unit, 0.05, trim),
                step(0.40 * unit, 0.0, body),
                step(head, 0.0, trim),
                step(head, 0.05, trim),
                step(head + 0.12 * unit, 0.05, trim),
                step(head + 0.12 * unit, 0.12, trim),
                step(head + 0.22 * unit, 0.12, body),
                step(head + 0.22 * unit, 0.08, body),
                step(head + 0.32 * unit, 0.08, trim),
                step(head + 0.32 * unit, 0.18, trim),
                step(head + 0.46 * unit, 0.18, trim),
                step(head + 0.46 * unit, 0.22, trim),
                step(tall, 0.22, trim),
            ];
            self.stack(foot, &outline, &steps, [0.65, 1.0]);
            if self.near() {
                // A carved field on the front of the shaft, and leaves on the corners.
                let field = half.x * 0.62;
                let (low, high) = (0.55 * unit, head - 0.15 * unit);
                let front = foot.z - half.y - 0.012;
                if high - low > 0.3 && field > 0.08 {
                    self.panel(vec2(foot.x - field, front), vec2(foot.x + field, front), foot.y + low, foot.y + high, trim);
                }
                let reach = half + 0.2 * unit;
                let mut kit = self.little();
                for (sx, sz) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                    let at = foot + vec3(reach.x * sx, tall, reach.y * sz);
                    kit.leaf(at - vec3(sx, 0.0, sz) * 0.05 * unit, vec2(sx, sz).normalize(), 0.42 * unit, trim);
                }
            }
        }
        if cap > 0.05 {
            return tall + self.steeple(foot + Vec3::Y * tall, half, cap, masonry);
        }
        tall
    }

    /// A small roof of stone in steps, each narrower than the one below it.
    pub fn steeple(&mut self, foot: Vec3, half: Vec2, tall: f32, masonry: &Masonry) -> f32 {
        let Masonry { body, trim, .. } = *masonry;
        if self.detail >= Detail::Far {
            if self.sees(1.2 * tall) {
                self.post(foot, vec3(1.4 * half.x, 0.7 * tall, 1.4 * half.y), trim);
            }
            return tall;
        }
        let tiers = if self.near() { 4 } else { 2 };
        let shrink = if tiers == 4 { 0.74 } else { 0.6 };
        let mut low = 0.0;
        let mut size = 0.88;
        let mut high = tall * if tiers == 4 { 0.27 } else { 0.42 };
        for tier in 0..tiers {
            let outline = Outline::rectangle(half * size);
            let unit = half.min_element() * 2.0 * size;
            let step = |height: f32, grow: f32, paint: Paint| Step { height, grow: grow * unit, paint };
            let steps = [
                step(0.0, 0.06, trim),
                step(high * 0.14, 0.06, trim),
                step(high * 0.14, 0.0, body),
                step(high * 0.48, 0.0, trim),
                step(high * 0.48, 0.07, trim),
                step(high * 0.62, 0.07, trim),
                step(high * 0.62, 0.15, trim),
                step(high * 0.80, 0.15, trim),
                step(high * 0.80, 0.21, trim),
                step(high, 0.18, trim),
            ];
            let foot = foot + Vec3::Y * low;
            self.stack(foot, &outline, &steps, [0.8, 1.0]);
            if self.near() {
                let reach = half * size + 0.13 * unit;
                let mut kit = self.little();
                for (sx, sz) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                    let at = foot + vec3(reach.x * sx, high, reach.y * sz);
                    kit.leaf(at, vec2(sx, sz).normalize(), (0.42 * unit).min(0.9 * high), trim);
                }
                for z in [-1.0, 1.0] {
                    // One in the middle of each long side, where the eye goes first.
                    let at = foot + vec3(0.0, high * 0.7, reach.y * z);
                    kit.leaf(at, vec2(0.0, z), (0.55 * unit).min(high), trim);
                }
            }
            low += high;
            if tier + 1 < tiers {
                size *= shrink;
                high *= 0.80;
            }
        }
        let point = tall * 0.30;
        self.finial(foot + Vec3::Y * low, point, trim);
        low + point
    }

    /// Half of a split gate: a tower that steps back on its outer side, while the
    /// side towards the passage is one smooth cut. It stands to the right of `x`.
    fn half_gate(&mut self, x: f32, wide: f32, deep: f32, tall: f32, masonry: &Masonry) {
        let Masonry { body, trim, foot } = *masonry;
        let tiers = if self.sees(0.4) { 6 } else { 4 };
        let mut low = -0.6;
        let mut size = 1.0;
        let mut high = tall * 0.30 + 0.6;
        for tier in 0..tiers {
            let last = tier + 1 == tiers;
            let half = vec2(0.5 * wide * size, 0.5 * deep * (0.35 + 0.65 * size));
            let outline = Outline::cut(half, x);
            let unit = 0.5 * wide * size.max(0.35);
            let step = |height: f32, grow: f32, paint: Paint| Step { height, grow: grow * unit, paint };
            let start = if tier == 0 { 0.6 } else { 0.0 };
            let up = |share: f32| start + (high - start) * share;
            let mut steps = Vec::new();
            if tier == 0 {
                steps.extend([
                    step(0.0, 0.20, foot),
                    step(up(0.10), 0.20, trim),
                    step(up(0.10), 0.13, trim),
                    step(up(0.17), 0.13, trim),
                    step(up(0.17), 0.05, trim),
                    step(up(0.23), 0.05, trim),
                ]);
            }
            steps.extend([
                step(up(if tier == 0 { 0.23 } else { 0.0 }), 0.0, body),
                step(up(0.62), 0.0, trim),
                step(up(0.62), 0.06, trim),
                step(up(0.72), 0.06, trim),
                step(up(0.72), 0.13, trim),
                step(up(0.82), 0.13, body),
                step(up(0.82), 0.10, body),
                step(up(0.88), 0.10, trim),
                step(up(0.88), 0.20, trim),
                step(up(1.0), 0.20, trim),
            ]);
            self.stack(vec3(0.0, low, 0.0), &outline, &steps, [0.75, 1.0]);
            if self.near() && tier < 3 {
                let (from, to) = (x + 0.10 * unit, x + 2.0 * half.x - 0.10 * unit);
                let (a, b) = (low + up(if tier == 0 { 0.27 } else { 0.08 }), low + up(0.56));
                for z in [-1.0, 1.0] {
                    let z = z * (half.y + 0.012);
                    let ends = if z < 0.0 { [vec2(from, z), vec2(to, z)] } else { [vec2(to, z), vec2(from, z)] };
                    self.panel(ends[0], ends[1], a, b, trim);
                }
            }
            if self.sees(0.22 * unit) {
                let reach = vec2(x + 2.0 * half.x + 0.17 * unit, half.y + 0.17 * unit);
                let top = low + high;
                let mut kit = self.little();
                for z in [-1.0, 1.0] {
                    let at = vec3(reach.x, top, reach.y * z);
                    kit.leaf(at, vec2(0.8, 0.6 * z), 0.62 * unit, trim);
                }
            }
            low += high;
            if last {
                self.finial(vec3(x + half.x * 0.7, low, 0.0), 0.10 * tall, trim);
            }
            size *= 0.74;
            high = tall * 0.70 * 0.26 * 0.86_f32.powi(tier);
        }
    }

    /// A split gate, the way into a temple or a grand house, as if a tower had
    /// been cut in two and pulled apart. It stands on the origin.
    pub fn split_gate(&mut self, passage: f32, tall: f32, masonry: &Masonry) {
        let wide = tall * 0.34;
        let deep = tall * 0.24;
        for side in [-1.0, 1.0] {
            self.facing(side).half_gate(0.5 * passage, wide, deep, tall, masonry);
        }
        self.steps(0.0, passage + 0.5, 0.2, [-0.35, 0.02], masonry.trim);
    }

    /// The gate of a home: two pillars, carved doors between them, and a roof on
    /// top. It stands on the origin, with its front towards the street.
    pub fn house_gate(&mut self, dice: &mut Dice, masonry: &Masonry, door: Paint, cover: GateRoof, open: bool) -> f32 {
        let passage = dice.range(1.0, 1.25);
        let high = dice.range(2.15, 2.4);
        let floor = 0.12;
        if open {
            self.hang_two(Vec3::Y * floor, 0.5 * passage - 0.022, high - floor, Door::new(Make::Wood, door), 0.0);
        }
        if !self.sees(1.5) {
            return 3.4;
        }
        let half = vec2(dice.range(0.26, 0.36), dice.range(0.30, 0.42));
        let tall = high + dice.range(0.25, 0.4);
        for side in [-1.0, 1.0] {
            let x = side * (0.5 * passage + half.x);
            self.pillar(vec3(x, 0.0, 0.0), half, tall, masonry, 0.0);
            if dice.fork(3).chance(0.6) {
                // A niche for offerings on either side.
                let x = side * (0.5 * passage + 2.0 * half.x + 0.34);
                self.niche(vec3(x, 0.0, -0.25), dice.fork(4).range(0.9, 1.2), masonry);
            }
        }
        // The lintel with its carved band, and the doors set back between the pillars.
        let across = 0.5 * passage + 0.02;
        let Masonry { body, trim, .. } = *masonry;
        self.block(vec3(-across, high, -half.y * 0.8), vec3(across, tall, half.y * 0.8), body);
        if self.near() {
            self.band(vec2(-across, -half.y * 0.8 - 0.012), vec2(across, -half.y * 0.8 - 0.012), high + 0.02, tall - 0.02, 0, trim);
        }
        self.block(vec3(-across, -0.5, -half.y * 0.9), vec3(across, floor, half.y * 0.9), trim);
        let leaves = Opening::new(across, 2.0 * across, 0.0, high - floor, Fill::Door(door));
        if !open {
            for (from, to) in [(vec2(-across, 0.0), vec2(across, 0.0)), (vec2(across, 0.05), vec2(-across, 0.05))] {
                let wall = Wall { from, to, low: floor, high, paint: door, shade: Shade::default(), thick: 0.0 };
                self.wall(&wall, &[leaves]);
            }
        }
        self.steps(0.0, passage + 0.5, -half.y * 0.9, [-0.2, floor], trim);
        let reach = 0.5 * passage + 2.0 * half.x;
        match cover {
            GateRoof::Covered(cover, ridge, crown) => {
                let slab = [-reach * 0.98, reach * 0.98];
                self.block_shaded(vec3(slab[0], tall, -half.y), vec3(slab[1], tall + 0.12, half.y), trim, [0.6, 0.8], true);
                let eaves = tall + 0.12;
                let size = vec2(reach + 0.28, half.y + 0.42);
                let thick = if cover.look == look::THATCH { 0.2 } else { 0.05 };
                self.hip(&Roof {
                    middle: Vec2::ZERO,
                    half: size,
                    eaves: eaves + if thick > 0.1 { 0.2 } else { 0.0 },
                    rise: size.y * dice.range(0.95, 1.25),
                    cover,
                    thick,
                    under: Under::Soffit(vec2(reach, half.y), Paint::new(look::WOOD, [104, 72, 46])),
                    board: Paint::new(look::WOOD, [92, 60, 38]),
                    ridge,
                    crown: Some(Crown { paint: crown, finial: 0.42, horns: 0.34 }),
                }) + 0.4
            }
            GateRoof::Stone => {
                let size = vec2(reach * 0.96, half.y);
                tall + self.steeple(vec3(0.0, tall, 0.0), size, dice.range(1.3, 1.9), masonry)
            }
        }
    }

    /// A small shrine beside a gate, for the daily offerings.
    pub fn niche(&mut self, foot: Vec3, tall: f32, masonry: &Masonry) {
        self.firm_post(foot, [0.34, tall + 0.5]);
        if !self.sees(0.4) {
            return;
        }
        // A hair narrower than the pillars of the walls beside it.
        self.pillar(foot, Vec2::splat(0.165), tall, masonry, 0.0);
        let top = foot + Vec3::Y * tall;
        let Masonry { trim, .. } = *masonry;
        // Three sides of a little chamber, and a pointed roof.
        self.block(top + vec3(-0.17, 0.0, 0.06), top + vec3(0.17, 0.3, 0.17), trim);
        for side in [-1.0, 1.0] {
            let x = 0.14 * side;
            self.block(top + vec3(x - 0.03, 0.0, -0.17), top + vec3(x + 0.03, 0.3, 0.17), trim);
        }
        self.steeple(top + Vec3::Y * 0.3, Vec2::splat(0.22), 0.34, masonry);
    }

    /// A shrine of a family temple: a moulded pedestal, a wooden chamber with
    /// gold and red, and a steep black roof of palm fibre.
    pub fn shrine(&mut self, dice: &mut Dice, masonry: &Masonry, size: f32, cloth: bool) {
        let half = Vec2::splat(0.42 * size);
        let tall = dice.range(0.95, 1.35) * size;
        self.firm_post(Vec3::ZERO, [size, tall + 0.8 * size]);
        if !self.sees(1.4 * size) {
            return;
        }
        let trim = masonry.trim;
        self.pedestal(half, tall, masonry);
        let wood = Paint::new(look::WOOD, dice.pick(&[[112, 66, 38], [90, 52, 34], [126, 80, 44]]));
        let gold = Paint::new(look::PANEL, [196, 152, 66]);
        let box_half = half * 0.92;
        let chamber = 0.62 * size;
        if self.sees(0.3) {
            if cloth {
                // Cloth around the pedestal, white, yellow or in black and white squares.
                let which = dice.pick(&[([236, 230, 214], 0), ([232, 190, 60], 0), ([240, 240, 240], 1)]);
                let paint = Paint::new(look::CLOTH, which.0).with([which.1, 0, 0]);
                let outline = half + 0.075 * size;
                let (low, high) = (tall * 0.52, tall * 0.86);
                let around = [vec2(-outline.x, -outline.y), vec2(outline.x, -outline.y), vec2(outline.x, outline.y), vec2(-outline.x, outline.y)];
                for side in 0..4 {
                    self.upright(around[side], around[(side + 1) % 4], low, high, [0.85, 1.0], paint);
                }
            }
            let floor = tall + 0.05;
            self.block(vec3(-box_half.x - 0.04, tall, -box_half.y - 0.04), vec3(box_half.x + 0.04, floor, box_half.y + 0.04), trim);
            // Open to the front, with gilded sides.
            let back = 0.1 * size;
            self.block(vec3(-box_half.x, floor, -back), vec3(box_half.x, floor + chamber, box_half.y), wood);
            if self.near() {
                let mut kit = self.little();
                let z = -back - 0.01;
                kit.panel(vec2(-box_half.x * 0.9, z), vec2(box_half.x * 0.9, z), floor + 0.05, floor + chamber - 0.03, gold);
                // The posts end below the top of the gilded board, which is not as deep as they are.
                for (x, z) in [(-1.0, -1.0), (1.0, -1.0)] {
                    let foot = vec3(x * box_half.x * 0.92, floor, z * box_half.y * 0.92);
                    kit.post(foot, vec3(0.07, chamber - 0.005, 0.07) * vec3(size, 1.0, size), wood);
                }
                kit.block(vec3(-box_half.x, floor + chamber - 0.07, -box_half.y), vec3(box_half.x, floor + chamber, -box_half.y + 0.06 * size), gold);
                kit.canang(vec3(0.0, floor + 0.004, -0.5 * (box_half.y + back)), 1, dice);
                if dice.fork(912).chance(0.5) {
                    kit.canang(vec3(0.0, 0.004, -half.y - 0.45), 2, &dice.fork(913));
                }
            }
        } else {
            self.block(vec3(-box_half.x, tall, -box_half.y), vec3(box_half.x, tall + chamber, box_half.y), wood);
        }
        let eaves = tall + chamber + 0.16 * size;
        let fibre = Paint::new(look::THATCH, [58, 53, 49]).aged(0.5);
        let top = self.hip(&Roof {
            middle: Vec2::ZERO,
            half: half + 0.34 * size,
            eaves,
            rise: 0.95 * size,
            cover: fibre,
            thick: 0.16 * size,
            under: Under::Soffit(box_half, wood),
            board: wood,
            ridge: fibre.shaded(0.8),
            crown: None,
        });
        self.finial(vec3(0.0, top - 0.04, 0.0), 0.34 * size, Paint::new(look::PAINT, [182, 140, 62]).with([120, 0, 0]));
    }

    /// A pedestal with many mouldings and stepped corners.
    pub fn pedestal(&mut self, half: Vec2, tall: f32, masonry: &Masonry) {
        let Masonry { body, trim, foot } = *masonry;
        if self.detail >= Detail::Far {
            self.post(Vec3::ZERO, vec3(2.2 * half.x, tall, 2.2 * half.y), trim);
            return;
        }
        let unit = half.min_element();
        let fine = self.sees(0.12);
        let outline = if fine {
            Outline::notched(half, Vec2::splat(0.16 * unit), 1)
        } else {
            Outline::rectangle(half)
        };
        let step = |share: f32, grow: f32, paint: Paint| Step { height: share * tall, grow: grow * unit, paint };
        let steps: Vec<Step> = if fine {
            vec![
                Step { height: -0.5, grow: 0.34 * unit, paint: foot },
                step(0.08, 0.34, trim),
                step(0.08, 0.26, trim),
                step(0.15, 0.26, trim),
                step(0.15, 0.30, trim),
                step(0.19, 0.30, trim),
                step(0.19, 0.12, trim),
                step(0.27, 0.12, trim),
                step(0.27, 0.0, body),
                step(0.60, 0.0, trim),
                step(0.60, 0.08, trim),
                step(0.68, 0.08, trim),
                step(0.68, 0.16, trim),
                step(0.76, 0.16, body),
                step(0.76, 0.11, body),
                step(0.84, 0.11, trim),
                step(0.84, 0.24, trim),
                step(0.92, 0.24, trim),
                step(0.92, 0.30, trim),
                step(1.0, 0.30, trim),
            ]
        } else {
            vec![
                Step { height: -0.5, grow: 0.3 * unit, paint: foot },
                step(0.2, 0.3, trim),
                step(0.27, 0.0, body),
                step(0.7, 0.0, trim),
                step(0.84, 0.25, trim),
                step(1.0, 0.25, trim),
            ]
        };
        self.stack(Vec3::ZERO, &outline, &steps, [0.65, 1.0]);
    }

    /// A throne of stone under the open sky, the seat of the highest god.
    pub fn throne(&mut self, tall: f32, masonry: &Masonry) {
        let half = Vec2::splat(0.19 * tall);
        let trim = masonry.trim;
        // A little wider than the foot of the upper one, which stands in it.
        self.pedestal(half * 1.32, 0.34 * tall, masonry);
        let mut upper = self.at(vec3(0.0, 0.34 * tall, 0.0), 0.0);
        upper.pedestal(half, 0.34 * tall, masonry);
        let mut seat = upper.at(vec3(0.0, 0.34 * tall, 0.0), 0.0);
        let (w, d) = (half.x * 1.05, half.y * 1.05);
        // Its arms and its back, which ends in a point.
        for side in [-1.0, 1.0] {
            let x = side * w * 0.82;
            seat.block(vec3(x - 0.16 * w, 0.0, -d * 0.75), vec3(x + 0.16 * w, 0.09 * tall, d), trim);
        }
        seat.block(vec3(-w, 0.0, d * 0.62), vec3(w, 0.15 * tall, d), trim);
        let mut back = seat.at(vec3(0.0, 0.15 * tall, d * 0.8), 0.0);
        back.steeple(Vec3::ZERO, vec2(w * 0.8, d * 0.22), 0.14 * tall, masonry);
        if back.near() {
            let mut kit = seat.little();
            let gold = Paint::new(look::PANEL, [204, 160, 72]);
            kit.panel(vec2(-w * 0.55, d * 0.6), vec2(w * 0.55, d * 0.6), 0.02 * tall, 0.14 * tall, gold);
        }
    }

    /// A tower of roofs, one above the other, each smaller than the last. There
    /// is always an odd number of them.
    pub fn meru(&mut self, roofs: usize, size: f32, masonry: &Masonry) -> f32 {
        let half = Vec2::splat(0.5 * size);
        let base = 0.45 * size;
        self.pedestal(half * 1.25, base, masonry);
        let wood = Paint::new(look::WOOD, [104, 62, 38]);
        let gold = Paint::new(look::PANEL, [190, 146, 64]);
        let fibre = Paint::new(look::THATCH, [54, 50, 46]).aged(0.55);
        let chamber = 0.62 * size;
        let body = half * 0.8;
        self.block(vec3(-body.x, base, -body.y), vec3(body.x, base + chamber, body.y), wood);
        if self.near() {
            let z = -body.y - 0.012;
            self.panel(vec2(-body.x * 0.45, z), vec2(body.x * 0.45, z), base + 0.05, base + chamber * 0.85, gold);
        }
        let mut eaves = base + chamber + 0.2 * size;
        let mut reach = half * 1.75;
        let mut top = eaves;
        for index in 0..roofs {
            let last = index + 1 == roofs;
            let rise = reach.x * if last { 1.15 } else { 0.62 };
            // All but the last end in a flat square, which carries the next one.
            let next = reach * 0.84;
            let neck = next * 0.45;
            if last {
                top = self.hip(&Roof {
                    middle: Vec2::ZERO,
                    half: reach,
                    eaves,
                    rise,
                    cover: fibre,
                    thick: 0.16 * size,
                    under: Under::Soffit(neck * 0.8, wood),
                    board: wood,
                    ridge: fibre.shaded(0.8),
                    crown: None,
                });
            } else {
                self.skirt(reach, neck, eaves, rise, 0.16 * size, fibre, wood);
                let deck = eaves + rise;
                self.block(vec3(-neck.x, deck - 0.05, -neck.y), vec3(neck.x, deck + 0.26 * size, neck.y), wood);
                eaves = deck + 0.26 * size + 0.1 * size;
            }
            reach = next;
        }
        self.finial(vec3(0.0, top - 0.05, 0.0), 0.35 * size, Paint::new(look::PAINT, [186, 144, 64]).with([120, 0, 0]));
        top
    }

    /// A roof that slopes from its eaves up to a neck, and goes no further.
    #[allow(clippy::too_many_arguments)]
    pub fn skirt(&mut self, half: Vec2, neck: Vec2, eaves: f32, rise: f32, thick: f32, cover: Paint, below: Paint) {
        let ring = |half: Vec2, y: f32| {
            [vec3(-half.x, y, -half.y), vec3(half.x, y, -half.y), vec3(half.x, y, half.y), vec3(-half.x, y, half.y)]
        };
        let (low, high) = (ring(half, eaves), ring(neck, eaves + rise));
        for side in 0..4 {
            let next = (side + 1) % 4;
            self.sheet([high[side], high[next]], [low[side], low[next]], cover, below);
            if self.sees(thick) {
                // Its thick edge hangs before the thin one of the sheet.
                let (a, b) = (vec2(low[side].x, low[side].z), vec2(low[next].x, low[next].z));
                let before = crate::mesh::out_of(a, b) * 0.004;
                self.upright(a + before, b + before, eaves - thick, eaves, [0.6, 0.85], cover.shaded(0.72));
            }
        }
    }

    /// A wall around a compound between two places on the plan: a foot, panels
    /// between pillars, and a coping. `ground` gives its height at a share of the way.
    pub fn compound_wall(&mut self, from: Vec2, to: Vec2, high: f32, masonry: &Masonry, grand: bool) {
        let long = from.distance(to);
        // From the other end of town nobody sees the walls between gardens.
        if long < 0.3 || !self.sees(1.8) {
            return;
        }
        let along = (to - from) / long;
        let out = crate::mesh::out_of(from, to);
        let Masonry { body, trim, foot } = *masonry;
        let half = 0.09;
        let both = |kit: &mut Self, reach: f32, low: f32, top: f32, open: [f32; 2], paint: Paint| {
            let push = out * reach;
            kit.upright(from + push, to + push, low, top, open, paint);
            kit.upright(to - push, from - push, low, top, open, paint);
        };
        let flat_top = |kit: &mut Self, reach: f32, y: f32, paint: Paint| {
            let push = out * reach;
            let places = [from + push, to + push, to - push, from - push].map(|it| vec3(it.x, y, it.y));
            kit.face(places, Vec3::Y, 1.0, paint);
        };
        if !self.sees(0.3) {
            both(self, half, -0.6, high, [0.75, 1.0], body);
            flat_top(self, half, high, trim);
            return;
        }
        both(self, half + 0.05, -0.8, 0.32, [0.6, 0.8], foot);
        flat_top(self, half + 0.05, 0.32, foot);
        both(self, half, 0.32, high - 0.2, [0.85, 0.9], body);
        both(self, half + 0.05, high - 0.2, high - 0.1, [0.8, 0.9], trim);
        both(self, half + 0.10, high - 0.1, high, [0.9, 1.0], trim);
        flat_top(self, half + 0.10, high, trim);
        if !grand {
            return;
        }
        let count = (long / 2.9).round().max(1.0) as usize;
        for index in 0..=count {
            let place = from + along * long * index as f32 / count as f32;
            let mut kit = self.at(vec3(place.x, 0.0, place.y), 0.0);
            kit.pillar(Vec3::ZERO, Vec2::splat(0.17), high + 0.16, masonry, 0.0);
        }
        if self.near() {
            // A carved band below the coping, between the pillars, on the street side.
            for index in 0..count {
                let a = from + along * (long * index as f32 / count as f32 + 0.25) + out * (half + 0.012);
                let b = from + along * (long * (index + 1) as f32 / count as f32 - 0.25) + out * (half + 0.012);
                if a.distance(b) > 0.5 {
                    self.band(a, b, high - 0.48, high - 0.22, 1 + index % 3, trim);
                }
            }
        }
    }
}

/// What lies on top of the gate of a home.
#[derive(Clone, Copy, Debug)]
pub enum GateRoof {
    /// Tiles or thatch, with the look of its ridge and its ornaments.
    Covered(Paint, Paint, Paint),
    /// Steps of stone.
    Stone,
}
