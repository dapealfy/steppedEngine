//! The old boat ramp below Jalan Raya Timur: a lay-by of broken concrete, slabs that go down into
//! the sea between two kerbs, a winch that has rusted fast, and stones along its sides. No lamp
//! stands there. Its plan is in [`studio_core::slipway`].
//!
//! x runs to the right as seen from the road, y up from its lay-by, and z towards the sea.

use std::f32::consts::{FRAC_PI_2, TAU};

use glam::{Vec2, Vec3, vec2, vec3};
use studio_core::slipway::{END, HALF, SIZE, TOP, beside, height, shore};

use crate::dice::Dice;
use crate::lettering::Hand;
use crate::mesh::{Kit, Paint, look};
use crate::{Lot, Prop};

/// Where the lay-by ends and the ramp is alone, and how thick its slabs are.
const BAY: f32 = 5.4;
const THICK: f32 = 0.42;
/// How far each slab reaches down the ramp.
const SLAB: f32 = 3.2;
/// Half as wide as the way in from the road is, and how far away that is.
const MOUTH: f32 = 6.2;
const VERGE: f32 = 2.75;

const CONCRETE: Paint = Paint::new(look::CONCRETE, [138, 134, 124]).aged(0.85);
const KERB: Paint = Paint::new(look::CONCRETE, [122, 118, 108]).aged(1.0);
const RUST: Paint = Paint::new(look::IRON, [112, 70, 48]).aged(1.0);
const IRON: Paint = Paint::new(look::PAINT, [104, 62, 42]).with([10, 0, 0]).aged(1.0);
const WOOD: Paint = Paint::new(look::WOOD, [112, 98, 80]).aged(1.0);

pub fn slipway(kit: &mut Kit<'_>, lot: &Lot) {
    kit.furnished(|kit| all_of_it(kit, lot));
}

fn all_of_it(kit: &mut Kit<'_>, lot: &Lot) {
    kit.hook(vec3(-0.5 * SIZE.x + 0.6, 1.0, 3.0));
    kit.way_in(-MOUTH, MOUTH);
    // From here on everything is counted from the lay-by, wherever the lot lies.
    let rise = TOP + 0.05 - lot.level;
    let rise = if rise.abs() < 0.5 { rise } else { 0.0 };
    let mut kit = kit.at(vec3(0.0, rise, 0.0), 0.0);
    bay(&mut kit, lot.street - lot.level - rise);
    slabs(&mut kit);
    kerbs(&mut kit);
    stones(&mut kit);
    if !kit.sees(0.2) {
        return;
    }
    winch(&mut kit.at(vec3(-4.7, 0.02, 3.3), 0.06));
    warning(&mut kit.at(vec3(4.6, 0.0, 3.2), -0.12));
    left_behind(&mut kit);
}

/// How high the concrete is, counted from the lay-by.
fn at(x: f32, z: f32) -> Vec3 {
    vec3(x, height(z) - TOP, z)
}

/// What cars drive onto from the road, with dirt over the concrete.
fn bay(kit: &mut Kit<'_>, street: f32) {
    let half = 0.5 * SIZE.x - 0.4;
    let dirt = Paint::new(look::EARTH, [128, 112, 90]).aged(0.8);
    let drop = street.clamp(-0.4, 0.4);
    kit.face([vec3(-MOUTH - 1.4, drop, -VERGE), vec3(MOUTH + 1.4, drop, -VERGE), vec3(MOUTH, 0.0, 0.0), vec3(-MOUTH, 0.0, 0.0)], Vec3::Y, 0.95, dirt);
    // Its slabs lie side by side, and the ones towards the ramp follow the way down.
    let rows = [0.0, 2.1, 3.9, BAY];
    let gap = if kit.sees(0.05) { 0.02 } else { 0.0 };
    for pair in rows.windows(2) {
        for column in 0..4 {
            let wide = 2.0 * half / 4.0;
            let (x0, x1) = (-half + wide * column as f32, -half + wide * (column + 1) as f32);
            let shade = 0.92 + 0.05 * ((column * 7 + pair[0] as usize * 3) % 4) as f32;
            let places = [at(x0 + gap, pair[0] + gap), at(x1 - gap, pair[0] + gap), at(x1 - gap, pair[1] - gap), at(x0 + gap, pair[1] - gap)];
            kit.face(places, Vec3::Y, 0.95, CONCRETE.shaded(shade));
        }
    }
    // The joints between them are full of earth.
    let low = |x: f32, z: f32| at(x, z) - Vec3::Y * 0.018;
    for pair in rows.windows(2) {
        kit.face([low(-half, pair[0]), low(half, pair[0]), low(half, pair[1]), low(-half, pair[1])], Vec3::Y, 0.8, dirt.shaded(0.6));
    }
    let rim = [vec2(-half, 0.0), vec2(half, 0.0), vec2(half, BAY), vec2(-half, BAY)];
    for (from, to) in [(rim[1], rim[2]), (rim[3], rim[0])] {
        side(kit, from, to, CONCRETE);
    }
    for sign in [-1.0, 1.0] {
        let (near, far) = (vec2(sign * HALF, BAY), vec2(sign * half, BAY));
        let (from, to) = if sign > 0.0 { (far, near) } else { (near, far) };
        side(kit, from, to, CONCRETE);
    }
}

