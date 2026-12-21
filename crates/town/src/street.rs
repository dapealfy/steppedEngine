//! What stands around in streets and yards: bins, carts and posts. There are no
//! vehicles, because the game brings its own that one can ride.

use glam::{Vec2, Vec3, vec3};

use crate::dice::Dice;
use crate::mesh::{Kit, Paint, look};

impl Kit<'_> {
    /// A wheel whose axle runs along x.
    fn wheel(&mut self, middle: Vec3, radius: f32, thick: f32) {
        let tyre = Paint::new(look::PAINT, [28, 28, 30]).with([50, 0, 0]);
        let rim = Paint::new(look::PAINT, [120, 122, 124]).with([150, 0, 0]);
        let steps = self.sides(14);
        let line: Vec<Vec3> = (0..=steps)
            .map(|step| Vec2::from_angle(step as f32 / steps as f32 * std::f32::consts::TAU))
            .map(|it| middle + vec3(0.0, it.x, it.y) * (radius - thick))
            .collect();
        self.tube(&line, &[thick], if self.near() { 6 } else { 4 }, tyre);
        if self.near() {
            for spoke in 0..5 {
                let way = Vec2::from_angle(spoke as f32 / 5.0 * std::f32::consts::TAU);
                self.beam(middle, middle + vec3(0.0, way.x, way.y) * (radius - thick), 0.035, 0.035, rim);
            }
            self.tube(&[middle - Vec3::X * 0.06, middle + Vec3::X * 0.06], &[0.05], 6, rim);
        }
    }

    /// Bins and bags beside a gate.
    pub fn rubbish(&mut self, foot: Vec3, dice: &mut Dice) {
        if !self.near() {
            return;
        }
        let mut kit = self.little();
        let colour = dice.pick(&[[44, 84, 52], [40, 40, 42], [150, 56, 40], [48, 70, 110]]);
        let bin = Paint::new(look::PAINT, colour).with([50, 0, 0]);
        kit.lathe(foot, &[(0.20, 0.0), (0.24, 0.52), (0.26, 0.54), (0.25, 0.60), (0.0, 0.62)], 10, bin);
        for _ in 0..1 + dice.below(3) {
            let at = foot + vec3(dice.range(-0.6, 0.6), 0.0, dice.range(-0.12, 0.12));
            let size = dice.range(0.16, 0.27);
            let paint = Paint::new(look::PAINT, dice.pick(&[[24, 24, 26], [210, 208, 200], [30, 30, 34]])).with([120, 0, 0]);
            kit.lathe(at, &[(0.8 * size, 0.0), (1.05 * size, 0.6 * size), (0.75 * size, 1.4 * size), (0.18 * size, 1.8 * size), (0.32 * size, 2.05 * size), (0.0, 2.1 * size)], 8, paint);
        }
    }

    /// Posts along the back of a pavement that keep cars off a forecourt: striped
    /// ones of steel, or stakes of bamboo.
    pub fn posts(&mut self, first: Vec3, count: usize, dice: &mut Dice) {
        if !self.near() {
            return;
        }
        let mut kit = self.little();
        let steel = dice.chance(0.6);
        for number in 0..count {
            let foot = first + Vec3::X * (1.35 * number as f32 + dice.range(-0.12, 0.12));
            if steel {
                let (black, yellow) = ([26, 26, 28], [226, 178, 30]);
                for band in 0..6 {
                    let paint = Paint::new(look::PAINT, if band % 2 == 0 { yellow } else { black }).with([70, 0, 0]);
                    let low = foot + Vec3::Y * (0.14 * band as f32 - 0.02);
                    kit.lathe(low, &[(0.042, 0.0), (0.042, 0.14), (if band == 5 { 0.0 } else { 0.042 }, 0.145)], 8, paint);
                }
            } else {
                let bamboo = Paint::new(look::BAMBOO, [176, 148, 96]);
                let lean = vec3(dice.range(-0.06, 0.06), dice.range(0.75, 1.0), dice.range(-0.06, 0.06));
                kit.tube(&[foot - Vec3::Y * 0.05, foot + lean], &[0.032], 6, bamboo);
            }
        }
    }

    /// A cart from which somebody sells soup or fried rice, with a roof and a glass box.
    pub fn food_cart(&mut self, foot: Vec3, turn: f32, sign: usize, dice: &mut Dice) {
        if !self.sees(0.9) {
            return;
        }
        let mut kit = self.at(foot, turn);
        let colour = dice.pick(&[[36, 92, 150], [176, 40, 36], [44, 112, 68], [206, 160, 60]]);
        let paint = Paint::new(look::PAINT, colour).with([90, 0, 0]);
        let wood = Paint::new(look::WOOD, [132, 92, 60]);
        kit.block_shaded(vec3(-0.8, 0.42, -0.32), vec3(0.8, 0.98, 0.32), paint, [0.7, 0.9], true);
        let glass = Paint::new(look::JOINERY, [206, 204, 196]).with([40, 28, 0]);
        kit.block_shaded(vec3(-0.75, 0.98, -0.3), vec3(0.1, 1.5, 0.3), glass, [0.8, 1.0], false);
        kit.block_shaded(vec3(-0.95, 2.0, -0.5), vec3(0.95, 2.06, 0.5), paint.shaded(0.9), [0.6, 1.0], true);
        kit.sign(vec3(0.0, 1.8, -0.42), 1.5, sign, false);
        if kit.near() {
            let mut kit = kit.little();
            for (x, z) in [(-0.76, -0.28), (0.76, -0.28), (0.76, 0.28), (-0.76, 0.28)] {
                kit.beam(vec3(x, 0.95, z), vec3(x, 2.02, z), 0.035, 0.035, wood);
            }
            kit.wheel(vec3(-0.38, 0.3, -0.36), 0.3, 0.03);
            kit.wheel(vec3(-0.38, 0.3, 0.36), 0.3, 0.03);
            kit.beam(vec3(0.6, 0.45, 0.0), vec3(0.6, 0.0, 0.0), 0.05, 0.05, wood);
            let pot = Paint::new(look::PAINT, [170, 172, 174]).with([180, 0, 0]);
            kit.lathe(vec3(0.42, 0.98, 0.0), &[(0.16, 0.0), (0.18, 0.05), (0.18, 0.22), (0.19, 0.24), (0.06, 0.30), (0.0, 0.33)], 10, pot);
        }
    }
}
