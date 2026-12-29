//! A whole car that explodes: its fuel bursts out of it over the ground, burns wherever it gets air, rolls
//! upwards and is black smoke in the end. It is drawn from two sides, so that two of them beside each other
//! are not the same.

use glam::{IVec3, Vec2, Vec3, Vec4, ivec3, vec2, vec3, vec4};

use super::gas::{Gas, Laws, between, fill};
use super::{COUNT, billows, lit, lumps};
use crate::mesh::{mix, smoothstep};

/// The box of air in which it happens, in cells of so many metres, and how many pixels wide and high each of
/// its pictures is.
pub const BOX: [usize; 3] = [128, 160, 128];
pub const CELL: f32 = 0.1375;
pub const SIDE: usize = 384;
/// As far as this, in halves of a picture, nothing moves from one picture to the next. Matches blaze.wgsl.
pub const FAR: f32 = 0.25;
/// For how many seconds it is followed. It is fast at first, so more of the pictures are from then.
const LASTS: f32 = 4.2;
const EARLY: f32 = 1.7;
/// After so many pictures the lumps on it begin anew.
const ANEW: usize = 6;

/// What there is of it in a pixel of a picture, each number from 0 to 255: how much light it gets from its
/// right, left, above and below, then from the front and from behind, how solid it is and how hot, and how
/// far it moves until the next picture, to the right and up: see `BurstIndex`.
#[derive(Clone, Copy)]
pub struct Pixel {
    pub sides: [u8; 4],
    pub body: [u8; 4],
    pub moves: [u8; 2],
}

/// Where nothing is.
const EMPTY: Pixel = Pixel { sides: [0; 4], body: [0; 4], moves: [128; 2] };

fn bytes<const N: usize>(numbers: [f32; N]) -> [u8; N] {
    numbers.map(|it| (it.clamp(0.0, 1.0) * 255.0).round() as u8)
}

/// What the gas is like at a moment, as it is drawn: what is in every cell, how much each of the two sets of
/// lumps on it counts, and the light that gets there from the six sides of the box.
struct Moment<'a> {
    gas: &'a Gas,
    lumps: &'a Lumps,
    counts: [f32; 2],
    stuff: Vec<Vec4>,
    sides: [Vec<f32>; 6],
}

/// Round lumps with sharp creases between them, as on a cauliflower, in a box that goes on for ever.
struct Lumps(Vec<f32>);

impl Lumps {
    /// So many places along each side of it, for so many lumps.
    const SIDE: usize = 112;
    const COUNT: usize = 14;

    fn new() -> Self {
        let (side, count) = (Self::SIDE, Self::COUNT as i32);
        let middle = |cell: IVec3| {
            let own = cell.rem_euclid(IVec3::splat(count)).as_vec3();
            let luck = |by: f32| lumps(own * 7.31 + by).fract();
            let wild = |by: f32| (luck(by) * 91.7).fract();
            cell.as_vec3() + 0.12 + 0.76 * vec3(wild(3.7), wild(41.3), wild(97.9))
        };
        let mut all = vec![0.0; side * side * side];
        fill(&mut all, side * side, |z, it| {
            for (own, it) in it.iter_mut().enumerate() {
                let at = (vec3((own % side) as f32, (own / side) as f32, z as f32) + 0.5) * count as f32 / side as f32;
                let cell = at.floor().as_ivec3();
                let around = (0..27).map(|by| cell + ivec3(by % 3 - 1, by / 3 % 3 - 1, by / 9 - 1));
                let away = around.map(|it| middle(it).distance_squared(at)).fold(f32::MAX, f32::min).sqrt();
                *it = 1.0 - (away / 0.95).min(1.0);
            }
        });
        Self(all)
    }