/// The edge of a slab, from its top down into the ground. It faces the right of the way that it runs.
fn side(kit: &mut Kit<'_>, from: Vec2, to: Vec2, paint: Paint) {
    let [a, b] = [from, to].map(|it| at(it.x, it.y));
    let along = (to - from).normalize();
    let out = vec3(along.y, 0.0, -along.x);
    let down = Vec3::Y * THICK;
    kit.face([a - down, b - down, b, a], out, 0.75, paint);
}

/// The slabs of the ramp: grey above, green as far up as the sea comes, and at last black with weed.
/// The last one has broken in two.
fn slabs(kit: &mut Kit<'_>) {
    let mut dice = Dice::new(83);
    let water = shore();
    let tide = |z: f32| match z - water {
        it if it > -1.2 => Paint::new(look::ROCK, [58, 62, 44]).aged(1.0),
        it if it > -5.0 => Paint::new(look::PARAS, [104, 106, 86]).aged(1.0),
        _ => CONCRETE,
    };
    let count = ((END - BAY) / SLAB).ceil() as usize;
    for one in 0..count {
        let (from, to) = (BAY + SLAB * one as f32, (BAY + SLAB * (one + 1) as f32).min(END));
        // Wheels don't feel the joints.
        let gap = if kit.sees(0.05) { 0.025 } else { 0.0 };
        // Some have sunk a little on one side.
        let lean = if from > 8.0 { dice.range(-0.022, 0.022) } else { 0.0 };
        let on = |x: f32, z: f32| at(x, z) + Vec3::Y * lean * x / HALF;
        // Around the bend a slab follows the curve.
        let steps = if from < 9.2 { 3 } else { 1 };
        for step in 0..steps {
            let [z0, z1] = [step, step + 1].map(|it| from + gap + (to - from - 2.0 * gap) * it as f32 / steps as f32);
            let paint = tide(z1).shaded(dice.range(0.90, 1.05));
            let broken = if one + 1 == count { 0.7 } else { 0.0 };
            let places = [on(-HALF, z0), on(HALF, z0), on(HALF, z1), on(-HALF, z1 - broken)];
            let up = (places[1] - places[0]).cross(places[2] - places[0]).normalize_or(Vec3::Y);
            kit.face(places, if up.y < 0.0 { -up } else { up }, 0.95, paint);
        }
    }
    for z in [BAY, 9.2, 0.5 * (9.2 + water), water].windows(2) {
        let paint = tide(z[1] - 1.0);
        side(kit, vec2(HALF, z[0]), vec2(HALF, z[1]), paint);
        side(kit, vec2(-HALF, z[1]), vec2(-HALF, z[0]), paint);
    }
    let weed = Paint::new(look::ROCK, [52, 58, 42]).aged(1.0);
    side(kit, vec2(HALF, water), vec2(HALF, END), weed);
    side(kit, vec2(-HALF, END - 0.7), vec2(-HALF, water), weed);
    side(kit, vec2(HALF, END), vec2(-HALF, END - 0.7), weed);
    // Below the joints it is dark.
    let low = |x: f32, z: f32| at(x, z) - Vec3::Y * 0.04;
    for z in [BAY, 7.3, 9.2, END - 0.8].windows(2) {
        kit.face([low(-HALF, z[0]), low(HALF, z[0]), low(HALF, z[1]), low(-HALF, z[1])], vec3(0.0, 0.97, 0.25), 0.4, Paint::new(look::EARTH, [58, 52, 44]));
    }
    if !kit.near() {
        return;
    }
    // Iron sticks out of the broken edge, and out of a corner that has gone.
    let mut kit = kit.little();
    for bar in 0..7 {
        let x = -HALF + 0.35 + 0.75 * bar as f32;
        let foot = at(x, END - 0.35 * (1.0 - x / HALF)) - Vec3::Y * 0.12;
        let tip = foot + vec3(dice.range(-0.15, 0.15), dice.range(-0.30, 0.12), dice.range(0.25, 0.6));
        kit.tube(&[foot - Vec3::Z * 0.1, foot.lerp(tip, 0.6), tip], &[0.012], 5, RUST);
    }
}

