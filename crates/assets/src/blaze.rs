//! Pictures of fire: how a ball of burning fuel bursts, rolls up and turns into smoke, how
//! flames lick upwards, and how a whole car explodes, each as a sheet of small pictures one after the
//! other. No recording or painting of any of them comes with the app: all are worked out with hot gas
//! in a box of air, and then drawn as somebody sees that who looks into the box, with the light that it
//! gets from every side.

mod burst;
mod gas;

use std::path::Path;

use glam::{Vec3, Vec4, vec3, vec4};
use serde::{Deserialize, Serialize};

use crate::ground::write_png;
use crate::mesh::{mix, smoothstep};
use crate::{Content, Format, Image, PackWriter, compress};
use gas::{Gas, Laws, between, fill};

/// The file in the library that holds them.
pub const FILE: &str = "blaze.pack";
/// So many pictures are in each row of a sheet and below each other, and so many pixels wide and
/// high each of them is.
pub const ROWS: usize = 8;
const SIDE: usize = 256;
const COUNT: usize = ROWS * ROWS;
/// How many times a sheet is made half as large, so that pictures don't run into each other.
const LEVELS: usize = 5;

/// The sheets, each a layer of a texture, whose channels hold what blaze.wgsl reads:
/// the light on a ball of fire or smoke from its right, left, above and below, then from the front
/// and from behind, how solid it is and how hot, and then two flames, each with its heat and how
/// solid it is.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct BlazeIndex {
    pub side: u32,
    pub levels: u32,
    pub layers: u32,
    pub burst: BurstIndex,
}

/// The pictures of a whole explosion, which come after the others: the light on it and how solid and
/// hot it is, as for the ball, first from one side of it and then from another. Two more sheets tell how
/// far each of their pixels moves until the next picture: 0.5 is not at all, and 0 and 1 are as far as
/// `burst::FAR` to the left or down, and to the right or up.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct BurstIndex {
    pub side: u32,
    pub levels: u32,
    pub moves: u32,
    /// For each picture how many seconds after the beginning that is, how far it reaches to each side,
    /// and how high its middle is above the ground, in metres.
    pub course: Vec<[f32; 3]>,
}

/// Soft lumps from 0 to 1 in space, about one for every metre.
fn lumps(at: Vec3) -> f32 {
    let cell = at.floor();
    let f = at - cell;
    let f = f * f * (3.0 - 2.0 * f);
    let value = |by: Vec3| {
        let it = cell + by;
        let mut n = (it.x as i32 as u32).wrapping_mul(0x9e37_79b9) ^ (it.y as i32 as u32).wrapping_mul(0x85eb_ca6b) ^ (it.z as i32 as u32).wrapping_mul(0xc2b2_ae35);
        n = (n ^ n >> 15).wrapping_mul(0x2c1b_3c6d);
        n = (n ^ n >> 12).wrapping_mul(0x297a_2d39);
        ((n ^ n >> 15) >> 8) as f32 / 16_777_216.0
    };
    let row = |y: f32, z: f32| mix(value(vec3(0.0, y, z)), value(vec3(1.0, y, z)), f.x);
    let sheet = |z: f32| mix(row(0.0, z), row(1.0, z), f.y);
    mix(sheet(0.0), sheet(1.0), f.z)
}

/// The same with smaller ones on them.
fn billows(at: Vec3) -> f32 {
    0.53 * lumps(at) + 0.27 * lumps(2.03 * at + 11.0) + 0.13 * lumps(4.1 * at + 31.0) + 0.07 * lumps(8.3 * at + 57.0)
}

/// One picture of a ball: what it gets from its right, left, above and below, and from the front,
/// from behind, how solid it is and how hot.
type Ball = Vec<[Vec4; 2]>;

