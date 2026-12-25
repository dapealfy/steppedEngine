//! What waits in the yard for its boat, and what the work of a harbour leaves standing about:
//! containers, sacks on pallets, timber and bamboo, and fish that dries in the sun.

use std::f32::consts::{FRAC_PI_2, TAU};

use glam::{Vec2, Vec3, vec2, vec3};
use studio_core::Lamp;

use super::things::{BLUE_ROPE, ROPE, own};
use super::{BULB, GREY_STEEL, RUBBER, RUST, TIMBER};
use crate::dice::Dice;
use crate::mesh::{Kit, Paint, look};

impl Kit<'_> {
    /// A steel container, 6 m long, with its doors at the right end.
    pub(super) fn container(&mut self, foot: Vec3, turn: f32, colour: [u8; 3]) {
        let (half, tall) = (vec2(3.03, 1.22), 2.59);
        let sheet = Paint::new(look::IRON, colour).aged(0.75);
        let steel = Paint::new(look::PAINT, colour).aged(0.75).with([35, 0, 0]).shaded(0.82);
        let mut kit = self.at(foot, turn);
        kit.block(vec3(-half.x + 0.05, 0.16, -half.y + 0.05), vec3(half.x - 0.05, tall - 0.04, half.y - 0.05), sheet);
        if !kit.sees(0.15) {
            return;
        }
        for x in [-half.x, half.x - 0.16] {
            for z in [-half.y, half.y - 0.16] {
                kit.block(vec3(x, 0.0, z), vec3(x + 0.16, tall, z + 0.16), steel);
            }
        }
        for z in [-half.y, half.y - 0.10] {
            kit.block_shaded(vec3(-half.x, 0.06, z), vec3(half.x, 0.22, z + 0.10), steel, [0.5, 0.7], true);
            kit.block_shaded(vec3(-half.x, tall - 0.12, z), vec3(half.x, tall, z + 0.10), steel, [0.8, 1.0], true);
        }
        for x in [-half.x, half.x - 0.10] {
            kit.block_shaded(vec3(x, tall - 0.12, -half.y), vec3(x + 0.10, tall, half.y), steel, [0.8, 1.0], true);
        }
        if !kit.near() {
            return;
        }
        // The doors, with the bars that lock them.
        kit.block(vec3(half.x - 0.08, 0.2, -half.y + 0.14), vec3(half.x - 0.02, tall - 0.12, half.y - 0.14), steel.shaded(1.12));
        let mut kit = kit.little();
        kit.block(vec3(half.x - 0.03, 0.2, -0.012), vec3(half.x - 0.012, tall - 0.12, 0.012), RUBBER);
        for z in [-0.82, -0.34, 0.34, 0.82] {
            let at = |y: f32| vec3(half.x + 0.015, y, z);
            kit.tube(&[at(0.22), at(tall - 0.14)], &[0.018], 6, GREY_STEEL);
            kit.beam(at(1.05), at(1.05) + Vec3::Z * 0.30 * -z.signum(), 0.02, 0.035, GREY_STEEL);
            for y in [0.42, 1.30, 2.15] {
                kit.block(at(y) - vec3(0.02, 0.03, 0.04), at(y) + vec3(0.012, 0.03, 0.04), steel);
            }
        }
    }

    /// Two layers of boards on which goods are lifted.
    fn pallet(&mut self) {
        let wood = TIMBER.shaded(1.1);
        if !self.near() {
            return self.block(vec3(-0.6, 0.0, -0.5), vec3(0.6, 0.14, 0.5), wood);
        }
        for z in [-0.44, 0.0, 0.44] {
            self.block(vec3(-0.6, 0.0, z - 0.05), vec3(0.6, 0.11, z + 0.05), wood.shaded(0.8));
        }
        for plank in 0..7 {
            let x = -0.6 + 0.18 * plank as f32;
            self.block(vec3(x, 0.11, -0.5), vec3(x + 0.12, 0.135, 0.5), wood);
        }
    }

    /// Sacks on a pallet, `layers` high.
    pub(super) fn sacks(&mut self, foot: Vec3, turn: f32, layers: usize, colour: [u8; 3], dice: &mut Dice) {
        let dice = &mut own(dice, foot);
        const HIGH: f32 = 0.17;
        self.firm_box(foot - vec3(0.5, 0.0, 0.5), foot + vec3(0.5, 0.14 + HIGH * layers as f32, 0.5), true);
        if !self.sees(1.2) {
            return;
        }
        let paint = Paint::new(look::CLOTH, colour).aged(0.5);
        let mut kit = self.at(foot, turn);
        kit.pallet();
        for layer in 0..layers {
            // Every other layer lies across the one below.
            let mut own = kit.at(Vec3::Y * (0.135 + HIGH * layer as f32), if layer % 2 == 0 { 0.0 } else { FRAC_PI_2 });
            for one in 0..6 {
                let place = vec3(-0.39 + 0.39 * (one % 3) as f32, 0.0, if one < 3 { -0.27 } else { 0.27 });
                let place = place + vec3(dice.range(-0.02, 0.02), 0.0, dice.range(-0.03, 0.03));
                sack(&mut own.at(place, dice.range(-0.06, 0.06)), HIGH, paint.shaded(dice.range(0.86, 1.06)));
            }
        }
    }

    /// Goods below a sheet of blue plastic that is tied down with rope. `size` is all of it.
    pub(super) fn covered(&mut self, foot: Vec3, turn: f32, size: Vec3, colour: [u8; 3], dice: &mut Dice) {
        let dice = &mut own(dice, foot);
        self.firm_box(foot - vec3(0.4 * size.x, 0.0, 0.4 * size.z), foot + vec3(0.4 * size.x, 0.9 * size.y, 0.4 * size.z), true);
        if !self.sees(size.max_element()) {
            return;
        }
        let mut kit = self.at(foot, turn);
        let waves: [f32; 3] = std::array::from_fn(|_| dice.range(0.0, TAU));
        let square = |v: f32, power: f32| v.signum() * v.abs().powf(power);
        let shape = |u: f32, v: f32| {
            let angle = u * TAU;
            // From its edge on the ground up over the goods to the middle on top.
            let (out, up) = if v < 0.62 { (1.0 - 0.10 * v, v / 0.62) } else { ((1.0 - v) / 0.38 * 0.938, 1.0) };
            let folds = 1.0 + 0.035 * (7.0 * angle + waves[0]).sin() * (1.0 - v);
            let lumps = 1.0 + 0.05 * (3.0 * angle + 5.0 * out + waves[1]).sin() + 0.04 * (6.0 * out - 2.0 * angle + waves[2]).sin();
            let flat = vec2(square(angle.cos(), 0.35), square(angle.sin(), 0.35)) * out * folds * 0.5;
            vec3(flat.x * size.x, up * size.y * if v > 0.5 { lumps } else { 1.0 }, flat.y * size.z)
        };
        let paint = Paint::new(look::CLOTH, colour).aged(0.6);
        let faces = if kit.near() { [24, 8] } else { [12, 5] };
        let middle = Vec3::Y * 0.4 * size.y;
        kit.surface(faces, vec2(2.0 * (size.x + size.z), size.y + 0.5 * size.x), &shape, &|at| at - middle, 0.85, paint);
        if kit.near() {
            for z in [-0.22, 0.22] {
                let rope = [vec2(-0.49, 0.05), vec2(-0.47, 0.98), vec2(-0.2, 1.08), vec2(0.2, 1.08), vec2(0.47, 0.98), vec2(0.49, 0.05)];
                let line: Vec<Vec3> = rope.map(|it| vec3(it.x * size.x, it.y * size.y, z * size.z)).to_vec();
                kit.little().tube(&line, &[0.012], 5, if z > 0.0 { ROPE } else { BLUE_ROPE });
            }
        }
    }

    /// Beams for a boat builder on Lombok, `long` metres, in layers with laths between them.
    pub(super) fn timber(&mut self, foot: Vec3, turn: f32, long: f32, layers: usize, dice: &mut Dice) {
        let dice = &mut own(dice, foot);
        let high = 0.17 * layers as f32;
        self.firm_box(foot - vec3(0.7, 0.0, 0.7), foot + vec3(0.7, high, 0.7), true);
        if !self.sees(long) {
            return;
        }
        let mut kit = self.at(foot, turn);
        let wood = Paint::new(look::WOOD, [158, 116, 76]).aged(0.4);
        if !kit.sees(0.15) {
            return kit.block(vec3(-0.5 * long, 0.0, -0.65), vec3(0.5 * long, high, 0.65), wood);
        }
        for layer in 0..layers {
            let low = 0.17 * layer as f32;
            for x in [-0.36, 0.0, 0.36] {
                kit.block(vec3(x * long - 0.03, low, -0.64), vec3(x * long + 0.03, low + 0.05, 0.64), wood.shaded(0.7));
            }
            for one in 0..6 {
                let z = -0.62 + 0.21 * one as f32;
                let (a, b) = (dice.range(-0.12, 0.06), dice.range(-0.06, 0.12));
                kit.block_shaded(vec3(-0.5 * long + a, low + 0.05, z), vec3(0.5 * long + b, low + 0.17, z + 0.185), wood.shaded(dice.range(0.82, 1.1)), [0.6, 0.95], true);
            }
        }
    }

    /// A bundle of bamboo poles that leans on nothing: it lies on the ground.
    pub(super) fn bamboo(&mut self, foot: Vec3, turn: f32, long: f32, dice: &mut Dice) {
        let dice = &mut own(dice, foot);
        if !self.sees(long) {
            return;
        }
        let mut kit = self.at(foot, turn);
        let sides = kit.sides(7);
        for (row, count) in [6, 5, 3].into_iter().enumerate() {
            for one in 0..count {
                let z = (one as f32 - 0.5 * (count - 1) as f32) * 0.105;
                let y = 0.05 + 0.088 * row as f32;
                let ends = [dice.range(-0.3, 0.1), dice.range(-0.1, 0.4)];
                let paint = Paint::new(look::BAMBOO, dice.pick(&[[178, 156, 96], [158, 148, 84], [190, 170, 116]])).aged(0.4);
                let line = [vec3(-0.5 * long + ends[0], y, z), vec3(0.5 * long + ends[1], y + dice.range(0.0, 0.05), z + dice.range(-0.03, 0.03))];
                kit.tube(&line, &[0.05, 0.036], sides, paint);
            }
        }
    }

    /// A low table of bamboo on which small fish dry in the sun.
    pub(super) fn drying(&mut self, foot: Vec3, turn: f32, dice: &mut Dice) {
        let dice = &mut own(dice, foot);
        const HALF: Vec2 = vec2(1.15, 0.6);
        const HIGH: f32 = 0.82;
        self.firm_box(foot - vec3(0.6, 0.0, 0.6), foot + vec3(0.6, HIGH, 0.6), true);
        if !self.sees(2.0) {
            return;
        }
        let mut kit = self.at(foot, turn);
        let pole = Paint::new(look::BAMBOO, [172, 150, 98]).aged(0.5);
        let sides = kit.sides(6);
        for x in [-HALF.x + 0.12, HALF.x - 0.12] {
            for z in [-HALF.y + 0.1, HALF.y - 0.1] {
                kit.tube(&[vec3(x, -0.1, z), vec3(x, HIGH, z)], &[0.028], sides, pole);
            }
            kit.tube(&[vec3(x, HIGH - 0.05, -HALF.y), vec3(x, HIGH - 0.05, HALF.y)], &[0.024], sides, pole);
        }
        kit.block_shaded(vec3(-HALF.x, HIGH - 0.02, -HALF.y), vec3(HALF.x, HIGH, HALF.y), Paint::new(look::CLOTH, [44, 104, 92]).aged(0.6), [0.7, 0.95], true);
        for z in [-HALF.y, HALF.y] {
            kit.tube(&[vec3(-HALF.x - 0.05, HIGH + 0.015, z), vec3(HALF.x + 0.05, HIGH + 0.015, z)], &[0.024], sides, pole);
        }
        if !kit.near() {
            return;
        }
        let mut kit = kit.little();
        for one in 0..60 {
            let place = vec3(-1.03 + 0.186 * (one % 12) as f32, HIGH + 0.006, -0.42 + 0.21 * (one / 12) as f32);
            if dice.chance(0.12) {
                continue;
            }
            let place = place + vec3(dice.range(-0.03, 0.03), 0.0, dice.range(-0.03, 0.03));
            let along = Vec2::from_angle(dice.range(-0.4, 0.4) + FRAC_PI_2) * 0.085;
            let aside = along.perp() * 0.26;
            let at = |it: Vec2| place + vec3(it.x, 0.0, it.y);
            let silver = Paint::new(look::PAINT, dice.pick(&[[168, 172, 170], [148, 150, 146], [186, 180, 162]])).with([130, 0, 0]);
            kit.face([at(along), at(aside), at(-0.8 * along), at(-aside)], Vec3::Y, 0.95, silver);
            // The tail.
            kit.tri([at(-0.7 * along), at(-1.25 * along + 0.7 * aside), at(-1.25 * along - 0.7 * aside)], Vec3::Y, 0.95, silver.shaded(0.8));
        }
    }

    /// A rack on which a net hangs, to dry and to be mended.
    pub(super) fn hung_net(&mut self, foot: Vec3, turn: f32, long: f32, colour: [u8; 3], dice: &mut Dice) {
        let dice = &mut own(dice, foot);
        if !self.sees(long) {
            return;
        }
        let mut kit = self.at(foot, turn);
        let sides = kit.sides(6);
        let half = 0.5 * long;
        for x in [-half, half] {
            kit.tube(&[vec3(x, -0.2, 0.0), vec3(x, 1.95, 0.0)], &[0.04], sides, TIMBER);
        }
        kit.tube(&[vec3(-half - 0.2, 1.88, 0.0), vec3(half + 0.2, 1.88, 0.0)], &[0.035], sides, TIMBER);
        let waves = [dice.range(0.0, TAU), dice.range(0.0, TAU)];
        let paint = Paint::new(look::THATCH, colour).aged(0.4);
        for side in [-1.0, 1.0] {
            let shape = |u: f32, v: f32| {
                let x = -half + 0.15 + (long - 0.3) * u;
                let low = 0.55 + 0.22 * (5.0 * u + waves[0]).sin() + 0.10 * (13.0 * u + waves[1]).sin();
                let out = 0.05 + 0.10 * v * (1.0 + 0.8 * (17.0 * u + waves[1]).sin());
                vec3(x, 1.92 + (low - 1.92) * v, side * out)
            };
            let faces = if kit.near() { [18, 4] } else { [6, 2] };
            kit.surface(faces, vec2(long, 1.4), &shape, &|_| Vec3::Z * side, 0.8, paint);
        }
    }

    /// A wooden kiosk, closed on three sides, which sells what fits into it. Its counter is
    /// towards z.
    pub(super) fn kiosk(&mut self, foot: Vec3, turn: f32, colour: [u8; 3], dice: &mut Dice) {
        let dice = &mut own(dice, foot);
        const TALL: f32 = 2.15;
        const HALF: Vec2 = vec2(0.95, 0.6);
        let mut kit = self.at(foot, turn);
        kit.lamp(vec3(0.0, TALL - 0.1, HALF.y - 0.1), Lamp::WARM * 2.5, 5.0);
        kit.firm_box(vec3(-HALF.x, 0.0, -HALF.y), vec3(HALF.x, 2.0, HALF.y + 0.1), true);
        if !kit.sees(1.2) {
            return;
        }
        let boards = Paint::new(look::WOOD, colour).aged(0.6);
        kit.block(vec3(-HALF.x, 0.06, -HALF.y), vec3(HALF.x, 0.92, HALF.y), boards);
        kit.block(vec3(-HALF.x, 0.92, -HALF.y), vec3(HALF.x, TALL, -HALF.y + 0.04), boards);
        for x in [-HALF.x, HALF.x - 0.04] {
            kit.block(vec3(x, 0.92, -HALF.y), vec3(x + 0.04, TALL, HALF.y - 0.2), boards);
        }
        // Its roof of iron sheets rises towards those who buy.
        let iron = Paint::new(look::IRON, [128, 116, 104]).aged(0.8);
        let (low, high, front) = (TALL + 0.01, TALL + 0.34, HALF.y + 0.75);
        let out = HALF.x + 0.2;
        let sheet = [vec3(-out, low, -HALF.y - 0.2), vec3(out, low, -HALF.y - 0.2), vec3(out, high, front), vec3(-out, high, front)];
        kit.face(sheet, Vec3::Y, 1.0, iron);
        kit.face(sheet.map(|it| it - Vec3::Y * 0.02), Vec3::NEG_Y, 0.4, iron.shaded(0.7));
        if !kit.sees(0.2) {
            return;
        }
        for x in [-HALF.x + 0.03, HALF.x - 0.03] {
            kit.post(vec3(x, 0.9, HALF.y - 0.04), vec3(0.05, TALL - 0.78, 0.05), TIMBER);
            kit.beam(vec3(x, TALL - 0.35, HALF.y - 0.04), vec3(x, high - 0.05, front - 0.05), 0.04, 0.05, TIMBER);
        }
        kit.block(vec3(-HALF.x - 0.05, 0.92, HALF.y - 0.4), vec3(HALF.x + 0.05, 0.96, HALF.y + 0.2), TIMBER.shaded(1.15));
        let back = -HALF.y + 0.06;
        kit.picture(vec2(HALF.x - 0.06, back), vec2(-HALF.x + 0.06, back), 0.98, TALL - 0.06, [0.1, 0.0, 0.8, 0.5], Paint::new(look::SHELVES, [255; 3]));
        if kit.near() {
            small_wares(&mut kit.little(), HALF, high - 0.10, front - 0.10, dice);
            kit.little().lathe(vec3(0.0, TALL - 0.12, HALF.y - 0.1), &[(0.0, 0.0), (0.03, 0.02), (0.03, 0.06), (0.012, 0.10)], 8, BULB);
        }
    }

    /// An old handcart with two wheels and a flat bed.
    pub(super) fn cart(&mut self, foot: Vec3, turn: f32) {
        if !self.sees(1.8) {
            return;
        }
        let mut kit = self.at(foot, turn);
        kit.block_shaded(vec3(-0.45, 0.48, -0.8), vec3(0.45, 0.54, 0.7), TIMBER, [0.6, 0.95], true);
        for x in [-0.42, 0.42] {
            kit.beam(vec3(x, 0.45, 0.7), vec3(x, 0.92, 1.35), 0.05, 0.05, TIMBER);
            kit.little().beam(vec3(x, 0.02, 0.55), vec3(x, 0.48, 0.5), 0.05, 0.05, TIMBER);
            wheel(&mut kit, vec3(1.22 * x, 0.32, -0.25), 0.32);
        }
        kit.beam(vec3(-0.42, 0.92, 1.35), vec3(0.42, 0.92, 1.35), 0.04, 0.04, RUST);
    }
}