/// Low kerbs that keep wheels on the ramp. Two pieces of them lie in the sea.
fn kerbs(kit: &mut Kit<'_>) {
    let mut dice = Dice::new(29);
    let long = 2.4;
    for sign in [-1.0, 1.0] {
        let count = ((shore() + 1.5 - BAY) / long) as usize;
        for one in 0..count {
            if (sign < 0.0 && one == 9) || (sign > 0.0 && one == 5) {
                continue;
            }
            let (z0, z1) = (BAY + long * one as f32 + 0.03, BAY + long * (one + 1) as f32 - 0.03);
            let paint = if z1 > shore() - 4.0 { Paint::new(look::PARAS, [92, 96, 76]).aged(1.0) } else { KERB }.shaded(dice.range(0.9, 1.06));
            // Not in one plane with the edges of the slabs.
            let (x0, x1) = (sign * (HALF - 0.012), sign * (HALF - 0.26));
            let high = Vec3::Y * (0.26 + dice.range(-0.02, 0.02));
            let foot = [vec2(x0, z0), vec2(x1, z0), vec2(x1, z1), vec2(x0, z1)].map(|it| at(it.x, it.y) - Vec3::Y * 0.05);
            let head = foot.map(|it| it + high + Vec3::Y * 0.05);
            kit.face(head, Vec3::Y, 0.95, paint);
            for (a, b, out) in [(0, 1, Vec3::NEG_Z), (1, 2, Vec3::X * -sign), (2, 3, Vec3::Z), (3, 0, Vec3::X * sign)] {
                kit.face([foot[a], foot[b], head[b], head[a]], out, 0.8, paint);
            }
        }
    }
}

/// Heavy stones that keep the sea from its sides: a row where the water reaches the earth, and
/// others that lie around it.
fn stones(kit: &mut Kit<'_>) {
    let mut dice = Dice::new(311);
    let mut stone = |x: f32, z: f32, scale: f32, luck: u32| {
        let foot = vec3(x, beside(vec2(x, z)) - TOP - 0.05 - 0.28 * scale, z);
        kit.plant("boulder", foot, scale, luck);
        kit.firm_box(foot - vec3(0.40, 0.0, 0.40) * scale, foot + vec3(0.40, 0.65, 0.40) * scale, true);
    };
    for sign in [-1.0, 1.0] {
        let mut z = 17.0;
        while z < END + 1.0 {
            let scale = dice.range(1.1, 2.0);
            let wet = |out: &f32| beside(vec2(sign * out, z)) < 0.05;
            let edge = (0..90).map(|step| HALF + 0.9 + 0.1 * step as f32).find(wet).unwrap_or(HALF + 4.0);
            stone(sign * (edge + dice.range(-0.2, 0.5)), z, scale, dice.seed());
            z += scale * dice.range(0.55, 0.8);
        }
        for _ in 0..16 {
            stone(sign * (HALF + dice.range(1.3, 6.5)), dice.range(12.0, END), dice.range(0.5, 1.1), dice.seed());
        }
    }
}

