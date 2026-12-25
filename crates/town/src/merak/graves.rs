//! Beside the path into the rice lie the boys who came to work for Mister Bobby before Rafael:
//! a strip of bare earth that nobody plants, four mounds, the older the flatter, and a fifth
//! grave that is still open.

use glam::{Vec2, Vec3, vec2, vec3};

use super::field::BANK;
use crate::dice::Dice;
use crate::mesh::{Kit, Paint, look};

/// The path is wider there on its left side: from where to where along it, and how far out the
/// edge of the strip and the foot of its slope are.
const STRIP: [f32; 4] = [1.4, 15.2, 3.4, 3.95];
/// So many metres before and after that it goes over into the path.
const ENDS: f32 = 1.0;
/// What was heaped up there: how far along the path and how far out its middle is, how far it is
/// askew, and how high it is; and half its length and its width. The first is the oldest grave,
/// and the last is what came out of the one that is still open.
const MOUNDS: [([f32; 4], [f32; 2]); 5] = [
    ([3.2, 1.78, 0.07, 0.18], [0.98, 0.46]),
    ([5.6, 1.68, -0.05, 0.25], [1.0, 0.47]),
    ([8.0, 1.82, 0.03, 0.33], [1.02, 0.48]),
    ([10.35, 1.72, -0.04, 0.42], [1.02, 0.52]),
    ([12.75, 2.78, 0.05, 0.46], [1.2, 0.62]),
];
/// The open one: from where to where along the path, and out.
const OPEN: [f32; 4] = [11.9, 13.8, 1.2, 2.06];