/// Jars with sweets on the counter of a kiosk, and strips of small packets that hang below its roof.
fn small_wares(kit: &mut Kit<'_>, half: Vec2, high: f32, front: f32, dice: &mut Dice) {
    const PACKETS: [[u8; 3]; 7] = [[196, 40, 36], [226, 176, 44], [48, 120, 74], [52, 92, 168], [224, 222, 212], [206, 104, 40], [122, 62, 128]];
    for jar in 0..6 {
        let foot = vec3(-half.x + 0.16 + 0.3 * jar as f32, 0.96, half.y + 0.06 + dice.range(-0.03, 0.03));
        let sweets = Paint::new(look::PAINT, dice.pick(&PACKETS)).with([190, 0, 0]);
        kit.lathe(foot, &[(0.07, 0.0), (0.075, 0.02), (0.075, 0.15), (0.055, 0.17)], 10, sweets);
        kit.lathe(foot + Vec3::Y * 0.17, &[(0.06, 0.0), (0.06, 0.03), (0.0, 0.035)], 10, Paint::new(look::PAINT, [188, 44, 40]).with([80, 0, 0]));
    }
    let pale = Paint::new(look::PAINT, [226, 218, 196]).with([120, 0, 0]);
    for strip in 0..10 {
        let x = -half.x - 0.05 + 0.21 * strip as f32;
        let colour = Paint::new(look::PAINT, dice.pick(&PACKETS)).with([150, 0, 0]);
        let count = 4 + dice.below(4);
        for packet in 0..count {
            let top = high - 0.02 - 0.085 * packet as f32;
            let swing = front + 0.012 * (packet as f32 * 1.7 + strip as f32).sin();
            for out in [Vec3::Z, Vec3::NEG_Z] {
                // What is in it stands on a pale field, and its upper edge is pressed flat.
                for (layer, [left, low, right, high], paint) in [(0.0_f32, [0.0, 0.0, 0.070, 0.078], colour), (1.0, [0.009, 0.016, 0.061, 0.050], pale), (1.0, [0.0, 0.066, 0.070, 0.078], colour.shaded(0.62))] {
                    let at = |right: f32, up: f32| vec3(x + right, top - 0.078 + up, swing) + out * 0.0012 * layer;
                    kit.face([at(left, low), at(right, low), at(right, high), at(left, high)], out, 0.85, paint);
                }
            }
        }
    }
}