/// It pulled boats out of the water: a drum in a frame, a wheel with teeth, a crank, and a cable
/// that ends in the weeds.
fn winch(kit: &mut Kit<'_>) {
    kit.block(vec3(-0.75, 0.0, -0.45), vec3(0.75, 0.16, 0.55), CONCRETE.shaded(0.9));
    kit.solid(vec3(-0.75, 0.0, -0.45), vec3(0.75, 1.0, 0.55), true);
    for x in [-0.55, 0.55] {
        for z in [-0.30, 0.40] {
            kit.beam(vec3(x, 0.16, z), vec3(x, 0.78, 0.05), 0.07, 0.07, IRON);
        }
        kit.beam(vec3(x, 0.20, -0.34), vec3(x, 0.20, 0.44), 0.07, 0.05, IRON);
    }
    let mut kit = kit.little();
    let sides = kit.sides(16);
    let line = |from: f32, to: f32| [vec3(from, 0.78, 0.05), vec3(to, 0.78, 0.05)];
    kit.tube(&line(-0.68, 0.78), &[0.03], 8, IRON);
    kit.tube(&line(-0.44, 0.30), &[0.15], sides, RUST);
    for x in [-0.45, 0.31] {
        kit.tube(&line(x - 0.012, x + 0.012), &[0.27], sides, IRON);
    }
    kit.tube(&line(0.40, 0.45), &[0.33], sides, RUST.shaded(0.8));
    if !kit.near() {
        return;
    }
    // Turns of cable, still as tight as on the last day.
    for turn in 0..13 {
        let x = -0.40 + 0.052 * turn as f32;
        let ring: Vec<Vec3> = (0..=14).map(|it| Vec2::from_angle(it as f32 * TAU / 14.0) * 0.172).map(|it| vec3(x + 0.004 * it.x, 0.78 + it.y, 0.05 + it.x)).collect();
        kit.tube(&ring, &[0.012], 5, IRON.shaded(0.7));
    }
    for tooth in 0..22 {
        let way = Vec2::from_angle(tooth as f32 * TAU / 22.0) * 0.345;
        let middle = vec3(0.425, 0.78 + way.y, 0.05 + way.x);
        kit.block(middle - vec3(0.024, 0.02, 0.02), middle + vec3(0.024, 0.02, 0.02), RUST.shaded(0.8));
    }
    kit.beam(vec3(0.74, 0.78, 0.05), vec3(0.74, 0.46, -0.10), 0.03, 0.05, IRON);
    kit.tube(&[vec3(0.74, 0.46, -0.10), vec3(0.98, 0.46, -0.10)], &[0.018], 8, IRON);
    let cable = [vec3(0.0, 0.62, 0.12), vec3(0.4, 0.12, 0.75), vec3(1.0, 0.03, 1.25), vec3(1.7, 0.02, 1.15), vec3(2.1, 0.02, 1.45), vec3(2.0, 0.02, 1.9)];
    kit.tube(&cable, &[0.011], 5, IRON.shaded(0.7));
}

/// A board on two posts that warns of the current, and a chain that nobody has hung up again.
fn warning(kit: &mut Kit<'_>) {
    for x in [-0.55, 0.55] {
        kit.beam(vec3(x, -0.3, 0.0), vec3(x + 0.02, 2.0, 0.0), 0.08, 0.08, WOOD);
    }
    let board = Paint::new(look::PAINT, [214, 206, 180]).with([20, 0, 0]).aged(0.9);
    kit.block(vec3(-0.80, 1.10, -0.075), vec3(0.80, 1.92, -0.045), board);
    let red = Paint::new(look::PAINT, [168, 44, 34]).with([20, 0, 0]).aged(0.7);
    let black = Paint::new(look::PAINT, [48, 44, 42]).with([20, 0, 0]).aged(0.7);
    for (text, size, y, paint) in [("BAHAYA", 0.27, 1.65, red), ("arus kuat, laut dalam", 0.135, 1.44, black), ("DILARANG BERENANG", 0.135, 1.22, red)] {
        kit.little().centred(Hand::Brush, text, [size, 1.46], &|it| vec3(it.x, y + it.y, -0.079), Vec3::NEG_Z, paint);
    }
    kit.solid(vec3(-0.6, 0.0, -0.05), vec3(0.6, 2.0, 0.05), true);
}

