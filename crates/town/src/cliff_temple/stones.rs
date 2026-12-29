//! What the masons of the temple laid: rough blocks of coral stone, shapes cut out of a wall, mouldings along a line, and
//! posts with a cap of square steps.

use glam::{Vec2, Vec3, vec2, vec3};

use crate::dice::Dice;
use crate::mesh::{Kit, Outline, Paint, Step, look, out_of};

/// Coral stone that has stood in the wind from the sea for centuries: up close every block of it is one of its own, and from
/// further away a picture shows them.
pub(super) const CORAL: Paint = Paint::new(look::CORAL, [160, 155, 141]).aged(0.66);
/// Blocks that were cut smooth, a little paler.
pub(super) const ASHLAR: Paint = Paint::new(look::STONE, [152, 146, 130]).aged(0.88);
/// The low walls of the courts, of white limestone.
pub(super) const LIMESTONE: Paint = Paint::new(look::STONE, [176, 169, 150]).aged(0.72);
pub(super) const COPING: Paint = Paint::new(look::PARAS, [184, 178, 162]).aged(0.55);
/// Lava stone, nearly black: the foot of the drum tower, and the gate behind the stage.
pub(super) const LAVA: Paint = Paint::new(look::PARAS, [86, 84, 80]).aged(0.7);
/// Rough stones in mortar, as in the walls along the paths.
pub(super) const RUBBLE: Paint = Paint::new(look::ROCK, [150, 141, 124]).aged(0.45);
/// The same behind the terraces, where the ground keeps them damp.
pub(super) const MOSS: Paint = Paint::new(look::CORAL, [172, 165, 148]).aged(0.85);
/// What was poured fifty years ago: the balustrades, and the copings of the paths.
pub(super) const CEMENT: Paint = Paint::new(look::PARAS, [156, 152, 142]).aged(0.6);

/// How high a course of such blocks is, and how much darker the wall is in which they lie.
pub(super) const COURSE: f32 = 0.165;
const BED: f32 = 0.74;
/// How wide the wall of a balustrade is, half of it, and how high its rail.
pub(super) const RAIL: [f32; 2] = [0.17, 1.02];

