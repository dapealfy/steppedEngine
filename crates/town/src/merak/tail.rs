//! The tail of the peacock above the doors: feathers of glass tubes and lamps on a frame of
//! steel, which come on one after the other from the middle outwards, and the name below it.

use std::f32::consts::{PI, TAU};

use glam::{Vec2, Vec3, vec2, vec3};
use studio_core::Lamp;

use super::{AXIS, BLACK_STONE, BRASS, CANOPY, CENTRE, STEEL, WARM};
use crate::Prop;
use crate::masks::{ball, ribbon};
use crate::mesh::{Detail, Kit, Paint, look};

/// Where all feathers begin.
pub const ROOT: Vec3 = vec3(AXIS, 6.55, CENTRE - 0.3);
/// How far they reach to each side, and up.
const WIDE: f32 = 6.75;
const TALL: f32 = 7.35;

/// What the third extra number of [`look::NEON`] says: it is a part of the tail, it always
/// shines when it is dark, or it is a tongue of fire.
pub const TAIL: u8 = 0;
pub const ALWAYS: u8 = 1;
pub const FLAME: u8 = 2;

const GREEN: [u8; 3] = [34, 255, 108];
const TURQUOISE: [u8; 3] = [18, 232, 196];
const BLUE: [u8; 3] = [34, 84, 255];
const GOLD: [u8; 3] = [255, 172, 52];

struct Feather {
    /// Where it bends, and where its eye sits, measured from the root.
    bend: Vec2,
    tip: Vec2,
    /// Of its eye.
    size: f32,
    /// How far it lies in front of the longest ones, in metres.
    forward: f32,
    /// When it comes on, from 0 to 1.
    first: f32,
}

impl Feather {
    fn at(&self, t: f32) -> Vec2 {
        let from = self.tip.normalize() * 0.3;
        from.lerp(self.bend, t).lerp(self.bend.lerp(self.tip, t), t)
    }

    fn way(&self, t: f32) -> Vec2 {
        (self.at((t + 0.02).min(1.0)) - self.at((t - 0.02).max(0.0))).normalize_or(Vec2::Y)
    }

    /// The same place in front of the wall. The tips lean towards the street.
    fn place(&self, at: Vec2) -> Vec3 {
        let out = (at / vec2(WIDE, TALL)).length();
        vec3(at.x, at.y, -self.forward - 0.55 * out * out)
    }

    /// The paint of a tube that comes on when the light has got so far along the feather.
    fn light(&self, colour: [u8; 3], t: f32, power: u8) -> Paint {
        let turn = (250.0 * (self.first + 0.07 * t)).round() as u8;
        Paint::new(look::NEON, colour).with([turn, power, TAIL]).aged(0.0)
    }
}

/// Three layers of them, the shortest in front.
fn feathers() -> Vec<Feather> {
    let mut found: Vec<(f32, Feather)> = Vec::new();
    for (layer, (count, long, spread, size)) in [(15, 1.0, 90.0_f32, 1.0), (10, 0.74, 81.0, 0.86), (6, 0.49, 62.0, 0.74)].into_iter().enumerate() {
        for index in 0..count {
            let share = 2.0 * index as f32 / (count - 1) as f32 - 1.0;
            let angle = share * spread.to_radians();
            let around = |angle: f32| vec2(angle.sin() * WIDE, angle.cos() * TALL) * long;
            // It leaves the body more upright than it ends.
            let feather = Feather { bend: around(0.6 * angle) * 0.55, tip: around(angle), size, forward: 0.13 * layer as f32, first: 0.0 };
            // Those in the middle come first, and those on the left before those on the right.
            found.push((angle.abs() + 0.01 * share + 0.02 * layer as f32, feather));
        }
    }
    found.sort_by(|a, b| a.0.total_cmp(&b.0));
    let count = found.len() as f32;
    found.into_iter().enumerate().map(|(turn, (_, it))| Feather { first: 0.90 * turn as f32 / count, ..it }).collect()
}

/// The outline of the eye of a feather from its point at the bottom around to there again, as
/// `t` goes from 0 to 1. It is a little more than one high.
pub fn drop(t: f32) -> Vec2 {
    let angle = t * TAU;
    vec2(0.62 * angle.sin() * (0.5 * angle).sin().abs().powf(1.3), -0.62 * angle.cos())
}

