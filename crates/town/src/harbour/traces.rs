//! What wheels, water and years have left on the ground of the harbour: tracks and stains, slabs
//! that were cast anew, cracks, weeds in the joints, and lines of worn paint.

use std::f32::consts::TAU;

use glam::{Vec2, Vec3, vec3};
use studio_core::harbour::QUAY;

use super::things::own;
use super::{RUST, SLABS};
use crate::dice::Dice;
use crate::mesh::{Kit, Paint, look};

/// How long and wide the slabs of the quay are, as town.wgsl draws them.
const SLAB: f32 = 5.5;

/// Weeds at the foot of walls and in the joints between slabs that nobody drives over, and the
/// cracks in those slabs. Both are lines on ground as high as `y`: `[x0, z0, x1, z1]`.
pub(super) fn wear(kit: &mut Kit<'_>, y: f32, weeds: &[[f32; 4]], cracks: &[[f32; 4]], dice: &mut Dice) {
    for &[x0, z0, x1, z1] in weeds {
        kit.weeds(vec3(x0, y, z0), vec3(x1, y, z1), 1.0, dice);
    }
    for &[x0, z0, x1, z1] in cracks {
        kit.crack(vec3(x0, y, z0), vec3(x1, y, z1), dice);
    }
}

/// Slabs that were cast later than the others, or that have seen more: which ones, counted from the
/// middle of the front, and how much brighter or darker they are.
pub(super) fn cast_anew(kit: &mut Kit<'_>, slabs: &[(i32, i32, f32)]) {
    if !kit.sees(1.5) {
        return;
    }
    for &(right, inward, shade) in slabs {
        let (x, z) = (SLAB * right as f32 + 0.03, SLAB * inward as f32 + 0.03);
        let own = SLABS.with([0, 0, 0]).shaded(shade);
        kit.little().level([x, z, x + SLAB - 0.06, z + SLAB - 0.06], QUAY + 0.004, 0.95, own);
    }
}

/// Lines of worn paint between which trucks wait for the next boat.
pub(super) fn bays(kit: &mut Kit<'_>) {
    if !kit.sees(0.2) {
        return;
    }
    let paint = Paint::new(look::CONCRETE, [206, 204, 194]).aged(0.8);
    let mut kit = kit.little();
    for bay in 0..5 {
        let z = 52.8 + 3.6 * bay as f32;
        kit.level([14.6, z - 0.06, 21.8, z + 0.06], QUAY + 0.012, 0.95, paint);
    }
    kit.level([21.74, 52.8, 21.86, 67.2], QUAY + 0.012, 0.95, paint);
}