    /// How high they are at a place, from 0 in a crease to 1. One of them is about 1 wide.
    fn at(&self, at: Vec3) -> f32 {
        let side = Self::SIDE as i32;
        let at = at * (Self::SIDE / Self::COUNT) as f32 - 0.5;
        let first = at.floor();
        let (f, first) = (at - first, first.as_ivec3());
        let value = |by: IVec3| {
            let it = (first + by).rem_euclid(IVec3::splat(side));
            self.0[((it.z * side + it.y) * side + it.x) as usize]
        };
        let row = |y: i32, z: i32| mix(value(ivec3(0, y, z)), value(ivec3(1, y, z)), f.x);
        let sheet = |z: i32| mix(row(0, z), row(1, z), f.y);
        mix(sheet(0), sheet(1), f.z)
    }

    /// Lumps on lumps on lumps, the largest of them as wide as a person is tall.
    fn all(&self, at: Vec3) -> f32 {
        let sizes = [(1.0 / 1.75, 0.40, 0.0), (1.0 / 0.82, 0.27, 3.3), (1.0 / 0.39, 0.20, 7.1), (1.0 / 0.19, 0.13, 11.9)];
        sizes.iter().map(|&(often, share, own)| share * self.at(at * often + own)).sum()
    }
}

/// Which way somebody looks at it.
#[derive(Clone, Copy)]
struct View {
    right: Vec3,
    ahead: Vec3,
    /// Which of the six sides of the box is on their right, on their left, above, below, in front and behind.
    order: [usize; 6],
}

/// How high all lumps together are on average.
const MIDDLE: f32 = 0.468;

const VIEWS: [View; 2] = [
    View { right: Vec3::X, ahead: Vec3::NEG_Z, order: [0, 1, 2, 3, 4, 5] },
    View { right: Vec3::NEG_Z, ahead: Vec3::NEG_X, order: [5, 4, 2, 3, 0, 1] },
];

/// How fast the fuel flies there, as a share of how fast it can: in some directions it bursts out in jets.
fn jets(way: Vec3) -> f32 {
    let uneven = smoothstep(0.30, 0.72, billows(way * 2.7 + 37.0));
    let ragged = billows(way * 7.0 + 71.0);
    0.40 + 0.60 * uneven + 0.40 * (ragged - 0.5)
}