fn smooth(low: f32, high: f32, at: f32) -> f32 {
    let t = ((at - low) / (high - low)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Any number from 0 to 1 for a place, that changes softly from one to the next.
fn cloud(at: Vec2) -> f32 {
    let (cell, share) = (at.floor(), at - at.floor());
    let share = share * share * (3.0 - 2.0 * share);
    let luck = |x: f32, y: f32| {
        let (x, y) = ((cell.x + x) as i32 as u32, (cell.y + y) as i32 as u32);
        Dice::new(x.wrapping_mul(0x9e37_79b9) ^ y.wrapping_mul(0x85eb_ca6b)).unit()
    };
    let across = |y: f32| luck(0.0, y) * (1.0 - share.x) + luck(1.0, y) * share.x;
    across(0.0) * (1.0 - share.y) + across(1.0) * share.y
}

/// How far the strip has opened there, from 0 to 1.
fn opened(along: f32) -> f32 {
    smooth(STRIP[0] - ENDS, STRIP[0], along) * (1.0 - smooth(STRIP[1], STRIP[1] + ENDS, along))
}

/// How high what was heaped up is there. Matches `piled` in paddies.wgsl.
fn heaped(along: f32, out: f32) -> f32 {
    let heights = MOUNDS.iter().map(|([middle, aside, askew, high], half)| {
        let off = vec2(along - middle, out - aside);
        let off = vec2(off.x + askew * off.y, off.y - askew * off.x) / Vec2::from(*half);
        high * (1.0 - smooth(0.12, 1.0, vec2(off.x * off.x, off.y).length()))
    });
    heights.fold(0.0, f32::max)
}

/// How fresh the earth is there: 0 where it has lain for a year, and 1 where somebody digs.
fn fresh(along: f32) -> f32 {
    smooth(4.0, 11.0, along) * (1.0 - smooth(STRIP[1] - 0.4, STRIP[1] + ENDS, along))
}

/// How high the strip is above the field.
fn height(along: f32, out: f32) -> f32 {
    let [high, half, _] = BANK;
    let place = vec2(along, out);
    // Trodden near the path, and lumpy where somebody has dug.
    let lumps = (cloud(place * 2.1) - 0.5) * 0.05 + (cloud(place * 6.3 + 9.0) - 0.5) * (0.018 + 0.045 * fresh(along));
    high + lumps * smooth(half, half + 0.5, out) * opened(along) + heaped(along, out)
}

fn soil(along: f32, out: f32) -> Paint {
    let (old, new) = (vec3(126.0, 104.0, 74.0), vec3(78.0, 56.0, 38.0));
    // What has been turned over is darker than what people have trodden down, for years.
    let turned = smooth(0.02, 0.10, heaped(along, out)) * (0.6 + 0.4 * fresh(along));
    let trodden = 0.55 * fresh(along) * smooth(0.5, 1.1, out);
    let damp = trodden.max(turned) * (0.75 + 0.25 * cloud(vec2(along, out) * 1.7 + 5.0));
    let colour = old.lerp(new, damp);
    Paint::new(look::EARTH, [colour.x as u8, colour.y as u8, colour.z as u8]).aged(0.4)
}

/// Places from one to the other, closer together than `apart`.
fn steps(from: f32, to: f32, apart: f32) -> impl Iterator<Item = f32> {
    let parts = ((to - from) / apart).ceil().max(1.0) as usize;
    (0..parts).map(move |it| from + (to - from) * it as f32 / parts as f32)
}

/// From where to where the path has this strip beside it, instead of its own slope.
pub(super) const BESIDE: [f32; 2] = [STRIP[0] - ENDS, STRIP[1] + ENDS];

/// Everything on the left side of the path there.
pub(super) fn graves(kit: &mut Kit<'_>) {
    let [_, half, foot] = BANK;
    let [from, to, edge, slope] = STRIP;
    let apart = if kit.near() { 0.13 } else if kit.sees(0.8) { 0.42 } else { 0.95 };
    let mut lines: Vec<f32> = [BESIDE[0], from, OPEN[0], OPEN[1], to].windows(2).flat_map(|it| steps(it[0], it[1], apart)).collect();
    lines.extend(steps(to, BESIDE[1], apart).chain([BESIDE[1]]));
    let mut outwards: Vec<f32> = [half, OPEN[2], OPEN[3]].windows(2).flat_map(|it| steps(it[0], it[1], apart)).collect();
    outwards.extend(steps(OPEN[3], edge, apart).chain([edge]));
    // Where it opens and closes, its lines lie closer together.
    let place = |along: f32, out: f32| {
        let out = half + (out - half) * opened(along);
        vec3(-out, height(along, out), along)
    };
    let mut rows: Vec<Vec<u32>> = Vec::with_capacity(lines.len());
    for &along in &lines {
        let row = outwards.iter().map(|&out| {
            const NEAR: f32 = 0.04;
            let at = place(along, out);
            let out = -at.x;
            let slope = vec2(height(along, out + NEAR) - height(along, out - NEAR), height(along + NEAR, out) - height(along - NEAR, out)) / (2.0 * NEAR);
            kit.corner(at, vec3(slope.x, 1.0, -slope.y), vec2(out, along), 0.95, soil(along, out))
        });
        rows.push(row.collect());
    }
    let inside = |from: f32, to: f32, [low, high]: [f32; 2]| from > low - 1e-3 && to < high + 1e-3;
    for (row, pair) in lines.windows(2).enumerate() {
        for (column, sides) in outwards.windows(2).enumerate() {
            if inside(pair[0], pair[1], [OPEN[0], OPEN[1]]) && inside(sides[0], sides[1], [OPEN[2], OPEN[3]]) {
                continue;
            }
            let (a, b) = (rows[row][column], rows[row][column + 1]);
            let (c, d) = (rows[row + 1][column], rows[row + 1][column + 1]);
            kit.triangle([a, b, d]);
            kit.triangle([a, d, c]);
        }
    }
    // Its slope down to the rice, with grass on it.
    let grass = Paint::new(look::LAWN, [110, 130, 70]).with([1, 0, 0]);
    for pair in lines.windows(2) {
        let [a, b] = [pair[0], pair[1]].map(|along| (place(along, edge), vec3(-(foot + (slope - foot) * opened(along)), -0.3, along)));
        kit.face([a.0, a.1, b.1, b.0], Vec3::NEG_X + Vec3::Y, 0.95, grass);
    }
    pit(kit, &lines, &outwards);
    if kit.near() {
        clods(kit);
    }
}

/// The open grave: its walls as the hoe has left them, and its floor.
fn pit(kit: &mut Kit<'_>, lines: &[f32], outwards: &[f32]) {
    let [from, to, near, far] = OPEN;
    let wet = Paint::new(look::EARTH, [58, 41, 28]).aged(0.5);
    let floor = |along: f32, out: f32| vec3(-out, 0.02 + 0.05 * cloud(vec2(along, out) * 3.7), along);
    let inwards = |along: f32, out: f32| {
        let middle = vec2(0.5 * (from + to), 0.5 * (near + far));
        let at = middle + (vec2(along, out) - middle) * vec2(0.95, 0.88);
        floor(at.x, at.y)
    };
    let mut wall = |a: Vec2, b: Vec2, out: Vec3| {
        let top = |it: Vec2| vec3(-it.y, height(it.x, it.y), it.x);
        kit.face_shaded([top(a), top(b), inwards(b.x, b.y), inwards(a.x, a.y)], out, [0.85, 0.85, 0.4, 0.4], wet);
    };
    let along: Vec<f32> = lines.iter().copied().filter(|it| (from - 1e-3..to + 1e-3).contains(it)).collect();
    let across: Vec<f32> = outwards.iter().copied().filter(|it| (near - 1e-3..far + 1e-3).contains(it)).collect();
    for pair in along.windows(2) {
        wall(vec2(pair[0], near), vec2(pair[1], near), Vec3::NEG_X);
        wall(vec2(pair[0], far), vec2(pair[1], far), Vec3::X);
    }
    for pair in across.windows(2) {
        wall(vec2(from, pair[0]), vec2(from, pair[1]), Vec3::Z);
        wall(vec2(to, pair[0]), vec2(to, pair[1]), Vec3::NEG_Z);
    }
    for pair in along.windows(2) {
        for sides in across.windows(2) {
            let places = [(pair[0], sides[0]), (pair[0], sides[1]), (pair[1], sides[1]), (pair[1], sides[0])];
            kit.face(places.map(|(z, x)| inwards(z, x)), Vec3::Y, 0.4, wet);
        }
    }
}

/// Lumps of earth around the open grave and on the heap beside it.
fn clods(kit: &mut Kit<'_>) {
    let mut dice = Dice::new(0x6a7e);
    let mut kit = kit.little();
    for number in 0..130 {
        // Most lie on the heap and around it, some beside the last grave, and a few on the path.
        let (along, out) = match number % 13 {
            0..7 => (dice.range(11.4, 14.2), dice.range(2.12, 3.35)),
            7..10 => (dice.range(9.2, 11.5), dice.range(1.05, 2.5)),
            10..12 => (dice.range(11.5, 14.4), dice.range(0.72, 1.18)),
            _ => (dice.range(10.8, 14.6), dice.range(0.05, 0.7)),
        };
        if (OPEN[0] - 0.03..OPEN[1] + 0.03).contains(&along) && (OPEN[2] - 0.03..OPEN[3] + 0.03).contains(&out) {
            continue;
        }
        let size = 0.016 + 0.055 * dice.unit().powi(3);
        let ground = if out > BANK[1] { height(along, out) } else { BANK[0] };
        let middle = vec3(-out, ground + 0.25 * size, along);
        let (turn, flat) = (dice.range(0.0, std::f32::consts::TAU), dice.range(0.55, 0.85));
        let shade = dice.range(0.85, 1.15);
        let bulges: [f32; 5] = std::array::from_fn(|_| dice.range(0.78, 1.18));
        let sides = 5;
        let ring = |up: f32, wide: f32| -> Vec<Vec3> {
            let at = |it: usize| {
                let angle = turn + it as f32 / sides as f32 * std::f32::consts::TAU;
                middle + vec3(angle.cos() * wide * bulges[it], up * flat, angle.sin() * wide * bulges[(it + 2) % sides]) * size
            };
            (0..sides).map(at).collect()
        };
        let (low, high) = (ring(-0.55, 0.85), ring(0.45, 0.8));
        let paint = soil(along, out.max(1.2)).shaded(shade);
        for it in 0..sides {
            let next = (it + 1) % sides;
            let out = low[it] + high[next] - 2.0 * middle;
            kit.face([low[it], low[next], high[next], high[it]], out.normalize_or(Vec3::Y), 0.9, paint);
        }
        let top = middle + vec3(0.0, 0.78 * flat * size, 0.0);
        for it in 0..sides {
            let next = (it + 1) % sides;
            let out = (high[it] + high[next] - 2.0 * middle).normalize_or(Vec3::Y) + Vec3::Y;
            kit.tri([top, high[it], high[next]], out.normalize(), 0.95, paint);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grass_grows_on_the_old_graves_and_not_in_them() {
        let shader = include_str!("../../../render/src/shaders/paddies.wgsl");
        let [a, b, c, d] = STRIP;
        assert!(shader.contains(&format!("const STRIP = vec4f({a:?}, {b:?}, {c:?}, {d:?});")), "the strip");
        for ([a, b, c, d], [long, wide]) in MOUNDS {
            assert!(shader.contains(&format!("Mound(vec4f({a:?}, {b:?}, {c:?}, {d:?}), vec2f({long:?}, {wide:?}))")), "the mound at {a}");
        }
        let [a, b, c, d] = OPEN;
        assert!(shader.contains(&format!("const OPEN = vec4f({a:?}, {b:?}, {c:?}, {d:?});")), "the open one");
    }

    #[test]
    fn the_older_a_grave_is_the_flatter_it_lies() {
        let tops: Vec<f32> = MOUNDS.iter().map(|([along, out, ..], _)| heaped(*along, *out)).collect();
        assert!(tops.windows(2).all(|it| it[0] < it[1]) && tops[0] > 0.1, "{tops:?}");
        // Nobody stumbles over them who stays on the path, and none lies in the open one.
        for step in 0..200 {
            let along = 0.08 * step as f32;
            assert_eq!(heaped(along, BANK[1]), 0.0, "{along}");
        }
        let [from, to, near, far] = OPEN;
        for (along, out) in [(from, near), (from, far), (to, near), (0.5 * (from + to), 0.5 * (near + far))] {
            assert!(heaped(along, out) < 0.12, "{along} {out}: {}", heaped(along, out));
        }
        assert!(OPEN[2] > BANK[1] + 0.3 && MOUNDS.iter().all(|(it, half)| it[1] + half[1] <= STRIP[2] + 0.01));
    }
}