/// Heat and soot with lumps on them that are too small for the gas itself: they were there in the
/// beginning, and go wherever that takes them. Soot has a ragged edge from that, and is hottest
/// between its lumps.
fn carved(gas: &Gas) -> Vec<Vec4> {
    let mut carved = vec![Vec4::ZERO; gas.stuff.len()];
    let slice = gas.size[0] * gas.size[1];
    fill(&mut carved, slice, |z, it| {
        for (own, it) in it.iter_mut().enumerate() {
            let (stuff, from) = (gas.stuff[z * slice + own], gas.from[z * slice + own].truncate());
            if stuff.y < 4e-3 {
                continue;
            }
            let lump = billows(from * 12.0 + 3.0);
            let lump = smoothstep(0.24, 0.72, lump);
            let eaten = 0.42 * (1.0 - lump);
            let soot = ((stuff.y - eaten) / (1.0 - eaten)).max(0.0);
            // Some parts of it burn out sooner than others.
            let lives = mix(0.60, 1.28, smoothstep(0.32, 0.68, billows(from * 4.2 + 90.0)));
            *it = vec4(stuff.x * mix(1.25, 0.52, lump) * lives, soot, 0.0, 0.0);
        }
    });
    carved
}

/// How much light gets into every cell from the side on which `axis` ends, or on which it begins.
fn lit(gas: &Gas, stuff: &[Vec4], axis: usize, ends: bool, thick: f32) -> Vec<f32> {
    let [w, h, d] = gas.size;
    let slice = w * h;
    // How much soot half of a cell adds to what the light has come through.
    let half = |index: usize| 0.5 * stuff[index].y * thick * gas.cell;
    // Most of it goes around in the smoke before it comes out again.
    let left = |deep: f32| 0.62 * (-0.85 * deep).exp() + 0.38 * (-0.16 * deep).exp();
    let mut light = vec![0.0_f32; stuff.len()];
    if axis == 2 {
        let mut deep = vec![0.0_f32; slice];
        for along in 0..d {
            let z = if ends { d - 1 - along } else { along };
            for (own, (light, deep)) in light[z * slice..][..slice].iter_mut().zip(&mut deep).enumerate() {
                let own = half(z * slice + own);
                *light = left(*deep + own);
                *deep += 2.0 * own;
            }
        }
        return light;
    }
    let (step, long, lines, apart) = if axis == 0 { (1, w, h, w) } else { (w, h, w, 1) };
    fill(&mut light, slice, |z, light| {
        for line in 0..lines {
            let mut deep = 0.0;
            for along in 0..long {
                let at = line * apart + step * if ends { long - 1 - along } else { along };
                let own = half(z * slice + at);
                light[at] = left(deep + own);
                deep += 2.0 * own;
            }
        }
    });
    light
}

/// Draws what is in the box as seen from the end of its z axis: a square around `middle` that reaches
/// so far to each side, in metres.
fn ball(gas: &Gas, middle: Vec3, reach: f32) -> Ball {
    /// How much a metre of soot hides, and how much light it swallows.
    const HIDES: f32 = 15.0;
    const DARKENS: f32 = 6.5;
    let stuff = carved(gas);
    let sides = [(0, true), (0, false), (1, true), (1, false), (2, true), (2, false)].map(|(axis, ends)| lit(gas, &stuff, axis, ends, DARKENS));
    let first: Vec<Vec4> = (0..stuff.len()).map(|it| vec4(sides[0][it], sides[1][it], sides[2][it], sides[3][it])).collect();
    let second: Vec<Vec4> = (0..stuff.len()).map(|it| vec4(sides[4][it], sides[5][it], stuff[it].y, stuff[it].x)).collect();
    let mut picture = vec![[Vec4::ZERO; 2]; SIDE * SIDE];
    let depth = gas.size[2];
    fill(&mut picture, SIDE, |row, line| {
        for (column, pixel) in line.iter_mut().enumerate() {
            let on = |at: usize| (at as f32 + 0.5) / SIDE as f32 * 2.0 - 1.0;
            let at = middle + reach * vec3(on(column), -on(row), 0.0);
            let at = at / gas.cell - 0.5;
            let inside = (0..2).all(|axis| (0.0..gas.size[axis] as f32 - 1.0).contains(&at[axis]));
            if !inside {
                continue;
            }
            let (mut left, mut sum, mut other) = (1.0_f32, Vec4::ZERO, Vec4::ZERO);
            for z in (0..depth).rev() {
                let there = vec3(at.x, at.y, z as f32);
                let it = between(&second, gas.size, there);
                if it.z < 1e-3 {
                    continue;
                }
                let hides = 1.0 - (-it.z * HIDES * gas.cell).exp();
                let share = left * hides;
                sum += between(&first, gas.size, there) * share;
                other += vec4(it.x, it.y, 0.0, it.w) * share;
                left *= 1.0 - hides;
                if left < 0.004 {
                    break;
                }
            }
            let solid = 1.0 - left;
            let whole = solid.max(1e-3);
            *pixel = [sum / whole, vec4(other.x / whole, other.y / whole, solid, other.w / whole)];
        }
    });
    picture
}