pub fn tail(kit: &mut Kit<'_>) {
    let mut kit = kit.at(ROOT, 0.0);
    // Two small spots on the canopy shine at the peacock.
    for side in [-1.0, 1.0] {
        kit.shine(SPOT * vec3(side, 1.0, 1.0), Lamp::WARM * 5.0, 5.5, vec3(-side * 0.55, 1.0, 0.55), 0.55);
    }
    let feathers = feathers();
    if kit.detail >= Detail::Far {
        for feather in &feathers {
            sketch(&mut kit, feather);
        }
        if kit.detail == Detail::Far {
            bird(&mut kit);
        }
        return;
    }
    let mut kit = kit.little();
    for feather in &feathers {
        quill(&mut kit, feather);
        eye(&mut kit, feather);
        if kit.near() {
            barbs(&mut kit, feather);
        }
    }
    frame(&mut kit);
    bird(&mut kit);
}

/// From far away a feather is a few flat bands.
fn sketch(kit: &mut Kit<'_>, feather: &Feather) {
    let parts = if kit.detail == Detail::Far { 4 } else { 2 };
    for part in 0..parts {
        let (a, b) = (part as f32 / parts as f32, (part + 1) as f32 / parts as f32);
        let (from, to) = (feather.at(a), feather.at(b));
        let paint = feather.light(GREEN, b, 26);
        let aside = (to - from).perp().normalize_or(Vec2::X) * 0.05;
        let places = [from - aside, from + aside, to + aside, to - aside].map(|it| feather.place(it));
        kit.face(places, Vec3::NEG_Z, 1.0, paint);
        kit.face(places, Vec3::Z, 1.0, paint);
    }
    let way = feather.way(1.0);
    for (size, colour) in [(0.95, GOLD), (0.55, TURQUOISE), (0.28, BLUE)] {
        let paint = feather.light(colour, 1.0, 20);
        let around: &[f32] = if kit.detail == Detail::Far { &[0.0, 0.2, 0.31, 0.41, 0.5, 0.59, 0.69, 0.8] } else { &[0.0, 0.33, 0.5, 0.67] };
        for (out, lift) in [(Vec3::NEG_Z, 0.02 * size), (Vec3::Z, -0.02 * size)] {
            let rim = around.iter().map(|&it| turned(drop(it) * size * feather.size, way) + feather.tip);
            let rim: Vec<Vec3> = rim.map(|it| feather.place(it) + Vec3::Z * lift).collect();
            kit.fan(&rim, out, 1.0, paint);
        }
    }
}

/// A drawing whose up is `way`.
fn turned(at: Vec2, way: Vec2) -> Vec2 {
    way * at.y + vec2(way.y, -way.x) * at.x
}

/// The long tube, which lights up from the body to the eye.
fn quill(kit: &mut Kit<'_>, feather: &Feather) {
    let parts = if kit.near() { 10 } else { 5 };
    let sides = kit.sides(8);
    let end = 1.0 - 0.62 * feather.size / feather.tip.length();
    let at = |t: f32| feather.place(feather.at(t * end));
    for part in 0..parts {
        let (a, b) = (part as f32 / parts as f32, (part + 1) as f32 / parts as f32);
        kit.tube(&[at(a), at(0.5 * (a + b)), at(b)], &[0.024], sides, feather.light(GREEN, 0.7 * b, 64));
        // The strip of steel that carries it.
        let behind = Vec3::Z * 0.06;
        kit.beam(at(a) + behind, at(b) + behind, 0.045, 0.03, STEEL);
    }
}

/// Short tubes on both sides of it.
fn barbs(kit: &mut Kit<'_>, feather: &Feather) {
    let long = feather.tip.length();
    let count = (long / 0.34) as usize;
    let end = 1.0 - 0.85 * feather.size / long;
    for index in 1..count {
        let t = 0.16 + (end - 0.16) * index as f32 / count as f32;
        let (from, way) = (feather.at(t), feather.way(t));
        let length = (0.2 + 0.26 * t) * feather.size;
        for side in [-1.0, 1.0] {
            let out = Vec2::from_angle(side * 0.62).rotate(way);
            let colour = if index % 2 == 0 { GREEN } else { TURQUOISE };
            let line = [from + out * 0.06, from + out * length].map(|it| feather.place(it));
            kit.tube(&line, &[0.014, 0.011], 4, feather.light(colour, 0.7 * t, 46));
        }
    }
}