impl Kit<'_> {
    /// One side of a body of coral stone, seen from the left of the way between two places on the plan. Rain has eaten into its
    /// blocks, so none of them is flush with the next. What lies behind them is up to whoever calls. `bare` says where there
    /// are none, for a place in metres along the way and above the sea.
    pub(super) fn rough(&mut self, [from, to]: [Vec2; 2], [low, high]: [f32; 2], paint: Paint, dice: &Dice, bare: &dyn Fn(f32, f32) -> bool) {
        let long = from.distance(to);
        if !self.near() || long < 0.2 {
            return;
        }
        let mut dice = dice.fork((from.x * 31.0 + from.y * 17.0 + low * 7.0).abs() as u32 + 77);
        let along = (to - from) / long;
        let out = out_of(from, to);
        let (along, out) = (vec3(along.x, 0.0, along.y), vec3(out.x, 0.0, out.y));
        let origin = vec3(from.x, 0.0, from.y);
        let mut kit = self.little();
        let rows = ((high - low) / COURSE).round().max(1.0) as usize;
        let mut y = low;
        for row in 0..rows {
            let left = (high - y) / (rows - row) as f32;
            let tall = if row + 1 == rows { high - y } else { left * dice.range(0.86, 1.14) };
            let mut x = 0.0;
            while x < long - 0.02 {
                let mut wide = dice.range(0.20, 0.52);
                if long - x - wide < 0.16 {
                    wide = long - x;
                }
                let (middle, size) = (vec2(x + 0.5 * wide, y + 0.5 * tall), vec2(wide, tall));
                x += wide;
                if [-0.45, 0.0, 0.45].iter().any(|&share| bare(middle.x + share * wide, middle.y - 0.45 * tall) || bare(middle.x + share * wide, middle.y + 0.45 * tall)) {
                    continue;
                }
                // Most stick out by a finger, a few by a hand, and some have crumbled away.
                let sticks = 0.010 + 0.034 * dice.unit() * dice.unit() + if dice.chance(0.12) { 0.040 } else { 0.0 };
                let sticks = if dice.chance(0.09) { 0.004 } else { sticks };
                let gap = dice.range(0.003, 0.009);
                let corner = |dice: &mut Dice, sx: f32, sy: f32| {
                    let at = middle + vec2(sx, sy) * (0.5 * size - gap - vec2(dice.range(0.0, 0.016), dice.range(0.0, 0.014)));
                    origin + along * at.x + Vec3::Y * at.y
                };
                let ring = [corner(&mut dice, -1.0, -1.0), corner(&mut dice, 1.0, -1.0), corner(&mut dice, 1.0, 1.0), corner(&mut dice, -1.0, 1.0)];
                kit.laid_stone(ring, out, [sticks, 0.010], paint, &mut dice);
            }
            y += tall;
        }
    }

    /// One hewn stone in a wall: where its four corners lie on the wall behind it, which way that looks, how far the stone
    /// sticks out, and how much more or less any of its corners does.
    pub(super) fn laid_stone(&mut self, ring: [Vec3; 4], out: Vec3, [sticks, uneven]: [f32; 2], paint: Paint, dice: &mut Dice) {
        let front = ring.map(|it| it + out * (sticks + dice.range(-uneven, uneven)).max(0.003));
        // Each shows another part of the picture, in a tone of its own.
        let mut stone = Paint { look: look::PARAS, ..paint.shaded(dice.range(0.86, 1.14)) };
        stone.colour[2] = (f32::from(stone.colour[2]) * (1.0 - 0.09 * dice.unit())) as u8;
        let along = Vec3::Y.cross(out).normalize_or(Vec3::X);
        let shift = vec2(dice.range(0.0, 9.0), dice.range(0.0, 9.0));
        let uvs = front.map(|it| vec2(it.dot(along), -it.y) + shift);
        self.quad(front, out, uvs, [0.86; 4], stone);
        let middle = 0.25 * (ring[0] + ring[1] + ring[2] + ring[3]);
        let rim = stone.shaded(0.80);
        for side in 0..4 {
            let next = (side + 1) % 4;
            let way = 0.5 * (ring[side] + ring[next]) - middle;
            self.face([ring[side], ring[next], front[next], front[side]], way, 0.72, rim);
        }
    }

    /// A box of such stone.
    pub(super) fn coral(&mut self, low: Vec3, high: Vec3, dice: &Dice) {
        self.coral_of(low, high, CORAL, dice);
    }

    /// The same in another colour.
    pub(super) fn coral_of(&mut self, low: Vec3, high: Vec3, paint: Paint, dice: &Dice) {
        let bed = if self.near() { Paint { look: look::PARAS, ..paint.shaded(BED) } } else { paint };
        self.block_shaded(low, high, bed, [0.78, 1.0], false);
        let around = [vec2(low.x, low.z), vec2(high.x, low.z), vec2(high.x, high.z), vec2(low.x, high.z)];
        for side in 0..4 {
            self.rough([around[side], around[(side + 1) % 4]], [low.y, high.y], paint, &dice.fork(side as u32), &|_, _| false);
        }
    }

    /// Something cut out of a slab that stands across the front: at each height, from the lowest on, it reaches from one
    /// place to another. `deep` says from where to where it goes inwards.
    pub(super) fn cut_out(&mut self, shape: &[[f32; 3]], [front, back]: [f32; 2], paint: Paint, dice: &Dice) {
        // Blocks lie on both of its faces, in a dark bed.
        let blocks = self.near() && paint.look == look::CORAL;
        let bed = if blocks { Paint { look: look::PARAS, ..paint.shaded(BED) } } else { paint };
        for pair in shape.windows(2) {
            let [[y0, a0, b0], [y1, a1, b1]] = [pair[0], pair[1]];
            for (x0, x1, way) in [(a0, a1, vec3(y0 - y1, a1 - a0, 0.0)), (b0, b1, vec3(y1 - y0, b0 - b1, 0.0))] {
                if (y1 - y0).abs() + (x1 - x0).abs() > 1e-3 {
                    self.face([vec3(x0, y0, front), vec3(x0, y0, back), vec3(x1, y1, back), vec3(x1, y1, front)], way, 0.85, paint);
                }
            }
            if y1 - y0 > 1e-3 {
                for (z, way) in [(front, Vec3::NEG_Z), (back, Vec3::Z)] {
                    self.face([vec3(a0, y0, z), vec3(b0, y0, z), vec3(b1, y1, z), vec3(a1, y1, z)], way, 0.9, bed);
                }
            }
        }
        let (Some(first), Some([y, a, b])) = (shape.first(), shape.last().copied()) else { return };
        if b - a > 1e-3 {
            self.level([a, front, b, back], y, 1.0, paint);
        }
        if !blocks {
            return;
        }
        // Only where they fit into the shape.
        let within = |x: f32, y: f32| {
            let next = shape.iter().position(|it| it[0] > y).unwrap_or(shape.len() - 1).max(1);
            let ([y0, a0, b0], [y1, a1, b1]) = (shape[next - 1], shape[next]);
            let share = ((y - y0) / (y1 - y0).max(1e-3)).clamp(0.0, 1.0);
            x > a0 + (a1 - a0) * share + 0.004 && x < b0 + (b1 - b0) * share - 0.004
        };
        let left = shape.iter().map(|it| it[1]).fold(f32::MAX, f32::min);
        let right = shape.iter().map(|it| it[2]).fold(f32::MIN, f32::max);
        self.rough([vec2(left, front), vec2(right, front)], [first[0], y], paint, dice, &|x, y| !within(left + x, y));
        self.rough([vec2(right, back), vec2(left, back)], [first[0], y], paint, &dice.fork(1), &|x, y| !within(right - x, y));
    }

    /// A wall, a kerb or a moulding along a line. Its section is a list of places from one of its feet over its top to the other:
    /// how far they are to the side that [`out_of`] says, and how far above the line.
    pub(super) fn run(&mut self, line: &[Vec3], section: &[[f32; 2]], open: [f32; 2], paint: Paint) {
        let sides = mitres(line);
        let top = section.iter().map(|it| it[1]).fold(f32::MIN, f32::max);
        let low = section.iter().map(|it| it[1]).fold(f32::MAX, f32::min);
        let shade = |y: f32| open[0] + (open[1] - open[0]) * ((y - low) / (top - low).max(0.01));
        for (index, ends) in line.windows(2).enumerate() {
            let at = |end: usize, it: [f32; 2]| ends[end] + sides[index + end] * it[0] + Vec3::Y * it[1];
            let straight = out_of(vec2(ends[0].x, ends[0].z), vec2(ends[1].x, ends[1].z));
            for pair in section.windows(2) {
                let edge = vec2(pair[1][0] - pair[0][0], pair[1][1] - pair[0][1]);
                let way = vec3(straight.x, 0.0, straight.y) * -edge.y + Vec3::Y * edge.x;
                let (a, b) = (shade(pair[0][1]), shade(pair[1][1]));
                self.face_shaded([at(0, pair[0]), at(1, pair[0]), at(1, pair[1]), at(0, pair[1])], way, [a, a, b, b], paint);
            }
        }
        // Its two ends.
        for (end, inner) in [(0, 1), (line.len() - 1, line.len() - 2)] {
            let ring: Vec<Vec3> = section.iter().map(|it| line[end] + sides[end] * it[0] + Vec3::Y * it[1]).collect();
            if ring.len() > 2 && self.sees(0.3) {
                self.fan(&ring, (line[end] - line[inner]).with_y(0.0), 0.85, paint);
            }
        }
    }

    /// What stops people along a line: a wall so wide and so high above it, which goes on so far below.
    pub(super) fn stops(&mut self, line: &[Vec3], wide: f32, [low, high]: [f32; 2], soft: bool) {
        for ends in line.windows(2) {
            self.firm_slab(ends[0] + Vec3::Y * high, ends[1] + Vec3::Y * high, wide, high - low, soft);
        }
    }

    /// The low wall around a court, with a coping like a small roof and pillars that carry a cap. It stands on a foot that goes
    /// so far down on its outer side, where the land falls away. The inside is where [`out_of`] doesn't point to.
    pub(super) fn court_wall(&mut self, from: Vec3, to: Vec3, high: f32, deep: f32) {
        const HALF: f32 = 0.17;
        let long = from.distance(to);
        let line = [from, to];
        self.stops(&line, 2.0 * HALF, [-0.3, high], false);
        if !self.sees(0.9) {
            self.run(&line, &[[-HALF, -0.1], [-HALF, high], [HALF, high], [HALF, -deep]], [0.7, 1.0], LIMESTONE);
            return;
        }
        // A battered foot of coral stone holds the ground below it.
        self.run(&line, &[[HALF, 0.05], [HALF + 0.06, -0.06], [HALF + 0.06 + 0.10 * deep, -deep]], [0.7, 0.9], CORAL);
        self.run(&line, &[[-HALF - 0.05, -0.2], [-HALF - 0.05, 0.22], [-HALF, 0.26]], [0.62, 0.8], COPING);
        self.run(&line, &[[-HALF, 0.0], [-HALF, high - 0.16]], [0.72, 0.96], LIMESTONE);
        self.run(&line, &[[HALF, high - 0.16], [HALF, 0.0]], [0.72, 0.96], LIMESTONE);
        self.run(&line, &[[-HALF, high - 0.17], [-HALF - 0.05, high - 0.13], [-HALF - 0.05, high - 0.07], [-HALF - 0.084, high - 0.07], [-HALF - 0.084, high], [0.0, high + 0.09], [HALF + 0.084, high], [HALF + 0.084, high - 0.07], [HALF + 0.05, high - 0.07], [HALF + 0.05, high - 0.13], [HALF, high - 0.17]], [0.8, 1.0], COPING);
        let bays = (long / 3.9).round().max(1.0) as usize;
        for post in 0..=bays {
            let foot = from.lerp(to, post as f32 / bays as f32);
            self.capped_post(foot, 0.26, high + 0.10, LIMESTONE, COPING);
        }
    }

    /// A square post with a moulded foot, and a cap of steps that carries a cube.
    pub(super) fn capped_post(&mut self, foot: Vec3, half: f32, tall: f32, body: Paint, trim: Paint) {
        self.firm_post(foot, [2.0 * half, tall + 0.3]);
        if !self.sees(2.2 * half) {
            return;
        }
        let step = |height: f32, grow: f32, paint: Paint| Step { height, grow: grow * half, paint };
        let outline = Outline::rectangle(Vec2::splat(half));
        let steps = if self.near() {
            vec![
                step(-0.45, 0.24, trim),
                step(0.20, 0.24, trim),
                step(0.27, 0.0, body),
                step(tall - 0.30 * half, 0.0, trim),
                step(tall - 0.30 * half, 0.10, trim),
                step(tall - 0.12 * half, 0.10, trim),
                step(tall + 0.34 * half, 0.72, trim),
                step(tall + 0.62 * half, 0.80, trim),
                step(tall + 0.62 * half, 0.46, trim),
                step(tall + 0.90 * half, 0.46, trim),
                step(tall + 0.90 * half, 0.16, trim),
                step(tall + 1.16 * half, 0.16, trim),
                step(tall + 1.16 * half, -0.14, trim),
                step(tall + 1.42 * half, -0.14, trim),
                step(tall + 1.42 * half, -0.52, trim),
                step(tall + 2.35 * half, -0.52, trim),
            ]
        } else {
            vec![step(-0.45, 0.1, trim), step(0.2, 0.1, body), step(tall, 0.0, trim), step(tall + 0.34 * half, 0.72, trim), step(tall + 0.62 * half, 0.76, trim), step(tall + 1.42 * half, -0.1, trim), step(tall + 2.2 * half, -0.5, trim)]
        };
        self.stack(foot, &outline, &steps, [0.72, 1.0]);
    }

    /// The balustrade along the cliffs between two places at its foot: upright bars of cement below a broad rail that sheds the
    /// rain, and posts that are faced with pieces of coral. `last` closes it with a post at its end.
    pub(super) fn balustrade(&mut self, from: Vec3, to: Vec3, last: bool) {
        let [half, high] = RAIL;
        let long = from.distance(to);
        self.stops(&[from, to], 2.0 * half, [-0.4, high], true);
        let bays = posts_of(long);
        let at = |share: f32| from.lerp(to, share);
        if self.sees(0.6) {
            for post in 0..bays + usize::from(last) {
                self.capped_post(at(post as f32 / bays as f32), 0.17, high + 0.06, RUBBLE, CEMENT);
            }
        }
        if !self.sees(0.9) {
            // From afar the gaps between its bars are a shade.
            self.run(&[from, to], &[[-0.08, -0.5], [-0.08, high], [0.08, high], [0.08, -0.5]], [0.62, 0.9], CEMENT.shaded(0.84));
            return;
        }
        self.run(&[from, to], &[[-half - 0.05, -0.5], [-half - 0.05, 0.10], [-half, 0.14], [-half + 0.05, 0.24], [half - 0.05, 0.24], [half, 0.14], [half + 0.05, 0.10], [half + 0.05, -0.5]], [0.62, 0.9], CEMENT);
        self.run(&[from, to], &[[-0.09, high - 0.20], [-half, high - 0.13], [-half - 0.04, high - 0.12], [-half - 0.04, high - 0.05], [-0.03, high + 0.03], [half + 0.04, high - 0.05], [half + 0.04, high - 0.12], [half, high - 0.13], [0.09, high - 0.20]], [0.75, 1.0], CEMENT);
        let along = vec2(to.x - from.x, to.z - from.z).normalize_or(Vec2::X);
        let aside = vec3(along.y, 0.0, -along.x);
        let along = vec3(along.x, 0.0, along.y);
        let mut kit = self.little();
        for bay in 0..bays {
            let bars = if kit.near() { (long / bays as f32 / 0.235).round().max(2.0) as usize } else { 5 };
            let wide = if kit.near() { 0.062 } else { 0.13 };
            for bar in 0..bars {
                let foot = at((bay as f32 + (bar as f32 + 0.5) / bars as f32) / bays as f32);
                let (low, top) = (foot + Vec3::Y * 0.22, foot + Vec3::Y * (high - 0.18));
                for (way, across, far, reach) in [(aside, along, 0.075, wide), (along, aside, wide, 0.075)] {
                    for side in [-1.0, 1.0] {
                        let shift = way * far * side;
                        let step = across * reach;
                        kit.face([low + shift - step, low + shift + step, top + shift + step, top + shift - step], way * side, 0.8, CEMENT);
                    }
                }
            }
        }
    }

    /// The low wall of rubble beside a path, with a coping of cement.
    pub(super) fn rubble_wall(&mut self, line: &[Vec3], high: f32, paint: Paint) {
        const HALF: f32 = 0.19;
        self.stops(line, 2.0 * HALF, [-0.4, high], true);
        if !self.sees(0.5) {
            self.run(line, &[[-HALF, -0.4], [-HALF, high], [HALF, high], [HALF, -0.4]], [0.7, 1.0], paint);
            return;
        }
        self.run(line, &[[-HALF, -0.6], [-HALF, high - 0.09]], [0.6, 0.95], paint);
        self.run(line, &[[HALF, high - 0.09], [HALF, -0.6]], [0.6, 0.95], paint);
        self.run(line, &[[-HALF, high - 0.09], [-HALF - 0.05, high - 0.09], [-HALF - 0.05, high], [HALF + 0.05, high], [HALF + 0.05, high - 0.09], [HALF, high - 0.09]], [0.85, 1.0], CEMENT);
    }

    /// A part of a ring that lies level, seen from above: from one radius to another, and from one angle to another. An angle of
    /// 0 is the way to the front, and it grows to the right.
    pub(super) fn ring_of(&mut self, middle: Vec3, [inner, outer]: [f32; 2], [first, last]: [f32; 2], paint: Paint) {
        let steps = ((last - first).abs() * outer / if self.near() { 0.8 } else { 2.2 }).ceil().max(3.0) as usize;
        for step in 0..steps {
            let [a, b] = [step, step + 1].map(|it| around(first + (last - first) * it as f32 / steps as f32));
            self.face([middle + a * inner, middle + b * inner, middle + b * outer, middle + a * outer], Vec3::Y, 0.97, paint);
        }
    }

    /// An upright part of a cylinder. `side` is 1 if one sees it from outside, and -1 from its middle.
    pub(super) fn drum_of(&mut self, middle: Vec3, radius: f32, [low, high]: [f32; 2], [first, last]: [f32; 2], side: f32, paint: Paint) {
        let steps = ((last - first).abs() * radius / if self.near() { 0.8 } else { 2.2 }).ceil().max(3.0) as usize;
        for step in 0..steps {
            let [a, b] = [step, step + 1].map(|it| around(first + (last - first) * it as f32 / steps as f32));
            let (a, b) = (middle + a * radius, middle + b * radius);
            let up = |it: Vec3, y: f32| it + Vec3::Y * y;
            self.face_shaded([up(a, low), up(b, low), up(b, high), up(a, high)], (a + b - 2.0 * middle) * side, [0.75, 0.75, 0.95, 0.95], paint);
        }
    }
}

/// How many posts a balustrade so many metres long has, without the one at its end.
pub(super) fn posts_of(long: f32) -> usize {
    (long / 2.9).round().max(1.0) as usize
}

/// The way from the middle of something round: 0 is towards the front, and it turns to the right.
pub(super) fn around(angle: f32) -> Vec3 {
    vec3(angle.sin(), 0.0, -angle.cos())
}

/// And the angle of a way.
pub(super) fn around_of(way: Vec3) -> f32 {
    way.x.atan2(-way.z)
}

/// Which way the side of a line is at each of its places, as [`out_of`] says it: as long as it takes for two pieces to meet.
pub(super) fn mitres(line: &[Vec3]) -> Vec<Vec3> {
    let way = |index: usize| {
        let it = line[index + 1] - line[index];
        out_of(Vec2::ZERO, vec2(it.x, it.z))
    };
    let last = line.len() - 1;
    (0..line.len())
        .map(|index| {
            let (a, b) = (way(index.saturating_sub(1).min(last - 1)), way(index.min(last - 1)));
            let half = (a + b).normalize_or(a);
            let it = half / half.dot(a).max(0.35);
            vec3(it.x, 0.0, it.y)
        })
        .collect()
}
