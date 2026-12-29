//! Plots where nobody has built yet, as there are some in every street: a few square metres where one leaves one's
//! scooter, a garden of bananas, a stall under a sheet of plastic, or what somebody wants to build a house with.

use std::f32::consts::TAU;

use glam::{Vec2, Vec3, vec3};

use crate::dice::Dice;
use crate::forecourt::Forecourt;
use crate::home::garden;
use crate::layout::Lot;
use crate::mesh::{Kit, Paint, look};

/// What there is on a plot without a house and without a billboard.
pub(crate) fn vacant(kit: &mut Kit<'_>, lot: &Lot, dice: &Dice) {
    let mut plan = dice.fork(1);
    let (half, depth) = (0.5 * lot.width, lot.depth);
    let earth = Paint::new(look::EARTH, [118, 100, 78]).aged(0.5);
    let kind = plan.unit();
    if kind < 0.42 {
        // Whoever has the land takes a little money from those who leave something there.
        if let Some(court) = Forecourt::choose(dice, lot, 1.0, 0.4) {
            kit.yard_behind(lot, court.front(), earth);
            court.build(kit, lot);
            return garden(kit, &mut dice.fork(2), [-half + 0.6, court.front() + 0.2, half - 0.6, depth - 0.4], 3);
        }
    }
    kit.yard(lot, earth);
    let mut some = dice.fork(3);
    if kind < 0.66 {
        let count = (0.16 * lot.width * depth) as usize;
        garden(kit, &mut some, [-half + 0.5, 0.9, half - 0.5, depth - 0.5], count);
    } else if kind < 0.84 {
        let wide = some.range(2.6, 3.8).min(lot.width - 1.4);
        let side = some.sign();
        kit.stall(vec3(side * (half - 0.5 * wide - 0.4), 0.0, 2.1), wide, &mut some.fork(1));
        // Whoever sells there came on a scooter.
        kit.bay(vec3(-side * (half - 0.7), 0.0, 1.5));
        garden(kit, &mut some, [-half + 0.6, 4.4, half - 0.6, depth - 0.5], 4);
    } else {
        kit.materials([-half + 0.6, depth - 3.2, half - 0.6, depth - 0.5], &mut some);
        garden(kit, &mut some.fork(1), [-half + 0.6, 1.2, half - 0.6, depth - 3.6], 2);
    }
}

impl Kit<'_> {
    /// What somebody wants to build with, side by side in an area: blocks for a wall in stacks, sand, and stones for the
    /// foundation.
    pub(crate) fn materials(&mut self, [x0, z0, x1, z1]: [f32; 4], dice: &mut Dice) {
        let count = ((x1 - x0) / 2.1).round().max(1.0) as usize;
        let wide = (x1 - x0) / count as f32;
        for one in 0..count {
            let at = vec3(x0 + wide * (one as f32 + 0.5), 0.0, dice.range(z0 + 0.6, (z1 - 0.6).max(z0 + 0.7)));
            match dice.below(5) {
                0..=2 => {
                    let blocks = Paint::new(look::BRICK, [150, 150, 146]).aged(0.3);
                    let turn = dice.range(-0.12, 0.12);
                    self.at(at, turn).post(Vec3::ZERO, vec3(1.25, dice.range(0.6, 1.3), 0.8), blocks);
                }
                3 => {
                    // Sand and gravel as they slid off the truck.
                    let heap = Paint::new(look::EARTH, dice.pick(&[[176, 156, 118], [132, 130, 126]]));
                    let (tall, sides) = (dice.range(0.45, 0.8), self.round(16));
                    self.lathe(at - Vec3::Y * 0.03, &[(1.0, 0.0), (0.72, 0.42 * tall), (0.3, 0.9 * tall), (0.0, tall)], sides, heap);
                }
                _ => self.rubble(at, wide.min(2.4), dice),
            }
        }
    }

    /// A stall of bamboo poles under a sheet of plastic, with a table of goods.
    pub(crate) fn stall(&mut self, middle: Vec3, wide: f32, dice: &mut Dice) {
        // Its table with all that lies on it.
        self.solid(middle + vec3(-0.4 * wide, 0.0, -0.3), middle + vec3(0.4 * wide, 1.25, 0.5), true);
        if !self.sees(0.9) {
            return;
        }
        let colours = dice.pick(&[[[28, 86, 168], [214, 74, 40]], [[226, 118, 40], [36, 96, 170]], [[40, 120, 190], [40, 120, 190]]]);
        let deep = 1.5;
        let (front, back) = (dice.range(1.95, 2.15), dice.range(2.35, 2.7));
        let bamboo = Paint::new(look::BAMBOO, [168, 142, 92]);
        let half = 0.5 * wide;
        for (side, colour) in colours.into_iter().enumerate() {
            // Two sheets that hang through a little between the poles.
            let sheet = Paint::new(look::CLOTH, colour);
            let (a, b) = (-half + half * side as f32, half * side as f32);
            let sag = 0.10;
            let edge = |x: f32, y: f32, z: f32| middle + vec3(x, y, z);
            self.sheet([edge(a, back - sag * side as f32, deep), edge(b, back - sag * (1.0 - side as f32), deep)], [edge(a, front - sag * side as f32, -deep), edge(b, front - sag * (1.0 - side as f32), -deep)], sheet, sheet.shaded(0.55));
        }
        if self.near() {
            let mut kit = self.little();
            for (x, z, tall) in [(-half, -deep, front), (half, -deep, front), (-half, deep, back), (half, deep, back)] {
                let foot = middle + vec3(0.96 * x, -0.1, 0.96 * z);
                kit.tube(&[foot, foot + Vec3::Y * (tall + 0.1)], &[0.035], 6, bamboo);
            }
            let wood = Paint::new(look::WOOD, [142, 108, 74]);
            kit.post(middle + vec3(0.0, 0.0, 0.1), vec3(0.8 * wide, 0.78, 0.8), wood);
            let mid = [middle.x - 0.36 * wide, middle.z - 0.2, middle.x + 0.36 * wide, middle.z + 0.3];
            kit.goods(mid, middle.y + 0.78, 4, dice);
        }
    }

    /// A heap of stones, as they lie wherever somebody wants to build.
    fn rubble(&mut self, middle: Vec3, wide: f32, dice: &mut Dice) {
        if !self.sees(0.5) {
            return;
        }
        let stone = Paint::new(look::ROCK, [150, 146, 136]).aged(0.3);
        let count = if self.near() { 22 } else { 7 };
        for one in 0..count {
            let way = Vec2::from_angle(dice.range(0.0, TAU)) * dice.unit().sqrt() * 0.5 * wide;
            let heap = (1.0 - way.length() / (0.5 * wide)) * 0.32 * wide;
            let size = dice.range(0.22, 0.5) * if self.near() { 1.0 } else { 1.7 };
            let at = middle + vec3(way.x, heap * dice.range(0.5, 1.0) - 0.05, 0.7 * way.y);
            let mut kit = self.at(at, dice.range(0.0, 3.0) + one as f32);
            kit.beam(vec3(-0.5 * size, 0.0, 0.0), vec3(0.45 * size, dice.range(0.0, 0.4) * size, 0.1 * size), 0.7 * size, 0.55 * size, stone);
        }
    }
}