/// Lets it explode in a box of so many cells of so many metres, and draws it in pictures that are `side`
/// pixels wide. For each of them: how many seconds after the beginning it is, how far it reaches to each
/// side, and how high its middle is above the ground, in metres.
pub fn explodes(size: [usize; 3], cell: f32, side: usize, mut tell: impl FnMut(&str)) -> ([Vec<Vec<Pixel>>; 2], Vec<[f32; 3]>) {
    let laws = Laws {
        lifts: 14.0,
        weighs: 0.6,
        whirls: 5.0,
        burns: 15.0,
        heats: 1.25,
        soots: 1.6,
        swells: 3.2,
        cools: 2.4,
        thins: 0.03,
        calms: 0.55,
        breathes: 0.60,
        keeps: 0.85,
        darkens: 1.5,
        smooths: 0.06,
    };
    let mut gas = Gas::on_the_ground(size, cell);
    let from = gas.at(vec3(0.5, 0.0, 0.5)) + Vec3::Y * 1.0;
    gas.each(|at, flow, stuff| {
        let off = (at - from) * vec3(1.0, 1.25, 1.0);
        let way = off.normalize_or(Vec3::Y);
        let edge = 1.9 * (0.62 + 0.75 * billows(way * 2.6 + 5.0));
        let there = 1.0 - smoothstep(0.70 * edge, edge, off.length());
        if there > 0.0 {
            let fuel = there * mix(0.45, 1.25, smoothstep(0.30, 0.70, billows(at * 2.4 + 40.0)));
            // Some of it has air enough, and the rest has to wait for it.
            let used = mix(0.15, 0.95, smoothstep(0.32, 0.66, billows(at * 1.7 + 90.0)));
            *stuff = vec4(1.0 * there, 0.25 * there, fuel, used * there);
            let far = off.length() / edge;
            // More of it goes up than along the ground.
            let steep = vec3(0.72, 1.0, 0.72) * (0.75 + 0.55 * way.y.max(0.0));
            *flow = (way * steep * 46.0 * far * jets(way)).extend(0.0);
        }
    });
    let (mut pictures, mut course): ([Vec<Vec<Pixel>>; 2], _) = (Default::default(), Vec::with_capacity(COUNT));
    let (mut time, mut middle, mut reach) = (0.0, from.y, 2.0_f32);
    let at = |index: usize| LASTS * (index as f32 / COUNT as f32).powf(EARLY);
    // The lumps go wherever the gas does. That tears them apart after a while, so there are two sets of them, which
    // begin anew by turns while one sees only the other.
    let lumps = Lumps::new();
    let places = gas.places();
    gas.other = places.clone();
    for index in 1..=COUNT {
        if index % ANEW == 0 {
            gas.from.clone_from(&places);
        } else if index % ANEW == ANEW / 2 {
            gas.other.clone_from(&places);
        }
        let until = at(index);
        while time < until - 1e-4 {
            let fastest = gas.flow.iter().map(|it| it.truncate().length_squared()).fold(1.0, f32::max).sqrt();
            let seconds = (until - time).min((3.2 * cell / fastest).clamp(1.0 / 150.0, 1.0 / 45.0));
            gusts(&mut gas, time, seconds);
            gas.step(seconds, &laws);
            time += seconds;
        }
        // A square around everything that one sees.
        let (mut low, mut high) = (Vec3::MAX, Vec3::MIN);
        let [w, h, _] = gas.size;
        for (index, _) in gas.stuff.iter().enumerate().filter(|it| it.1.y > 0.04) {
            let at = vec3((index % w) as f32, (index / w % h) as f32, (index / (w * h)) as f32) * cell;
            (low, high) = (low.min(at), high.max(at));
        }
        let (was, wide) = (middle, reach);
        let across = (high - from).max(from - low).with_y(0.0).max_element();
        reach = reach.max(1.04 * across.max(0.5 * (high.y - low.y.max(0.0))));
        middle = mix(middle, 0.5 * (high.y + low.y), 0.6).max(0.80 * reach);
        let next = at(index + 1) - until;
        // How the square itself moves and grows until the next one.
        let share = next / (until - at(index - 1));
        let own = [(middle - was) * share, (reach - wide) * share];
        let turn = (index % ANEW) as f32 / ANEW as f32;
        let one = 1.0 - (2.0 * turn - 1.0).abs();
        let moment = Moment::of(&gas, &lumps, [one, 1.0 - one]);
        for (view, pictures) in VIEWS.iter().zip(&mut pictures) {
            pictures.push(moment.seen(view, (from.with_y(middle), reach), side, next, own));
        }
        course.push([time, reach, middle]);
        if index % 8 == 0 {
            tell(&format!("a car explodes: {index} of {COUNT} pictures, {reach:.1} m to each side and {middle:.1} m high after {time:.2} s"));
        }
    }
    (pictures, course)
}

/// The air around it is never still, and the blast has left it in large whirls.
fn gusts(gas: &mut Gas, now: f32, seconds: f32) {
    let strong = 34.0 * (-now).exp() + 4.0;
    gas.each(|at, flow, stuff| {
        if stuff.y > 0.02 {
            let own = at * 0.55 - vec3(0.0, 1.6 * now, 0.0);
            let blows = |from: f32| lumps(own + from) + 0.55 * lumps(2.3 * own + from + 9.0) + 0.50 * lumps(5.3 * own + from + 27.0) - 1.025;
            *flow += (vec3(blows(3.0), 0.7 * blows(57.0), blows(113.0)) * strong * seconds).extend(0.0);
        }
    });
}

impl<'a> Moment<'a> {
    fn of(gas: &'a Gas, lumps: &'a Lumps, counts: [f32; 2]) -> Self {
        /// How much light a metre of soot swallows.
        const DARKENS: f32 = 1.35;
        // Ripples that are as short as the cells are none of the gas. What is a little larger gets clearer again.
        let once = smoothed(&gas.stuff, gas.size);
        let twice = smoothed(&once, gas.size);
        let stuff: Vec<Vec4> = once.iter().zip(&twice).map(|(once, twice)| (*once + 0.9 * (*once - *twice)).max(Vec4::ZERO)).collect();
        let sides = [(0, true), (0, false), (1, true), (1, false), (2, true), (2, false)].map(|(axis, ends)| lit(gas, &stuff, axis, ends, DARKENS));
        Self { gas, lumps, counts, stuff, sides }
    }

