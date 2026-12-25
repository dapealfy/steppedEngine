//! A chest full of ice cream. The model of it is empty: sticks and cups lie in it in rows,
//! under two panes that slide over each other.

use std::f32::consts::PI;

use glam::{Vec2, Vec3, vec2, vec3};

use super::{FRAME, GLASS, PAGE, WHITE, enamel, goods};
use crate::dice::Dice;
use crate::mesh::Kit;
use crate::props::Prop;

/// Its opening from side to side, and from the back to whoever stands before it, and how high
/// up the ice cream lies.
const ACROSS: [f32; 2] = [-0.67, 0.655];
const ALONG: [f32; 2] = [-0.295, 0.38];
const LOW: f32 = 0.68;
/// Half of the width and of the length of a stick in its wrapper, and how thick it is.
const STICK: [f32; 3] = [0.037, 0.078, 0.016];
/// A cup: half of its width, and its height.
const CUP: [f32; 2] = [0.041, 0.055];
/// Where the wrappers and the lids begin on the page of goods, in pixels.
const WRAPPERS: [f32; 2] = [512.0, 768.0];
const LIDS: [f32; 2] = [640.0, 896.0];

pub fn chest(kit: &mut Kit<'_>, place: Vec3, turn: f32, dice: &mut Dice) {
    kit.prop_shaded(Prop::IceChest, place, turn, -0.9);
    let mut kit = kit.at(place, turn);
    if !kit.sees(0.5) {
        return;
    }
    let ([left, right], [back, front]) = (ACROSS, ALONG);
    kit.level([left, back, right, front], LOW, 0.7, enamel([206, 222, 232], 30));
    panes(&mut kit);
    if !kit.near() {
        return;
    }
    let mut kit = kit.little();
    let part = (right - left) / 3.0;
    for x in [left + part, left + 2.0 * part] {
        kit.block(vec3(x - 0.004, LOW, back), vec3(x + 0.004, 0.8, front), WHITE);
    }
    let first = dice.below(6);
    let column = |index: usize| left + part * (0.1 + 0.2 * index as f32);
    for index in 0..10 {
        for row in 0..6 {
            let at = vec3(column(index) + dice.range(-0.003, 0.003), LOW + 0.03, back + 0.087 + 0.1 * row as f32);
            stick(&mut kit, at, (first + index / 2) % 6);
        }
    }
    for index in 10..15 {
        for row in 0..7 {
            cup(&mut kit, vec3(column(index), LOW, back + 0.05 + 0.096 * row as f32), (first + index) % 4);
        }
    }
}

/// Whoever looks into the chest stands where z ends, with x to their left. This is where a
/// place around the middle of a picture is on the page, both from -1 to 1.
fn seen([left, top]: [f32; 2], half: Vec2, x: f32, z: f32) -> Vec2 {
    vec2(left + half.x - (half.x - 1.0) * x, top + half.y + (half.y - 1.0) * z) / PAGE
}

/// A stick in its wrapper. Its far end lies on the one behind it.
fn stick(kit: &mut Kit<'_>, middle: Vec3, kind: usize) {
    let [half, long, thick] = STICK;
    let corner = [WRAPPERS[0] + 64.0 * (kind % 4) as f32, WRAPPERS[1] + 128.0 * (kind / 4) as f32];
    let rim = [(1.0, -1.0), (-1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)];
    let top = rim.map(|(x, z)| (0.7 * x, 0.86 * z));
    let mut quad = |four: [(f32, f32); 4], up: [f32; 4]| {
        let places: [Vec3; 4] = std::array::from_fn(|it| {
            let (x, z) = four[it];
            middle + vec3(x * half, up[it] - 0.2 * z * long, z * long)
        });
        let normal = (places[2] - places[0]).cross(places[3] - places[1]).normalize_or(Vec3::Y);
        let uvs = four.map(|(x, z)| seen(corner, vec2(32.0, 64.0), x, z));
        kit.quad(places, normal * normal.y.signum(), uvs, [0.9; 4], goods(false));
    };
    quad(top, [thick; 4]);
    for a in 0..4 {
        let b = (a + 1) % 4;
        quad([rim[a], rim[b], top[b], top[a]], [0.0, 0.0, thick, thick]);
    }
}

fn cup(kit: &mut Kit<'_>, foot: Vec3, kind: usize) {
    let [half, high] = CUP;
    kit.lathe(foot, &[(0.8 * half, 0.0), (half, high)], 8, enamel([232, 226, 214], 40));
    let corner = [LIDS[0] + 64.0 * (kind % 2) as f32, LIDS[1] + 64.0 * (kind / 2) as f32];
    let around = |it: usize| Vec2::from_angle(0.25 * PI * it as f32);
    for four in [[0, 1, 2, 3], [0, 3, 4, 7], [4, 5, 6, 7]] {
        let places = four.map(|it| foot + vec3(around(it).x * half, high, around(it).y * half));
        let uvs = four.map(|it| seen(corner, Vec2::splat(32.0), around(it).x, around(it).y));
        kit.quad(places, Vec3::Y, uvs, [0.9; 4], goods(false));
    }
}

/// One of them has been pushed a little over the other.
fn panes(kit: &mut Kit<'_>) {
    let size = Prop::IceChest.size();
    let (x, z) = (0.5 * size.x - 0.04, 0.5 * size.z - 0.05);
    for (from, to, y) in [(-x, 0.04, size.y + 0.004), (-0.04, x, size.y + 0.024)] {
        kit.glass([vec3(from, y, -z), vec3(from, y, z), vec3(to, y, z), vec3(to, y, -z)], Vec3::Y, 0.9, GLASS);
        let mut kit = kit.little();
        for [x0, z0, x1, z1] in [[from, -z, from + 0.03, z], [to - 0.03, -z, to, z], [from, -z, to, 0.03 - z], [from, z - 0.03, to, z]] {
            kit.block(vec3(x0, y - 0.008, z0), vec3(x1, y + 0.008, z1), FRAME);
        }
    }
}
