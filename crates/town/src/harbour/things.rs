//! What lies about in a harbour in many copies: tyres that hang as fenders, bollards, drums, crates
//! of fish, nets and ropes. Each is made of few triangles.

use std::f32::consts::{FRAC_PI_2, TAU};

use glam::{Vec2, Vec3, vec2, vec3};

use super::{RUBBER, RUST};
use crate::dice::Dice;
use crate::mesh::{Kit, Paint, look};
use crate::props::Prop;

/// Rope of coconut fibre, and the blue one of plastic that has taken its place.
pub(super) const ROPE: Paint = Paint::new(look::PAINT, [158, 134, 94]).aged(0.5).with([5, 0, 0]);
pub(super) const BLUE_ROPE: Paint = Paint::new(look::PAINT, [38, 96, 156]).aged(0.5).with([30, 0, 0]);

/// Dice of its own for what stands at a place, so that it looks the same whether its neighbours are
/// drawn in detail or not.
pub(super) fn own(dice: &Dice, place: Vec3) -> Dice {
    let [x, z] = [place.x, place.z].map(|it| (it * 64.0).round() as i32 as u32);
    dice.fork(x ^ z.rotate_left(16))
}

impl Kit<'_> {
    /// A thing of which there may be a model already. Until then `stand_in` builds it.
    pub(super) fn thing(&mut self, prop: Prop, place: Vec3, turn: f32, stand_in: impl FnOnce(&mut Kit<'_>)) {
        if prop.shape().missing {
            stand_in(&mut self.at(place, turn));
        } else {
            self.prop(prop, place, turn);
        }
    }

    /// A thing that is left out as long as there is no model of it.
    pub(super) fn extra(&mut self, prop: Prop, place: Vec3, turn: f32) {
        self.thing(prop, place, turn, |_| ());
    }

    /// An old tyre that hangs on a rope before a wall. `place` is its middle on the wall, which it
    /// faces along z.
    pub(super) fn tyre(&mut self, place: Vec3, turn: f32, rope: f32) {
        if !self.sees(0.6) {
            return;
        }
        let mut kit = self.at(place, turn);
        let mut radius = 0.35;
        if Prop::Tyre.shape().missing {
            let (around, sides) = if kit.near() { (14, 7) } else { (8, 4) };
            ring(&mut kit, Vec3::Z * -0.13, vec2(0.25, 0.25), [0.105, 0.13], [around, sides], RUBBER);
        } else {
            let size = Prop::Tyre.size();
            radius = 0.5 * size.y;
            kit.prop(Prop::Tyre, vec3(0.0, -radius, -0.5 * size.z - 0.01), 0.0);
        }
        if kit.near() && rope > radius {
            for (low, high) in [(-0.02, -0.02), (0.04, 0.03)] {
                kit.little().tube(&[vec3(low, 0.62 * radius, -0.13), vec3(high, rope, 0.0)], &[0.013], 4, ROPE);
            }
        }
    }

    /// The iron mushroom to which ships are tied.
    pub(super) fn bollard(&mut self, foot: Vec3) {
        if !Prop::Bollard.shape().missing {
            return self.prop(Prop::Bollard, foot, 0.7 * foot.z);
        }
        self.firm_box(foot - vec3(0.17, 0.0, 0.17), foot + vec3(0.17, 0.5, 0.17), true);
        if self.sees(0.5) {
            let sides = self.sides(12);
            let profile = [(0.24, 0.0), (0.24, 0.05), (0.15, 0.09), (0.13, 0.30), (0.21, 0.37), (0.22, 0.44), (0.12, 0.50), (0.0, 0.51)];
            self.lathe(foot, &profile, sides, RUST);
        }
    }

    /// Three drums that stand together.
    pub(super) fn drums(&mut self, foot: Vec3, turn: f32, colours: [[u8; 3]; 3]) {
        self.thing(Prop::Drums, foot, turn, |kit| {
            for (colour, (x, z)) in colours.into_iter().zip([(-0.31, 0.16), (0.31, 0.20), (0.02, -0.34)]) {
                kit.drum(vec3(x, 0.0, z), colour);
            }
        });
    }

    /// A drum of oil, or what was one.
    fn drum(&mut self, foot: Vec3, colour: [u8; 3]) {
        self.firm_box(foot - vec3(0.26, 0.0, 0.26), foot + vec3(0.26, 0.88, 0.26), true);
        if !self.sees(0.8) {
            return;
        }
        let paint = Paint::new(look::PAINT, colour).aged(0.7).with([50, 0, 0]);
        let sides = self.sides(14);
        let mut profile = vec![(0.285, 0.0)];
        if self.near() {
            for band in [0.29, 0.59] {
                profile.extend([(0.285, band - 0.03), (0.305, band), (0.285, band + 0.03)]);
            }
        }
        profile.extend([(0.285, 0.86), (0.295, 0.88), (0.27, 0.88), (0.265, 0.86), (0.0, 0.86)]);
        self.lathe(foot, &profile, sides, paint);
    }

    /// Two stacks of crates with what was caught last night.
    pub(super) fn fish(&mut self, foot: Vec3, turn: f32, dice: &Dice) {
        const COLOURS: [[u8; 3]; 4] = [[36, 92, 160], [52, 128, 92], [196, 58, 46], [222, 178, 52]];
        self.thing(Prop::FishCrates, foot, turn, |kit| {
            for x in [-0.34, 0.34] {
                kit.crates(vec3(x, 0.0, 0.0), FRAC_PI_2, 3, &COLOURS, &mut own(dice, foot + Vec3::X * x));
            }
        });
    }

    /// A stack of plastic crates for fish, `count` high.
    fn crates(&mut self, foot: Vec3, turn: f32, count: usize, colours: &[[u8; 3]], dice: &mut Dice) {
        let dice = &mut own(dice, foot);
        const HIGH: f32 = 0.29;
        const HALF: Vec2 = vec2(0.31, 0.21);
        self.firm_box(foot - vec3(0.24, 0.0, 0.24), foot + vec3(0.24, HIGH * count as f32, 0.24), true);
        for one in 0..count {
            let colour = dice.pick(colours);
            let lean = turn + dice.range(-0.09, 0.09);
            let shift = vec3(dice.range(-0.02, 0.02), HIGH * one as f32, dice.range(-0.02, 0.02));
            if !self.sees(0.5) {
                continue;
            }
            let mut kit = self.at(foot + shift, lean);
            let paint = Paint::new(look::PAINT, colour).aged(0.5).with([60, 0, 0]);
            if kit.near() {
                let inside = paint.shaded(0.5);
                kit.level([-HALF.x, -HALF.y, HALF.x, HALF.y], 0.05, 0.35, inside);
                for side in [-1.0, 1.0] {
                    kit.block(vec3(-HALF.x, 0.0, side * HALF.y - 0.012), vec3(HALF.x, HIGH - 0.03, side * HALF.y + 0.012), paint);
                    kit.block(vec3(side * HALF.x - 0.012, 0.0, -HALF.y), vec3(side * HALF.x + 0.012, HIGH - 0.03, HALF.y), paint);
                    // The rim, and a dark slot to hold it by.
                    kit.little().block(vec3(-HALF.x - 0.02, HIGH - 0.06, side * (HALF.y + 0.012) - 0.014), vec3(HALF.x + 0.02, HIGH - 0.02, side * (HALF.y + 0.012) + 0.014), paint);
                    let grip = side * (HALF.x + 0.014);
                    let ends = if side > 0.0 { [vec2(grip, -0.06), vec2(grip, 0.06)] } else { [vec2(grip, 0.06), vec2(grip, -0.06)] };
                    kit.little().upright(ends[0], ends[1], 0.15, 0.19, [0.4, 0.4], paint.shaded(0.25));
                }
            } else {
                kit.block(vec3(-HALF.x, 0.0, -HALF.y), vec3(HALF.x, HIGH, HALF.y), paint);
            }
        }
    }

    /// A heap of nets as large as `size`, with its floats.
    pub(super) fn nets(&mut self, middle: Vec3, size: Vec3, colour: [u8; 3], dice: &mut Dice) {
        let dice = &mut own(dice, middle);
        if !Prop::NetPile.shape().missing {
            // The larger heaps are two of them.
            let (along, turn) = if size.x > size.z { (Vec3::X, 0.0) } else { (Vec3::Z, FRAC_PI_2) };
            let turn = turn + dice.range(-0.3, 0.3);
            let apart = 0.5 * (size.max_element() - Prop::NetPile.size().x);
            if apart < 0.25 {
                let mut kit = self.at(middle, turn);
                kit.sized(((size.x + size.z) / 4.2).clamp(0.65, 1.0)).prop(Prop::NetPile, Vec3::ZERO, 0.0);
                return;
            }
            for side in [-1.0, 1.0] {
                self.prop(Prop::NetPile, middle + along * apart * side, turn + 2.4 * side);
            }
            return;
        }
        self.firm_box(middle - vec3(0.35 * size.x, 0.0, 0.35 * size.z), middle + vec3(0.35 * size.x, 0.8 * size.y, 0.35 * size.z), true);
        if !self.sees(size.x.min(size.z)) {
            return;
        }
        let paint = Paint::new(look::THATCH, colour).aged(0.4);
        let waves: [f32; 4] = std::array::from_fn(|_| dice.range(0.0, TAU));
        let shape = |angle: f32, out: f32| {
            let lumps = 0.16 * (2.0 * angle + waves[0]).sin() + 0.10 * (3.0 * angle + waves[1]).sin();
            let far = out * (1.0 + lumps);
            let folds = 1.0 + 0.16 * (5.0 * angle + 7.0 * out + waves[2]).sin() + 0.10 * (9.0 * out - 3.0 * angle + waves[3]).sin();
            let high = size.y * (1.0 - out.powi(3)) * if out < 0.95 { folds } else { 0.0 };
            middle + vec3(0.5 * size.x * far * angle.cos(), high, 0.5 * size.z * far * angle.sin())
        };
        let faces = if self.near() { [20, 8] } else { [10, 4] };
        self.surface(faces, vec2(size.x + size.z, size.x), &|u, v| shape(u * TAU, 1.0 - v), &|_| Vec3::Y, 0.85, paint);
        if self.near() {
            for _ in 0..(6.0 * size.x) as usize {
                let (angle, out) = (dice.range(0.0, TAU), dice.range(0.2, 0.85));
                let float = Paint::new(look::PAINT, dice.pick(&[[214, 122, 46], [226, 220, 202], [210, 186, 60]])).with([50, 0, 0]);
                self.little().lathe(shape(angle, out) - Vec3::Y * 0.01, &[(0.0, 0.0), (0.045, 0.02), (0.05, 0.05), (0.03, 0.085), (0.0, 0.09)], 7, float);
            }
        }
    }

    /// A coil of rope as it is left on a deck.
    pub(super) fn coiled(&mut self, foot: Vec3, wide: f32, paint: Paint) {
        if wide > 0.25 && !Prop::RopeCoil.shape().missing {
            return self.prop(Prop::RopeCoil, foot, 2.0 * foot.x);
        }
        if !self.sees(2.0 * wide) {
            return;
        }
        let sizes = if self.near() { [18, 5] } else { [8, 4] };
        for turn in 0..3 {
            let layer = foot + Vec3::Y * (0.025 + 0.045 * turn as f32);
            let radius = wide * (1.0 - 0.08 * (turn % 2) as f32);
            flat_ring(&mut self.little(), layer, radius, 0.026, sizes, paint);
        }
    }

    /// A rope from a cleat on a deck to a bollard, with a few turns around that.
    pub(super) fn tied(&mut self, from: Vec3, bollard: Vec3) {
        let paint = if bollard.z as i32 % 3 == 1 { BLUE_ROPE } else { ROPE };
        self.bollard(bollard);
        let to = bollard + Vec3::Y * 0.3;
        self.rope(from, to, 0.06 * from.distance(to), paint);
        if self.near() {
            self.coiled(to - Vec3::Y * 0.12, 0.17, paint);
        }
    }

    /// A rope that hangs through between two places.
    fn rope(&mut self, from: Vec3, to: Vec3, sag: f32, paint: Paint) {
        if !self.sees(0.5) {
            return;
        }
        let steps = if self.near() { 10 } else { 4 };
        let at = |step: usize| {
            let t = step as f32 / steps as f32;
            from.lerp(to, t) - Vec3::Y * sag * 4.0 * t * (1.0 - t)
        };
        let line: Vec<Vec3> = (0..=steps).map(at).collect();
        let sides = self.sides(6);
        self.little().tube(&line, &[0.022], sides, paint);
    }
}