    /// How sooty and how hot it is at a place, counted in cells, with the lumps on it that are too small for the
    /// gas itself. They bulge out of it and are cool and black outside, and between them one sees what glows
    /// further inside.
    fn carved(&self, stuff: Vec4, at: Vec3) -> (f32, f32) {
        let gas = self.gas;
        let sets = [&gas.from, &gas.other].into_iter().zip(self.counts).filter(|it| it.1 > 0.0);
        let high: f32 = sets.map(|(from, counts)| counts * (self.lumps.all(between(from, gas.size, at).truncate()) - MIDDLE)).sum();
        let whole = self.counts[0].hypot(self.counts[1]);
        let high = (0.5 + 3.2 * high / whole).clamp(0.0, 1.0);
        // Thin smoke is not torn to pieces by it.
        let eaten = 0.72 * (1.0 - high) * smoothstep(0.05, 0.80, stuff.y);
        let soot = ((stuff.y - eaten) / (1.0 - eaten)).max(0.0);
        (soot, stuff.x * mix(1.32, 0.70, high))
    }

    /// Draws it for somebody who looks at it like that: a square around `middle` that reaches so far to each
    /// side. `next` seconds later comes the next picture, whose square has moved and grown by `own` until then.
    fn seen(&self, view: &View, (middle, reach): (Vec3, f32), side: usize, next: f32, own: [f32; 2]) -> Vec<Pixel> {
        /// How much a metre of soot hides.
        const HIDES: f32 = 3.4;
        let gas = self.gas;
        let size = gas.size;
        let most = vec3(size[0] as f32, size[1] as f32, size[2] as f32);
        let deep = size[0].max(size[2]);
        let sides = view.order.map(|it| &self.sides[it]);
        let mut picture = vec![EMPTY; side * side];
        fill(&mut picture, side, |row, line| {
            for (column, pixel) in line.iter_mut().enumerate() {
                let on = |at: usize| (at as f32 + 0.5) / side as f32 * 2.0 - 1.0;
                let (x, y) = (on(column), -on(row));
                let from = (middle + reach * (view.right * x + Vec3::Y * y)) / gas.cell - 0.5 * deep as f32 * view.ahead;
                let (mut left, mut lights, mut seen, mut glows, mut moves) = (1.0_f32, Vec4::ZERO, Vec4::ZERO, 0.0, Vec2::ZERO);
                for step in 0..deep {
                    let at = from + view.ahead * (step as f32 + 0.5) - 0.5;
                    if at.min_element() < 0.0 || (at - most + 1.0).max_element() > 0.0 {
                        continue;
                    }
                    let stuff = between(&self.stuff, size, at);
                    if stuff.y < 0.02 {
                        continue;
                    }
                    let (soot, heat) = self.carved(stuff, at);
                    if soot <= 0.0 {
                        continue;
                    }
                    let hides = 1.0 - (-soot * HIDES * gas.cell).exp();
                    let share = left * hides;
                    let light = sides.map(|it| single(it, size, at));
                    lights += vec4(light[0], light[1], light[2], light[3]) * share;
                    seen += vec4(light[4], light[5], 0.0, 0.0) * share;
                    // What is twice as hot shines sixteen times as bright.
                    glows += heat.powi(4) * share;
                    let flow = between(&gas.flow, size, at).truncate();
                    moves += vec2(flow.dot(view.right), flow.y) * share;
                    left *= 1.0 - hides;
                    if left < 0.004 {
                        break;
                    }
                }
                let solid = 1.0 - left;
                if solid < 1e-3 {
                    continue;
                }
                let heat = (glows / solid).powf(0.25);
                let moves = (moves / solid * next - vec2(0.0, own[0]) - vec2(x, y) * own[1]) / reach;
                *pixel = Pixel {
                    sides: bytes((lights / solid).to_array()),
                    body: bytes([seen.x / solid, seen.y / solid, solid, heat]),
                    moves: bytes((0.5 * moves / FAR + 0.5).to_array()),
                };
            }
        });
        // Between a pixel of it and an empty one the renderer finds something of both.
        (0..6).for_each(|_| spread(&mut picture, side));
        picture
    }
}