impl Kit<'_> {
    /// What grows by itself along a line: at the foot of a wall, or in the joints between slabs.
    pub(super) fn weeds(&mut self, from: Vec3, to: Vec3, every: f32, dice: &mut Dice) {
        let long = from.distance(to);
        let mut along = dice.range(0.0, every);
        while along < long {
            let aside = vec3(dice.range(-0.06, 0.06), -0.02, dice.range(-0.06, 0.06));
            let kind = dice.pick(&["grass", "grass", "weed", "tall_grass"]);
            let scale = dice.range(0.22, 0.42) * if kind == "tall_grass" { 0.7 } else { 1.0 };
            self.plant(kind, from.lerp(to, along / long) + aside, scale, dice.seed());
            // They grow in groups.
            along += if dice.chance(0.55) { dice.range(0.08, 0.3) } else { dice.range(0.6, 2.4) * every };
        }
    }

    /// A crack that runs over a slab from one place to another.
    pub(super) fn crack(&mut self, from: Vec3, to: Vec3, dice: &mut Dice) {
        let dice = &mut own(dice, from);
        let count = (from.distance(to) / 0.32).ceil().max(2.0) as usize;
        let along = (to - from).normalize_or(Vec3::X);
        let aside = vec3(-along.z, 0.0, along.x);
        let mut drift = 0.0;
        let line: Vec<Vec3> = (0..=count)
            .map(|it| {
                drift += dice.range(-0.11, 0.11);
                from.lerp(to, it as f32 / count as f32) + aside * drift + Vec3::Y * 0.009
            })
            .collect();
        if !self.near() {
            return;
        }
        let paint = Paint::new(look::CONCRETE, [58, 54, 48]);
        let half = |it: usize| aside * 0.011 * (1.0 - (2.0 * it as f32 / count as f32 - 1.0).powi(4)).max(0.12);
        for (it, pair) in line.windows(2).enumerate() {
            let places = [pair[0] - half(it), pair[0] + half(it), pair[1] + half(it + 1), pair[1] - half(it + 1)];
            self.little().face(places, Vec3::Y, 0.9, paint);
        }
    }

    /// Where trucks have gone again and again along a curve through these places on the quay: a
    /// dark band for the tyres on either side.
    pub(super) fn tracks(&mut self, through: &[Vec2], shade: f32) {
        if !self.sees(0.8) {
            return;
        }
        let path = curve(through, if self.near() { 5 } else { 3 });
        let paint = SLABS.with([0, 0, 0]).shaded(shade);
        let last = path.len() - 1;
        for side in [-0.86, 0.86] {
            let at = |it: usize, edge: f32| {
                let along = (path[(it + 1).min(last)] - path[it.max(1) - 1]).normalize_or(Vec2::Y);
                // They begin and end as nothing.
                let share = it as f32 / last as f32;
                let wide = 0.16 * (6.0 * share.min(1.0 - share)).min(1.0);
                let place = path[it] + along.perp() * (side + edge * wide);
                vec3(place.x, QUAY + 0.007, place.y)
            };
            for it in 0..last {
                self.little().face([at(it, -1.0), at(it + 1, -1.0), at(it + 1, 1.0), at(it, 1.0)], Vec3::Y, 0.95, paint);
            }
        }
    }

    /// What has dripped onto such a ground for years. It gets darker towards its middle.
    pub(super) fn stain(&mut self, middle: Vec3, size: Vec2, (ground, shade): (Paint, f32), dice: &Dice) {
        let dice = &mut own(dice, middle);
        let waves = [dice.range(0.0, TAU), dice.range(0.0, TAU), dice.range(0.0, TAU)];
        if !self.sees(0.3 * size.min_element()) {
            return;
        }
        let count = if self.near() { 16 } else { 9 };
        for ring in 0..3 {
            let share = 1.0 - 0.27 * ring as f32;
            let outline = |step: usize| {
                let angle = step as f32 / count as f32 * TAU;
                let far = 1.0 + 0.17 * (2.0 * angle + waves[0]).sin() + 0.10 * (3.0 * angle + waves[1] + 0.6 * ring as f32).sin();
                let far = far + 0.06 * (7.0 * angle + waves[2] - 0.9 * ring as f32).sin();
                let out = Vec2::from_angle(angle) * 0.5 * size * far * share;
                middle + vec3(out.x, 0.010 + 0.0012 * ring as f32, out.y)
            };
            let around: Vec<Vec3> = (0..count).map(outline).collect();
            let paint = ground.shaded(1.0 - (1.0 - shade) * (ring + 1) as f32 / 3.0);
            self.little().fan(&around, Vec3::Y, 0.95, paint);
        }
    }

    /// A gutter across the way of the trucks, below bars of rusty iron.
    pub(super) fn grating(&mut self, from: Vec2, to: Vec2, y: f32) {
        if !self.sees(0.3) {
            return;
        }
        let (a, b) = (from.min(to), from.max(to));
        let mut kit = self.little();
        kit.level([a.x, a.y, b.x, b.y], y + 0.012, 0.3, Paint::new(look::PAINT, [22, 20, 18]));
        if !kit.near() {
            return;
        }
        let along = if b.x - a.x > b.y - a.y { Vec3::X } else { Vec3::Z };
        let long = (b - a).max_element();
        let half = 0.5 * (b - a).min_element();
        let across = Vec3::ONE - Vec3::Y - along;
        let middle = vec3(a.x, y + 0.02, a.y) + across * half;
        for side in [-1.0, 1.0] {
            let edge = middle + across * half * side;
            kit.beam(edge, edge + along * long, 0.05, 0.02, RUST);
        }
        for bar in 1..(long / 0.09) as usize {
            let place = middle + along * 0.09 * bar as f32;
            let (side, thick) = (across * half, along * 0.016);
            kit.face([place - side - thick, place + side - thick, place + side + thick, place - side + thick], Vec3::Y, 0.9, RUST);
        }
    }

    /// A string with small flags between two places.
    pub(super) fn bunting(&mut self, from: Vec3, to: Vec3, sag: f32, dice: &mut Dice) {
        let dice = &mut own(dice, from);
        const EVERY: f32 = 0.42;
        const COLOURS: [[u8; 3]; 5] = [[186, 38, 34], [226, 222, 210], [218, 172, 46], [44, 108, 78], [40, 84, 148]];
        let count = (from.distance(to) / EVERY) as usize;
        let first = dice.below(COLOURS.len());
        if !self.sees(0.3) {
            return;
        }
        let at = |t: f32| from.lerp(to, t) - Vec3::Y * sag * 4.0 * t * (1.0 - t);
        let line: Vec<Vec3> = (0..=12).map(|it| at(it as f32 / 12.0)).collect();
        let mut kit = self.little();
        kit.tube(&line, &[0.006], 4, Paint::new(look::PAINT, [70, 68, 62]));
        let along = (to - from).with_y(0.0).normalize_or(Vec3::X);
        let aside = vec3(-along.z, 0.0, along.x);
        for one in 0..count {
            let place = at((one as f32 + 0.5) / count as f32);
            let tip = place - Vec3::Y * 0.27 + aside * dice.range(-0.10, 0.10) + along * dice.range(-0.03, 0.03);
            let cloth = Paint::new(look::CLOTH, COLOURS[(first + one) % COLOURS.len()]).aged(0.4);
            let mut kit = kit.hanging(place.y);
            for out in [aside, -aside] {
                kit.tri([place - along * 0.11, place + along * 0.11, tip], out, 0.9, cloth);
            }
        }
    }
}