/// A round tube bent into an upright ring around z.
fn ring(kit: &mut Kit<'_>, middle: Vec3, radius: Vec2, thick: [f32; 2], [around, sides]: [usize; 2], paint: Paint) {
    let place = |u: f32, v: f32| {
        let (one, two) = (u * TAU, v * TAU);
        let out = vec3(one.cos(), one.sin(), 0.0);
        middle + out * vec3(radius.x, radius.y, 0.0) + out * thick[0] * two.cos() + Vec3::Z * thick[1] * two.sin()
    };
    let out = |at: Vec3| {
        let from = at - middle;
        let flat = vec3(from.x, from.y, 0.0).normalize_or(Vec3::Y);
        from - flat * vec3(radius.x, radius.y, 0.0)
    };
    kit.surface([around, sides], vec2(TAU * radius.x, TAU * thick[0]), &place, &out, 0.75, paint);
}

/// The same lying on the ground.
fn flat_ring(kit: &mut Kit<'_>, middle: Vec3, radius: f32, thick: f32, [around, sides]: [usize; 2], paint: Paint) {
    let place = |u: f32, v: f32| {
        let (one, two) = (u * TAU, v * TAU);
        let out = vec3(one.cos(), 0.0, one.sin());
        middle + out * (radius + thick * two.cos()) + Vec3::Y * thick * two.sin()
    };
    let out = |at: Vec3| {
        let from = at - middle;
        from - from.with_y(0.0).normalize_or(Vec3::X) * radius
    };
    kit.surface([around, sides], vec2(TAU * radius, TAU * thick), &place, &out, 0.8, paint);
}