/// Rings of gold, green and turquoise around a blue heart, and lamps around all of them.
fn eye(kit: &mut Kit<'_>, feather: &Feather) {
    let way = feather.way(1.0);
    let centre = feather.tip;
    let steps = if kit.near() { 22 } else { 10 };
    let sides = kit.sides(8);
    let place = |at: Vec2, lift: f32| feather.place(centre + turned(at, way) * feather.size) - Vec3::Z * lift;
    let rings = [(1.0, 0.0, GOLD, 0.8), (0.70, 0.07, GREEN, 0.86), (0.44, 0.11, TURQUOISE, 0.92)];
    for (size, up, colour, t) in rings {
        let line: Vec<Vec3> = (0..=steps).map(|it| place(drop(it as f32 / steps as f32) * size + vec2(0.0, up), 0.0)).collect();
        kit.tube(&line, &[0.022], sides, feather.light(colour, t, 60));
    }
    let heart: Vec<Vec3> = (0..10).map(|it| Vec2::from_angle(it as f32 / 10.0 * TAU) * vec2(0.13, 0.17)).map(|it| place(it + vec2(0.0, 0.16), 0.01)).collect();
    let paint = feather.light(BLUE, 0.95, 52);
    kit.fan(&heart, Vec3::NEG_Z, 1.0, paint);
    kit.fan(&heart, Vec3::Z, 1.0, paint);
    if kit.near() {
        for lamp in 0..9 {
            let at = drop(0.26 + 0.06 * lamp as f32) * 1.19;
            ball(kit, place(at, 0.02), 0.032, feather.light([255, 206, 128], 1.0, 80));
        }
    }
}

/// Two bows of steel tube hold the feathers, and short arms hold those on the wall.
fn frame(kit: &mut Kit<'_>) {
    let sides = kit.sides(8);
    for reach in [0.42_f32, 0.8] {
        let bow: Vec<Vec3> = (0..=24)
            .map(|it| (-88.0 + 176.0 * it as f32 / 24.0_f32).to_radians())
            .map(|angle| vec3(angle.sin() * WIDE * reach, angle.cos() * TALL * reach, 0.14 - 0.55 * reach * reach))
            .collect();
        kit.tube(&bow, &[0.035], sides, STEEL);
    }
    for angle in [-1.35, -0.9, -0.45, 0.0, 0.45, 0.9, 1.35_f32] {
        let at = vec3(angle.sin() * WIDE * 0.8, angle.cos() * TALL * 0.8, -0.21);
        kit.tube(&[at, vec3(at.x, at.y, 0.3)], &[0.03], sides, STEEL);
        kit.block(vec3(at.x - 0.11, at.y - 0.11, 0.26), vec3(at.x + 0.11, at.y + 0.11, 0.3), STEEL);
    }
}

/// Where one of the two spots stands that shine at the peacock.
const SPOT: Vec3 = vec3(1.25, CANOPY[2] - ROOT.y + 0.16, -3.1);
/// So many times as large as a real one it is.
const LARGER: f32 = 1.3;

/// The peacock itself, which stands in front of its tail and looks at the street.
fn bird(kit: &mut Kit<'_>) {
    let top = CANOPY[2] - ROOT.y;
    let foot = vec3(0.0, top + 0.42, -1.75);
    kit.block(vec3(-0.62, top, foot.z - 1.62), vec3(0.62, foot.y, foot.z + 1.62), BLACK_STONE);
    if kit.sees(0.1) {
        for side in [-1.0, 1.0] {
            let spot = SPOT * vec3(side, 1.0, 1.0);
            let way = vec3(-side * 0.55, 1.0, 0.55).normalize() * 0.09;
            kit.tube(&[vec3(spot.x, top, spot.z), spot - way], &[0.02], 8, STEEL);
            kit.tube(&[spot - way, spot + way], &[0.06, 0.07], 12, STEEL);
            kit.tube(&[spot + way, spot + 1.03 * way], &[0.055, 0.0], 12, WARM);
        }
    }
    if !Prop::Peacock.shape().missing {
        return kit.at(foot, 0.0).sized(LARGER).prop(Prop::Peacock, Vec3::ZERO, PI);
    }
    let mut kit = kit.at(foot, 0.0);
    let mut kit = kit.sized(LARGER);
    let sides = kit.sides(20);
    let body = [(0.0, 0.0), (0.2, 0.05), (0.36, 0.3), (0.4, 0.6), (0.3, 0.95), (0.16, 1.3), (0.12, 1.7), (0.13, 1.8), (0.1, 1.95), (0.0, 2.02)];
    kit.lathe(vec3(0.0, 0.0, 0.0), &body, sides, BRASS);
    kit.tube(&[vec3(0.0, 1.88, -0.08), vec3(0.0, 1.86, -0.26)], &[0.05, 0.01], 6, BRASS);
    for crest in [-0.4, -0.2, 0.0, 0.2, 0.4_f32] {
        kit.tube(&[vec3(0.0, 2.0, 0.0), vec3(crest.sin() * 0.3, 2.0 + crest.cos() * 0.3, 0.03)], &[0.008, 0.012], 4, BRASS);
    }
}