/// Fuel that bursts into flames all at once: the pictures follow it as it swells and rises.
fn balls(mut tell: impl FnMut(&str)) -> Vec<Ball> {
    /// For so many seconds in all. It is fast at first, so more of the pictures are from then.
    const LASTS: f32 = 2.4;
    const STEP: f32 = 1.0 / 85.0;
    let laws = Laws { lifts: 4.6, weighs: 0.6, whirls: 3.6, burns: 8.0, heats: 1.12, soots: 1.15, swells: 4.1, cools: 1.35, thins: 0.10, calms: 0.5, ..Laws::default() };
    let mut gas = Gas::new([128, 144, 128], 0.036);
    let from = gas.at(vec3(0.5, 0.36, 0.5));
    gas.each(|at, flow, stuff| {
        let off = at - from;
        let uneven = billows(at * 3.1 + 5.0);
        let edge = 0.37 * (0.62 + 0.85 * uneven);
        let there = 1.0 - smoothstep(0.72 * edge, edge, off.length());
        if there > 0.0 {
            let fuel = there * mix(0.35, 1.25, smoothstep(0.30, 0.70, billows(at * 5.3 + 40.0)));
            *stuff = vec4(0.9 * there, 0.10 * there, fuel, 0.0);
            // Some of it is thrown further than the rest.
            *flow = (off.normalize_or_zero() * 5.5 * there * smoothstep(0.35, 0.75, billows(at * 2.2 + 80.0))).extend(0.0);
        }
    });
    let mut pictures = Vec::with_capacity(COUNT);
    let (mut time, mut middle, mut reach) = (0.0, from, 0.5_f32);
    for index in 0..COUNT {
        let until = LASTS * ((index + 1) as f32 / COUNT as f32).powf(1.35);
        while time < until - 1e-4 {
            let seconds = (until - time).min(STEP);
            gas.step(seconds, &laws);
            time += seconds;
        }
        // A box around everything that one sees.
        let (mut low, mut high) = (Vec3::MAX, Vec3::MIN);
        let [w, h, _] = gas.size;
        for (index, it) in gas.stuff.iter().enumerate().filter(|it| it.1.y > 0.03) {
            debug_assert!(it.is_finite());
            let at = vec3((index % w) as f32, (index / w % h) as f32, (index / (w * h)) as f32) * gas.cell;
            (low, high) = (low.min(at), high.max(at));
        }
        middle = middle.lerp(0.5 * (low + high), 0.7).with_x(from.x).with_z(from.z);
        let needs = (high - middle).abs().max((middle - low).abs()).truncate().max_element() * 1.06;
        reach = reach.max(needs);
        pictures.push(ball(&gas, middle, reach));
        if index % 16 == 15 {
            tell(&format!("a ball of fire: {} of {COUNT} pictures, {reach:.1} m after {time:.1} s", index + 1));
        }
    }
    pictures
}

