//! Huge billboards on a few of the plots where nobody has built yet. They face along the street, so that whoever
//! drives by can read them. What hangs at a shop is only ever its own name: see `Kit::sign` in shop.rs.
//! `scripts/make-signs.py` draws what is on them.

use std::f32::consts::FRAC_PI_2;

use glam::{Vec3, vec2, vec3};

use crate::dice::Dice;
use crate::layout::Lot;
use crate::mesh::{Kit, Paint, look};
use crate::plot;

/// The first page of posters, two on each, and how many there are, as make-signs.py draws them.
const POSTER_PAGE: u8 = 4;
const POSTERS: usize = 48;

/// Deals out designs like cards: whoever counts on along a street gets every one
/// of them before any comes back.
pub fn dealt(turn: u32, count: usize) -> usize {
    let divides = |a: usize, b: usize| (2..=a.min(b)).any(|it| a.is_multiple_of(it) && b.is_multiple_of(it));
    let mut step = (count * 3 / 8).max(1);
    while divides(step, count) {
        step += 1;
    }
    turn as usize % count * step % count
}

/// Deals out six ways to build something along a street. A lot counts on by one for every four or five metres of its
/// width, so the one next to it is two to five cards away. None of those is the same in this order, and lots that are all
/// as wide still get at least four of them.
pub(crate) fn six<T: Copy>(turn: u32, [a, b, c, d, e, f]: [T; 6]) -> T {
    [a, d, b, e, c, f, d, a, e, b, f, c][dealt(turn, 12)]
}

/// A little inside of a picture's edges, so that its neighbour does not show.
const RIM: f32 = 0.003;

const BLACK: Paint = Paint::new(look::PAINT, [34, 34, 37]).with([110, 0, 0]);

impl Kit<'_> {
    /// A box around a place with a poster on its front and its back, twice as high as wide.
    fn poster(&mut self, middle: Vec3, wide: f32, which: usize, deep: f32, frame: Paint) {
        let which = which % POSTERS;
        let left = 0.5 * (which % 2) as f32;
        let part = [left + RIM, RIM, left + 0.5 - RIM, 1.0 - RIM];
        let paint = Paint::new(look::SIGN, [255; 3]).with([POSTER_PAGE + which as u8 / 2, 0, 0]);
        let (a, b) = (middle.x - 0.5 * wide, middle.x + 0.5 * wide);
        let (low, high) = (middle.y - wide, middle.y + wide);
        let (front, back) = (middle.z - 0.5 * deep, middle.z + 0.5 * deep);
        self.picture(vec2(a, front), vec2(b, front), low, high, part, paint);
        self.picture(vec2(b, back), vec2(a, back), low, high, part, paint);
        if self.sees(0.3) {
            for (from, to) in [(vec2(b, front), vec2(b, back)), (vec2(a, back), vec2(a, front))] {
                self.upright(from, to, low, high, [0.8, 0.9], frame);
            }
            self.level([a, front, b, back], high, 1.0, frame);
            self.ceiling([a, front, b, back], low, 0.5, frame);
        }
    }

    /// A lamp on a thin arm that lights a board.
    fn spot(&mut self, from: Vec3, to: Vec3) {
        if !self.sees(0.2) {
            return;
        }
        let mut kit = self.little();
        let bend = from.lerp(to, 0.6) + Vec3::Y * 0.18;
        kit.tube(&[from, bend, to], &[0.018], 4, BLACK);
        kit.block_shaded(to - vec3(0.13, 0.07, 0.09), to + vec3(0.13, 0.07, 0.09), BLACK, [0.8, 1.0], true);
    }
}

/// So many of the plots where nobody has built yet have one.
const SHARE: f32 = 0.2;

/// A huge billboard on an empty plot, lit by lamps on arms. Below it somebody sells something, or stones wait for a
/// house. Most plots do without: see [`plot::vacant`].
pub fn billboard(kit: &mut Kit<'_>, lot: &Lot) {
    let dice = Dice::new(lot.seed);
    if !dice.fork(3).chance(SHARE) {
        return plot::vacant(kit, lot, &dice.fork(4));
    }
    let mut plan = dice.fork(1);
    let (half, depth) = (0.5 * lot.width, lot.depth);
    kit.yard(lot, Paint::new(look::EARTH, [118, 100, 78]).aged(0.5));
    let wide = plan.range(2.5, 4.2).min(0.62 * lot.width).min(0.5 * depth);
    let low = plan.range(3.0, 4.2);
    let tall = 2.0 * wide;
    // It stands across the street's direction, a little turned towards it.
    let turn = FRAC_PI_2 + plan.sign() * plan.range(0.05, 0.4);
    let foot = vec3(plan.range(-0.25, 0.25) * half, 0.0, 0.5 * wide + plan.range(0.1, 0.5));
    let which = dealt(lot.hand, POSTERS);
    {
        let mut kit = kit.at(foot, turn);
        for x in [-0.30, 0.30] {
            kit.tube(&[vec3(x * wide, -0.4, 0.0), vec3(x * wide, low + 0.9 * tall, 0.0)], &[0.13], if kit.near() { 10 } else { 5 }, BLACK);
        }
        kit.poster(vec3(0.0, low + 0.5 * tall, 0.0), wide, which, 0.34, Paint::new(look::PAINT, [206, 208, 210]).with([90, 0, 0]));
        // Lamps above it, or up along both of its edges.
        if plan.chance(0.5) {
            for x in [-0.3, 0.3] {
                for side in [-1.0, 1.0] {
                    kit.spot(vec3(x * wide, low + tall, 0.0), vec3(x * wide, low + tall + 0.7, side * 1.5));
                }
            }
        } else {
            for row in 0..4 {
                for x in [-0.5, 0.5] {
                    let at = vec3(x * wide, low + tall * (0.14 + 0.24 * row as f32), 0.0);
                    kit.spot(at, at + vec3(x.signum() * 0.45, 0.1, plan.sign() * 0.6));
                }
            }
        }
    }
    let back = depth - 1.9;
    if dice.fork(2).chance(0.5) {
        kit.stall(vec3(0.0, 0.0, back.min(0.5 * wide + 3.0)), (lot.width - 1.4).min(3.4), &mut dice.fork(5));
    } else {
        kit.materials([-half + 0.6, back - 0.6, half - 0.6, depth - 0.4], &mut dice.fork(6));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_design_is_used_before_one_comes_back() {
        for count in [POSTERS, 5, 14, 31, 32, 39, 112] {
            let row: std::collections::HashSet<_> = (500..500 + count as u32).map(|it| dealt(it, count)).collect();
            assert_eq!(row.len(), count);
        }
    }
}