/// Gives empty pixels the light, the heat and the motion of those beside them, while nothing solid is there.
fn spread(picture: &mut [Pixel], side: usize) {
    let is_empty = |it: &Pixel| it.sides == [0; 4] && it.body == [0; 4];
    let old = picture.to_vec();
    for (index, pixel) in picture.iter_mut().enumerate().filter(|it| is_empty(it.1)) {
        let (x, y) = (index % side, index / side);
        let beside = [(x > 0, index.wrapping_sub(1)), (x + 1 < side, index + 1), (y > 0, index.wrapping_sub(side)), (y + 1 < side, index + side)];
        let full: Vec<Pixel> = beside.iter().filter(|it| it.0).map(|it| old[it.1]).filter(|it| !is_empty(it)).collect();
        let mean = |part: &dyn Fn(&Pixel) -> u8| (full.iter().map(|it| usize::from(part(it))).sum::<usize>() / full.len().max(1)) as u8;
        if !full.is_empty() {
            *pixel = Pixel {
                sides: [0, 1, 2, 3].map(|at| mean(&|it| it.sides[at])),
                body: [mean(&|it| it.body[0]), mean(&|it| it.body[1]), 0, mean(&|it| it.body[3])],
                moves: [0, 1].map(|at| mean(&|it| it.moves[at])),
            };
        }
    }
}

/// The same field where every cell gets half of what is in it and a quarter from both sides, along each axis.
fn smoothed(field: &[Vec4], [w, h, _]: [usize; 3]) -> Vec<Vec4> {
    let mut smooth = field.to_vec();
    for step in [1, w, w * h] {
        let old = smooth.clone();
        fill(&mut smooth, w * h, |z, it| {
            for (own, it) in it.iter_mut().enumerate() {
                let index = z * w * h + own;
                if index >= step && index + step < old.len() {
                    *it = 0.5 * old[index] + 0.25 * (old[index - step] + old[index + step]);
                }
            }
        });
    }
    smooth
}

/// What a field of single numbers holds at a place between its cells, counted in cells.
fn single(field: &[f32], [w, h, _]: [usize; 3], at: Vec3) -> f32 {
    let first = at.floor();
    let f = at - first;
    let index = (first.z as usize * h + first.y as usize) * w + first.x as usize;
    let row = |index: usize| mix(field[index], field[index + 1], f.x);
    let slice = |index: usize| mix(row(index), row(index + w), f.y);
    mix(slice(index), slice(index + w * h), f.z)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_car_explodes_rises_and_leaves_only_smoke() {
        const SIDE: usize = 24;
        let (sides, course) = explodes([32, 40, 32], 0.55, SIDE, |_| ());
        assert!(sides.iter().all(|it| it.len() == COUNT) && course.len() == COUNT);
        assert!(course.windows(2).all(|it| it[0][0] < it[1][0] && it[0][1] <= it[1][1]), "it shrinks: {course:?}");
        let [_, wide, high] = course[COUNT - 1];
        assert!((5.0..12.0).contains(&wide) && high > 1.5 * course[8][2], "{wide} m wide and {high} m high after {} m", course[8][2]);
        for pictures in &sides {
            // How hot what one sees of it is on average, from 0 to 255, and how much of the picture it covers.
            let about = |picture: usize| {
                let solid: Vec<&Pixel> = pictures[picture].iter().filter(|it| it.body[2] > 100).collect();
                let heat = solid.iter().map(|it| f32::from(it.body[3])).sum::<f32>() / solid.len().max(1) as f32;
                (heat, solid.len() as f32 / (SIDE * SIDE) as f32)
            };
            let [early, late] = [about(12), about(COUNT - 1)];
            assert!(early.0 > 3.0 * late.0 && late.0 < 50.0, "it has a heat of {} and then of {}", early.0, late.0);
            assert!(early.1 > 0.15 && late.1 > 0.10, "it covers {} and then {}", early.1, late.1);
        }
    }
}