/// Lets flames go on for so many seconds from a time on: gives them fuel, and blows at them.
fn stoke(gas: &mut Gas, now: f32, seconds: f32) {
    let laws = Laws { lifts: 27.0, weighs: 0.0, whirls: 4.5, burns: 6.0, heats: 0.95, soots: 0.5, swells: 0.6, cools: 4.6, thins: 2.0, calms: 0.8, ..Laws::default() };
    // The air is never still. Its gusts are large, so one place in so many cells knows them all.
    const APART: usize = 8;
    let size = gas.size.map(|it| it / APART + 2);
    let apart = APART as f32 * gas.cell;
    let winds: Vec<Vec4> = (0..size.iter().product())
        .map(|index| {
            let at = vec3((index % size[0]) as f32, (index / size[0] % size[1]) as f32, (index / (size[0] * size[1])) as f32) * apart;
            let blows = |from: f32| billows(vec3(at.x * 2.0, at.y * 2.3 - 1.7 * now, at.z * 2.0) + vec3(from, 1.9 * now, from)) - 0.5;
            vec4(blows(13.0), 0.0, blows(71.0), 0.0) * 3.6 * seconds * smoothstep(0.1, 0.5, at.y)
        })
        .collect();
    let middle = gas.at(vec3(0.5, 0.0, 0.5));
    gas.each(|at, flow, stuff| {
        let away = at.with_y(0.0).distance(middle);
        let bed = (1.0 - smoothstep(0.10, 0.27, away)) * (1.0 - smoothstep(0.03, 0.08, (at.y - 0.10).abs()));
        if bed > 0.0 {
            // The fuel comes in gusts as well, here more and there less.
            let gusts = billows(vec3(at.x * 9.0, 3.4 * now, at.z * 9.0) + 9.0);
            let fuel = bed * smoothstep(0.31, 0.62, gusts);
            *stuff = stuff.max(vec4(0.85 * fuel, 0.4 * fuel, 1.1 * fuel, 0.0));
            flow.y = mix(flow.y, 0.9 + 0.9 * gusts, 0.5 * bed);
        }
        *flow += between(&winds, size, at / apart);
    });
    gas.step(seconds, &laws);
}

/// Flames that go on for ever, seen from two sides: how hot they are, and how solid.
fn burns(mut tell: impl FnMut(&str)) -> Vec<[Vec<[f32; 2]>; 2]> {
    /// Steps until they burn evenly, and from one picture to the next, of so many seconds each.
    const BEGINS: usize = 90;
    const APART: usize = 2;
    const STEP: f32 = 1.0 / 60.0;
    /// So many pictures the end is laid over the beginning.
    const FADES: usize = 14;
    let mut gas = Gas::new([96, 192, 96], 0.0115);
    let mut pictures = Vec::with_capacity(COUNT + FADES);
    for step in 1..=BEGINS + APART * (COUNT + FADES) {
        stoke(&mut gas, step as f32 * STEP, STEP);
        if step > BEGINS && (step - BEGINS).is_multiple_of(APART) {
            pictures.push([flames(&gas, false), flames(&gas, true)]);
            if pictures.len().is_multiple_of(26) {
                tell(&format!("flames: {} of {} pictures", pictures.len(), COUNT + FADES));
            }
        }
    }
    let late = pictures.split_off(COUNT);
    for (index, late) in late.iter().enumerate() {
        let share = (index as f32 + 0.5) / FADES as f32;
        for (now, late) in pictures[index].iter_mut().zip(late) {
            for (now, late) in now.iter_mut().zip(late) {
                *now = [0, 1].map(|it| mix(late[it], now[it], share));
            }
        }
    }
    pictures
}

/// Draws flames, which one can look through, from the end of the z axis or of the x axis.
fn flames(gas: &Gas, aside: bool) -> Vec<[f32; 2]> {
    const GLOWS: f32 = 9.5;
    const HIDES: f32 = 5.0;
    let mut picture = vec![[0.0; 2]; SIDE * SIDE];
    let [w, h, d] = gas.size;
    fill(&mut picture, SIDE, |row, line| {
        for (column, pixel) in line.iter_mut().enumerate() {
            let on = |at: usize, size: usize| (at as f32 + 0.5) / SIDE as f32 * size as f32 - 0.5;
            let (across, high) = (on(column, w), on(SIDE - 1 - row, h));
            let (mut left, mut glows) = (1.0_f32, 0.0);
            for deep in (0..d).rev() {
                let at = if aside { vec3(deep as f32, high, across) } else { vec3(across, high, deep as f32) };
                let it = between(&gas.stuff, gas.size, at);
                let hot = smoothstep(0.12, 0.80, it.x);
                glows += left * hot * GLOWS * gas.cell;
                left *= (-HIDES * (0.4 * hot + it.y) * gas.cell).exp();
            }
            *pixel = [1.0 - (-glows).exp(), 1.0 - left];
        }
    });
    picture
}

