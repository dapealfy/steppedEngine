//! What stands around in streets and yards: scooters, bins and carts.

use glam::{Vec2, Vec3, vec3};

use crate::dice::Dice;
use crate::mesh::{Detail, Kit, Paint, look};

/// A slice through a body: how far along it lies, its lowest and its highest
/// point, and half its width at the bottom and at the top.
type Slice = (f32, f32, f32, f32, f32);

impl Kit<'_> {
    /// A smooth body along z through slices, with round edges.
    fn hull(&mut self, slices: &[Slice], paint: Paint) {
        let ring = |&(z, low, high, foot, head): &Slice| -> [Vec3; 8] {
            let (a, b) = (low + (high - low) * 0.25, low + (high - low) * 0.78);
            [
                vec3(-0.6 * foot, low, z),
                vec3(0.6 * foot, low, z),
                vec3(foot, a, z),
                vec3(head, b, z),
                vec3(0.62 * head, high, z),
                vec3(-0.62 * head, high, z),
                vec3(-head, b, z),
                vec3(-foot, a, z),
            ]
        };
        let rings: Vec<[Vec3; 8]> = slices.iter().map(ring).collect();
        for pair in rings.windows(2) {
            let middle = |ring: &[Vec3; 8]| ring.iter().sum::<Vec3>() / 8.0;
            let centre = 0.5 * (middle(&pair[0]) + middle(&pair[1]));
            for side in 0..8 {
                let next = (side + 1) % 8;
                let places = [pair[0][side], pair[0][next], pair[1][next], pair[1][side]];
                let out = 0.25 * places.iter().sum::<Vec3>() - centre;
                self.face(places, out, if side == 0 { 0.4 } else { 0.9 }, paint);
            }
        }
        for (ring, way) in [(rings.first(), Vec3::NEG_Z), (rings.last(), Vec3::Z)] {
            let Some(ring) = ring else { continue };
            for side in 1..7 {
                self.tri([ring[0], ring[side], ring[side + 1]], way, 0.8, paint);
            }
        }
    }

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

    /// A parked scooter. It stands on its foot, with its front towards -z.
    pub fn scooter(&mut self, foot: Vec3, turn: f32, dice: &mut Dice) {
        let colour = dice.pick(&[[30, 30, 32], [214, 212, 206], [150, 28, 30], [36, 62, 112], [96, 98, 100], [176, 140, 60], [30, 30, 32], [110, 24, 40]]);
        if self.detail > Detail::Middle {
            return;
        }
        let mut kit = self.at(foot, turn);
        let mut kit = kit.little();
        let paint = Paint::new(look::PAINT, colour).with([215, 0, 0]);
        let dark = Paint::new(look::PAINT, [38, 38, 40]).with([80, 0, 0]);
        // The rear with the engine below it, the shield, and the floor between them.
        kit.hull(&[(-0.02, 0.44, 0.60, 0.10, 0.11), (0.28, 0.38, 0.70, 0.15, 0.17), (0.62, 0.46, 0.74, 0.14, 0.16), (0.88, 0.62, 0.78, 0.06, 0.07)], paint);
        kit.hull(&[(-0.56, 0.34, 0.92, 0.10, 0.12), (-0.46, 0.30, 0.94, 0.19, 0.19), (-0.38, 0.28, 0.90, 0.18, 0.16)], paint);
        kit.hull(&[(-0.42, 0.27, 0.36, 0.15, 0.15), (0.06, 0.27, 0.36, 0.14, 0.14)], dark);
        if kit.near() {
            kit.hull(&[(-0.05, 0.68, 0.76, 0.09, 0.10), (0.18, 0.69, 0.82, 0.13, 0.14), (0.52, 0.72, 0.85, 0.12, 0.13), (0.78, 0.76, 0.85, 0.07, 0.08)], Paint::new(look::PAINT, [24, 24, 26]).with([40, 0, 0]));
            kit.hull(&[(0.16, 0.18, 0.40, 0.08, 0.09), (0.60, 0.20, 0.40, 0.09, 0.09)], dark);
            // Head with its lamp, handlebar and mirrors.
            kit.hull(&[(-0.58, 0.92, 1.02, 0.07, 0.09), (-0.46, 0.92, 1.08, 0.12, 0.11), (-0.36, 0.95, 1.05, 0.09, 0.07)], paint);
            kit.face([vec3(-0.07, 0.94, -0.595), vec3(0.07, 0.94, -0.595), vec3(0.08, 1.01, -0.59), vec3(-0.08, 1.01, -0.59)], Vec3::NEG_Z, 1.0, Paint::new(look::PAINT, [226, 226, 220]).with([240, 0, 0]));
            kit.tube(&[vec3(-0.33, 1.02, -0.30), vec3(-0.12, 1.02, -0.43), vec3(0.12, 1.02, -0.43), vec3(0.33, 1.02, -0.30)], &[0.017], 5, dark);
            for side in [-1.0, 1.0] {
                kit.beam(vec3(side * 0.2, 1.02, -0.40), vec3(side * 0.3, 1.22, -0.36), 0.012, 0.012, dark);
                kit.block_shaded(vec3(side * 0.31 - 0.06, 1.18, -0.375), vec3(side * 0.31 + 0.06, 1.26, -0.35), dark, [0.9, 1.0], true);
            }
            kit.hull(&[(-0.90, 0.46, 0.52, 0.03, 0.05), (-0.66, 0.54, 0.62, 0.06, 0.06), (-0.45, 0.44, 0.50, 0.04, 0.05)], paint);
            kit.tube(&[vec3(0.0, 0.29, -0.66), vec3(0.0, 0.8, -0.46)], &[0.035], 6, dark);
            kit.tube(&[vec3(0.12, 0.24, 0.42), vec3(0.14, 0.30, 0.92)], &[0.03, 0.045], 6, Paint::new(look::PAINT, [92, 92, 94]).with([140, 0, 0]));
            kit.block(vec3(-0.07, 0.42, 0.90), vec3(0.07, 0.56, 0.915), Paint::new(look::PAINT, [36, 36, 40]).with([60, 0, 0]));
            kit.beam(vec3(-0.08, 0.26, 0.16), vec3(-0.2, 0.0, 0.10), 0.025, 0.025, dark);
        }
        kit.wheel(vec3(0.0, 0.28, -0.66), 0.28, 0.05);
        kit.wheel(vec3(0.0, 0.28, 0.60), 0.28, 0.055);
    }

    /// Scooters side by side, as they are parked in front of a shop. They stand
    /// across the row, which runs from one place to another.
    pub fn scooters(&mut self, from: Vec3, to: Vec3, count: usize, turn: f32, dice: &mut Dice) {
        if self.detail > Detail::Middle || count == 0 {
            return;
        }
        for one in 0..count {
            let t = (one as f32 + 0.5) / count as f32;
            let place = from.lerp(to, t) + vec3(dice.range(-0.08, 0.08), 0.0, dice.range(-0.12, 0.12));
            let turn = turn + dice.range(-0.14, 0.14) + if dice.chance(0.2) { std::f32::consts::PI } else { 0.0 };
            self.scooter(place, turn, dice);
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