/// Two short posts with a chain on the ground between them, tyres, a rope, and a boat that will
/// not go out again.
fn left_behind(kit: &mut Kit<'_>) {
    for x in [-HALF - 0.35, HALF + 0.35] {
        kit.post(vec3(x, -0.05, 4.7), vec3(0.20, 0.72, 0.20), KERB);
        kit.solid(vec3(x - 0.1, 0.0, 4.6), vec3(x + 0.1, 0.7, 4.8), true);
    }
    if kit.near() {
        let mut kit = kit.little();
        let mut line = vec![vec3(HALF + 0.24, 0.55, 4.7), vec3(HALF + 0.08, 0.06, 4.62)];
        line.extend((0..9).map(|it| at(HALF - 0.3 - 0.27 * it as f32, 4.7 + 0.16 * (it as f32 * 1.3).sin()) + Vec3::Y * 0.016));
        kit.tube(&line, &[0.014], 5, IRON);
    }
    kit.prop(Prop::Tyre, vec3(-5.6, 0.0, 1.5), 0.3);
    kit.prop(Prop::Tyre, vec3(5.7, 0.0, 1.3), 1.9);
    kit.prop(Prop::RopeCoil, vec3(-3.4, 0.0, 4.2), 0.7);
    kit.prop(Prop::Drums, vec3(-5.9, 0.0, 4.4), FRAC_PI_2);
    let mut dice = Dice::new(5);
    for _ in 0..16 {
        let sign = if dice.chance(0.5) { -1.0 } else { 1.0 };
        let (asset, scale) = (dice.pick(&["weed", "grass", "grass"]), dice.range(0.35, 0.8));
        let z = dice.range(0.4, 5.0);
        kit.plant(asset, vec3(sign * dice.range(MOUTH - 0.2, 0.5 * SIZE.x - 0.1), -0.04, z), scale, dice.seed() % 8);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mesh::{Detail, Mesh};
    use crate::tests::some_lot;
    use studio_core::BuildingKind;

    /// The highest thing that wheels can stand on at a place, from what stops people and cars.
    fn floor(mesh: &Mesh, at: Vec2) -> Option<f32> {
        let mut top: Option<f32> = None;
        for three in mesh.indices.chunks_exact(3) {
            let [a, b, c]: [Vec3; 3] = std::array::from_fn(|it| Vec3::from(mesh.corners[three[it] as usize].position));
            let flat = |it: Vec3| vec2(it.x, it.z);
            let whole = (flat(b) - flat(a)).perp_dot(flat(c) - flat(a));
            if whole.abs() < 1e-4 {
                continue;
            }
            let u = (at - flat(a)).perp_dot(flat(c) - flat(a)) / whole;
            let v = (flat(b) - flat(a)).perp_dot(at - flat(a)) / whole;
            if u >= 0.0 && v >= 0.0 && u + v <= 1.0 {
                let high = a.y + (b.y - a.y) * u + (c.y - a.y) * v;
                top = Some(top.map_or(high, |it| it.max(high)));
            }
        }
        top
    }

    #[test]
    fn a_car_rolls_from_the_road_into_the_sea_without_a_bump() {
        let lot = Lot { front: Vec2::ZERO, into: vec2(0.0, 1.0), level: 0.0, street: 0.03, ..some_lot(BuildingKind::Slipway, 1) };
        let mut mesh = Mesh::default();
        slipway(&mut Kit::new(&mut mesh, Detail::Far, Vec3::ZERO, lot.into), &lot);
        for x in [-1.6, -0.8, 0.8, 1.6] {
            let mut last: Option<f32> = None;
            for step in 0..440 {
                let z = -2.6 + 0.1 * step as f32;
                if z > shore() {
                    break;
                }
                let high = floor(&mesh, vec2(x, z)).unwrap_or_else(|| panic!("a hole at {x} {z}"));
                assert!(last.is_none_or(|it| (high - it).abs() < 0.075), "a step at {x} {z}: {last:?} {high}");
                last = Some(high);
            }
        }
        // Stones and what lies about leave the way free.
        let free = |low: Vec3, high: Vec3| low.x > HALF - 0.3 || high.x < -HALF + 0.3 || low.z > END;
        let bounds = |places: [Vec3; 8]| (places.into_iter().fold(Vec3::MAX, Vec3::min), places.into_iter().fold(Vec3::MIN, Vec3::max));
        assert!(mesh.firm.iter().map(|it| bounds(it.places)).all(|(low, high)| free(low, high)));
    }
}