/// A sheet of all pictures, one after the other in rows from the top, each of them so many pixels wide.
fn sheet(side: usize, pixel: impl Fn(usize, usize) -> [u8; 4] + Sync) -> Image {
    let wide = ROWS * side;
    let mut pixels = vec![[0_u8; 4]; wide * wide];
    fill(&mut pixels, wide, |row, line| {
        for (column, it) in line.iter_mut().enumerate() {
            let picture = row / side * ROWS + column / side;
            *it = pixel(picture, row % side * side + column % side);
        }
    });
    Image { width: wide as u32, height: wide as u32, pixels }
}

/// Works all of them out and writes the pack. `pictures` is a folder for copies that people can look at.
pub fn prepare(to: &Path, pictures: Option<&Path>, mut tell: impl FnMut(&str)) -> Result<(), String> {
    let mut pack = PackWriter::create(to)?;
    let mut add = |name: &str, image: Image, levels: usize, format: Format| -> Result<(), String> {
        if let Some(folder) = pictures {
            for (channels, part) in [([0, 1, 2], "a"), ([2, 3, 3], "b")] {
                let rgb: Vec<u8> = image.pixels.iter().flat_map(|it| channels.map(|channel| it[channel])).collect();
                write_png(&folder.join(format!("{name}{part}.png")), image.width, image.height, png::ColorType::Rgb, &rgb)?;
            }
        }
        let levels = if levels == 1 { vec![image] } else { image.levels(Content::Numbers) };
        pack.add(&levels.iter().take(LEVELS).flat_map(|level| compress(level, format)).collect::<Vec<u8>>())?;
        Ok(())
    };
    let bytes = |numbers: Vec4| numbers.to_array().map(|it| (it.clamp(0.0, 1.0) * 255.0).round() as u8);
    let balls = balls(&mut tell);
    add("ball-light-", sheet(SIDE, |picture, at| bytes(balls[picture][at][0])), LEVELS, Format::Numbers)?;
    add("ball-body-", sheet(SIDE, |picture, at| bytes(balls[picture][at][1])), LEVELS, Format::Numbers)?;
    drop(balls);
    let flames = burns(&mut tell);
    let flames = sheet(SIDE, |picture, at| {
        let [[a, b], [c, d]] = [0, 1].map(|side| flames[picture][side][at]);
        bytes(vec4(a, b, c, d))
    });
    add("flames-", flames, LEVELS, Format::Numbers)?;
    let (sides, course) = burst::explodes(burst::BOX, burst::CELL, burst::SIDE, &mut tell);
    for (index, it) in sides.iter().enumerate() {
        add(&format!("burst-{index}-light-"), sheet(burst::SIDE, |picture, at| it[picture][at].sides), LEVELS, Format::Numbers)?;
        add(&format!("burst-{index}-body-"), sheet(burst::SIDE, |picture, at| it[picture][at].body), LEVELS, Format::Numbers)?;
    }
    // One pixel for four: nothing of it is as small as that.
    let half = burst::SIDE / 2;
    for (index, it) in sides.iter().enumerate() {
        let moves = |picture: usize, at: usize| {
            let first = 2 * (at / half * burst::SIDE + at % half);
            let four = [first, first + 1, first + burst::SIDE, first + burst::SIDE + 1].map(|at| it[picture][at].moves);
            let mean = |axis: usize| (four.iter().map(|it| u32::from(it[axis])).sum::<u32>() / 4) as u8;
            [mean(0), mean(1), 0, 255]
        };
        add(&format!("burst-{index}-moves-"), sheet(half, moves), 1, Format::Pair)?;
    }
    let burst = BurstIndex { side: (ROWS * burst::SIDE) as u32, levels: LEVELS as u32, moves: (ROWS * half) as u32, course };
    pack.finish(BlazeIndex { side: (ROWS * SIDE) as u32, levels: LEVELS as u32, layers: 3, burst })
}