/// A sack as it lies in a stack: 0.52 m long.
fn sack(kit: &mut Kit<'_>, high: f32, paint: Paint) {
    let half = vec3(0.185, 0.5 * high, 0.255);
    if !kit.near() {
        return kit.block(vec3(-half.x, 0.0, -half.z), vec3(half.x, high, half.z), paint);
    }
    let square = |v: f32| v.signum() * v.abs().powf(0.55);
    let shape = |u: f32, v: f32| {
        let (around, up) = (u * TAU, (v - 0.5) * std::f32::consts::PI);
        let out = up.cos().max(0.0).powf(0.4);
        vec3(half.x * out * square(around.cos()), half.y + half.y * square(up.sin()), half.z * out * square(around.sin()))
    };
    let middle = Vec3::Y * half.y;
    kit.surface([10, 5], vec2(1.4, 0.35), &shape, &|at| at - middle, 0.8, paint);
}

/// A wheel with a tyre, whose axle runs along x.
fn wheel(kit: &mut Kit<'_>, middle: Vec3, radius: f32) {
    let sides = kit.sides(16);
    for (out, wide, paint) in [(radius, 0.06, RUBBER), (0.72 * radius, 0.066, RUST)] {
        let ring = |x: f32| -> Vec<Vec3> { (0..sides).map(|it| Vec2::from_angle(it as f32 / sides as f32 * TAU) * out).map(|it| middle + vec3(x, it.x, it.y)).collect() };
        let (left, right) = (ring(-0.5 * wide), ring(0.5 * wide));
        for one in 0..sides {
            let next = (one + 1) % sides;
            kit.face([left[one], left[next], right[next], right[one]], left[one].with_x(0.0) - middle.with_x(0.0), 0.7, paint);
        }
        kit.fan(&left, Vec3::NEG_X, 0.7, paint);
        kit.fan(&right, Vec3::X, 0.7, paint);
    }
}