/// A smooth line through these places, with so many steps from each to the next.
fn curve(through: &[Vec2], steps: usize) -> Vec<Vec2> {
    let last = through.len() - 1;
    let mut path = Vec::with_capacity(last * steps + 1);
    for part in 0..last {
        let [a, b] = [through[part], through[part + 1]];
        let (before, after) = (through[part.max(1) - 1], through[(part + 2).min(last)]);
        for step in 0..steps {
            let t = step as f32 / steps as f32;
            path.push(catmull([before, a, b, after], t));
        }
    }
    path.push(through[last]);
    path
}

fn catmull([p, a, b, n]: [Vec2; 4], t: f32) -> Vec2 {
    0.5 * (2.0 * a + (b - p) * t + (2.0 * p - 5.0 * a + 4.0 * b - n) * t * t + (3.0 * a - p - 3.0 * b + n) * t * t * t)
}

#[cfg(test)]
mod tests {
    use glam::vec2;

    use super::*;

    #[test]
    fn a_curve_goes_through_every_place() {
        let through = [vec2(0.0, 0.0), vec2(3.0, 5.0), vec2(9.0, 6.0), vec2(9.0, 12.0)];
        let path = curve(&through, 4);
        assert_eq!(path.len(), 13);
        for place in through {
            assert!(path.iter().any(|it| it.distance(place) < 1e-4), "{place}");
        }
        assert!(path.windows(2).all(|it| it[0].distance(it[1]) < 3.0));
    }
}