/// How high the letters are.
const LETTER: f32 = 0.78;

/// The strokes of a letter that is one high, and how wide it is.
fn strokes(letter: char) -> (Vec<Vec<Vec2>>, f32) {
    let line = |places: &[(f32, f32)]| places.iter().map(|&(x, y)| vec2(x, y)).collect::<Vec<_>>();
    match letter {
        'M' => (vec![line(&[(0.0, 0.0), (0.0, 1.0)]), line(&[(0.0, 1.0), (0.43, 0.22)]), line(&[(0.43, 0.22), (0.86, 1.0)]), line(&[(0.86, 1.0), (0.86, 0.0)])], 0.86),
        'E' => (vec![line(&[(0.0, 0.0), (0.0, 1.0)]), line(&[(0.0, 0.97), (0.52, 0.97)]), line(&[(0.0, 0.52), (0.44, 0.52)]), line(&[(0.0, 0.03), (0.52, 0.03)])], 0.52),
        'R' => (
            vec![
                line(&[(0.0, 0.0), (0.0, 1.0)]),
                line(&[(0.0, 0.97), (0.28, 0.97), (0.44, 0.92), (0.54, 0.80), (0.54, 0.68), (0.44, 0.56), (0.28, 0.51), (0.0, 0.51)]),
                line(&[(0.27, 0.51), (0.58, 0.0)]),
            ],
            0.58,
        ),
        'A' => (vec![line(&[(0.0, 0.0), (0.4, 1.0)]), line(&[(0.4, 1.0), (0.8, 0.0)]), line(&[(0.14, 0.33), (0.66, 0.33)])], 0.8),
        _ => (vec![line(&[(0.0, 0.0), (0.0, 1.0)]), line(&[(0.54, 1.0), (0.0, 0.4)]), line(&[(0.17, 0.58), (0.58, 0.0)])], 0.58),
    }
}

/// The name in slim letters of brass on the canopy, whose faces light up last. `foot` is the
/// middle below them.
pub fn letters(kit: &mut Kit<'_>, foot: Vec3) {
    if !kit.sees(0.3) {
        return;
    }
    const GAP: f32 = 0.86;
    let name: Vec<_> = "MERAK".chars().map(strokes).collect();
    let long: f32 = name.iter().map(|it| it.1).sum::<f32>() + GAP * (name.len() - 1) as f32;
    let mut kit = kit.at(foot, 0.0);
    let mut kit = kit.sized(LETTER);
    let mut kit = kit.little();
    let face = Paint::new(look::NEON, [255, 184, 84]).with([238, 40, TAIL]).aged(0.0);
    let mut x = -0.5 * long;
    for (strokes, wide) in name {
        for stroke in strokes {
            let line: Vec<Vec2> = stroke.into_iter().map(|it| it + vec2(x, 0.0)).collect();
            ribbon(&mut kit, &line, &[0.072], [0.0, 0.08], [face, BRASS]);
        }
        // Pins hold them a little away from it.
        for (across, up) in [(0.06, 0.1), (0.06, 0.9)] {
            kit.block(vec3(x + across - 0.015, up - 0.015, 0.08), vec3(x + across + 0.015, up + 0.015, 0.15), STEEL);
        }
        x += wide + GAP;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn feathers_come_on_from_the_middle_outwards_and_before_the_name() {
        let all = feathers();
        assert_eq!(all.len(), 31);
        assert!(all[0].first == 0.0 && all[0].tip.x.abs() < 0.1);
        let mut last = 0.0;
        for feather in all.iter().filter(|it| it.forward == 0.0) {
            assert!(feather.tip.x.abs() >= last - 0.01, "{}", feather.tip);
            last = feather.tip.x.abs();
        }
        assert!(all.iter().all(|it| it.light(GOLD, 1.0, 1).extra[0] < 238));
    }
}
