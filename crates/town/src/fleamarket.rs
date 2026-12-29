//! A flea market, after the one at Jalan Kayu Aya in Seminyak: white tents with pointed roofs in rows, a lane of dark
//! pavers between them below a net that keeps the sun off, its name in rusty letters over the way in, and stalls full
//! of dresses, shirts, sarongs, bags of rattan, hats, sunglasses, dreamcatchers and carvings. One walks through all
//! of it. The tents, the net and what is made of cloth are built here; the goods that have to be looked at from very
//! close are props that Meshy made: see [`Prop`].
//!
//! Nobody laid its land out with a ruler: its walls run crooked, the rows of tents are not equally long, and those
//! at the back are turned as the walls behind them are. What the tents leave of the land is trodden earth, where
//! bananas and palms grow.
//!
//! x runs to the right as seen from the street, y up from the earth of the yard, and z from the street into the
//! market. In the frame of a stall x runs along its row, -z points out of it to those who pass, and its origin is the
//! middle of its floor.

mod wares;

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use glam::{Vec2, Vec3, vec2, vec3};

use crate::Lot;
use crate::dice::Dice;
use crate::lettering::Hand;
use crate::mesh::{Detail, Kit, Paint, look};
use crate::props::{Dye, Prop};
use crate::store::yard;

use wares::Ware;

/// How wide and deep a tent is, how high its eaves are, and how high its point.
const TENT: f32 = 3.0;
const HALF: f32 = 0.5 * TENT;
const EAVE: f32 = 2.3;
const PEAK: f32 = 3.75;
/// Half the width of the lane in the middle, and how far the backs of two rows are apart.
const LANE: f32 = 1.7;
const GAP: f32 = 0.2;
/// So far from the street the first tents stand, and so many stand on each side of the lane in the middle.
const FRONT: f32 = 8.0;
const ROW: usize = 7;
/// Where those rows end, and how far from the middle the rows behind them reach.
const END: f32 = FRONT + ROW as f32 * TENT;
const REACH: f32 = LANE + 2.0 * TENT + GAP;
/// The floors of the stalls lie so much above the earth, and the pavers so much.
const FLOOR: f32 = 0.12;
const PAVED: f32 = 0.02;
/// How high the net hangs over the lane in the middle.
const NET: f32 = 3.05;
/// How much of the sky is seen below a tent.
const SHADE: f32 = 0.5;
/// The stall at whose table somebody takes the money: the fourth on the left of the lane in the middle.
const TILL: usize = 3;

/// The corners of the paved land, around from the left end of its front as one sees it from the street. The first
/// two lie at the street, and the last one where the first tents stand.
const LAND: [Vec2; 9] = [
    vec2(-8.0, 1.0),
    vec2(12.5, 1.0),
    vec2(14.2, 13.0),
    vec2(10.9, 21.5),
    vec2(11.3, 31.5),
    vec2(2.5, 39.5),
    vec2(-10.9, 33.5),
    vec2(-14.6, 18.5),
    vec2(-10.2, FRONT),
];
/// Where its right edge is as far from the street as the first tents: up to there the yard in front of them reaches.
const YARD_END: Vec2 = vec2(13.49, FRONT);

const EARTH: Paint = Paint::new(look::EARTH, [138, 112, 84]).aged(0.5);
const YARD: Paint = Paint::new(look::PAVERS, [156, 153, 146]).aged(0.5);
const PAVERS: Paint = Paint::new(look::PAVERS, [128, 128, 130]).aged(0.6);
const LINE: Paint = Paint::new(look::PAINT, [214, 214, 206]).aged(0.6);
const TILES: Paint = Paint::new(look::FLOOR, [222, 224, 220]).aged(0.4);
const WALL: Paint = Paint::new(look::PLASTER, [198, 194, 184]).aged(0.75);
const TARP: Paint = Paint::new(look::CLOTH, [234, 234, 228]).aged(0.2);
/// The walls of the tents are older than their roofs, and stained by rain and dust.
const LINING: Paint = Paint::new(look::PAINT, [226, 220, 204]).aged(0.55).with([18, 0, 0]);
const SHADE_NET: Paint = Paint::new(look::CLOTH, [66, 70, 84]).aged(0.3);
const PIPE: Paint = Paint::new(look::PAINT, [228, 230, 230]).aged(0.3).with([110, 0, 0]);
const GANTRY: Paint = Paint::new(look::PAINT, [88, 102, 114]).aged(0.45).with([70, 0, 0]);
const RUST: Paint = Paint::new(look::PAINT, [172, 90, 42]).aged(0.7).with([10, 0, 0]);
const BULB: Paint = Paint::new(look::LAMP, [255, 232, 186]);

/// Tents side by side.
struct Row {
    /// The middle of the floor of its first tent, and how far its frame is turned from that of the market. The
    /// others follow along its own x.
    first: Vec2,
    turn: f32,
    wares: &'static [Ware],
    /// Whether its first tent on its left, and its last one on its right, looks at the yard in front of the market.
    open: [bool; 2],
}

impl Row {
    /// Which way its own x runs.
    fn along(&self) -> Vec2 {
        vec2(self.turn.cos(), -self.turn.sin())
    }
}

/// Two rows look at each other over the lane in the middle, and one stands with its back to each of them and looks
/// at a lane along the wall. Two tents stand where the wall on the left gives way, and two rows close the market at
/// its far end, each turned as the wall behind it.
fn rows() -> [Row; 7] {
    use Ware::{Bags, Baskets, Carvings, Dreams, Dresses, Hats, Sarongs, Shirts};
    let (inner, outer) = (LANE + HALF, REACH - HALF);
    let (near, far) = (FRONT + HALF, END - HALF);
    [
        Row { first: vec2(-inner, near), turn: -FRAC_PI_2, wares: &[Dresses, Bags, Carvings, Shirts, Dreams, Hats, Sarongs], open: [true, false] },
        Row { first: vec2(inner, far), turn: FRAC_PI_2, wares: &[Shirts, Carvings, Dresses, Baskets, Hats, Dresses, Bags], open: [false, true] },
        Row { first: vec2(-outer, far), turn: FRAC_PI_2, wares: &[Baskets, Dresses, Shirts, Bags, Sarongs, Shirts], open: [false, true] },
        Row { first: vec2(outer, near), turn: -FRAC_PI_2, wares: &[Sarongs, Shirts, Baskets, Dresses, Bags, Dreams], open: [true, false] },
        Row { first: vec2(-12.37, 19.80), turn: -1.3287, wares: &[Hats, Sarongs], open: [false, false] },
        Row { first: vec2(-7.55, 32.97), turn: -0.4210, wares: &[Carvings, Dresses, Hats], open: [false, false] },
        Row { first: vec2(3.43, 36.15), turn: 0.7378, wares: &[Bags, Shirts, Dreams], open: [false, false] },
    ]
}

/// A tent with what is sold below it.
struct Stall {
    /// The middle of its floor.
    at: Vec2,
    /// How far its frame is turned from that of the market.
    turn: f32,
    ware: Ware,
    number: usize,
    /// No other tent stands on its left, so the wall there is its own.
    ends: bool,
    /// The side on which it looks at the yard in front of the market, if it does: there it has no wall.
    open: Option<f32>,
}

impl Stall {
    fn kit<'a>(&self, kit: &'a mut Kit<'_>) -> Kit<'a> {
        kit.at(vec3(self.at.x, FLOOR, self.at.y), self.turn)
    }
}

fn stalls() -> Vec<Stall> {
    let mut all = Vec::new();
    for row in rows() {
        let last = row.wares.len() - 1;
        for (place, &ware) in row.wares.iter().enumerate() {
            let open = if place == 0 && row.open[0] {
                Some(-1.0)
            } else if place == last && row.open[1] {
                Some(1.0)
            } else {
                None
            };
            let at = row.first + row.along() * TENT * place as f32;
            all.push(Stall { at, turn: row.turn, ware, number: all.len(), ends: place == 0, open });
        }
    }
    all
}

pub fn flea_market(kit: &mut Kit<'_>, lot: &Lot) {
    yard(kit, lot, EARTH);
    let dice = Dice::new(lot.seed).fork(97);
    let stalls = stalls();
    people(kit, &stalls);
    garden(kit, &dice);
    forecourt(kit);
    ground(kit);
    walls(kit, &dice);
    gate(kit);
    net(kit);
    for stall in &stalls {
        tent(&mut stall.kit(kit), stall.ends, stall.open);
    }
    kit.furnished(|kit| {
        for stall in &stalls {
            stall.ware.lay_out(&mut stall.kit(kit).in_shade(SHADE), stall.open, &mut dice.fork(stall.number as u32));
        }
        seats(kit);
    });
}

/// Who is there: somebody sells at every third stall, one of them takes the money at a table, and others stand in
/// the lanes and look at what there is. They are known from everywhere, whatever of the market is drawn from there.
fn people(kit: &mut Kit<'_>, stalls: &[Stall]) {
    const SHIRTS: [[u8; 3]; 5] = [[176, 58, 46], [40, 104, 132], [222, 190, 96], [70, 122, 74], [224, 222, 214]];
    stalls[TILL].kit(kit).register(vec3(0.25, 1.05, -0.95), SHIRTS[0]);
    for (index, stall) in stalls.iter().filter(|it| it.number % 3 == 1).enumerate() {
        stall.kit(kit).keeper(vec3(0.35, 0.0, -0.15), Vec2::NEG_Y, SHIRTS[(index + 1) % SHIRTS.len()]);
    }
    let beside = |place: usize| FRONT + HALF + TENT * place as f32;
    // In the lane in the middle they look at the stalls on both of its sides by turns.
    for place in 0..ROW {
        let side = if place % 2 == 0 { -1.0 } else { 1.0 };
        kit.customer(vec3(side * (LANE - 0.65), PAVED, beside(place)), vec2(side, 0.0));
    }
    for (side, places) in [(-1.0, [2, 5]), (1.0, [1, 4])] {
        for place in places {
            kit.customer(vec3(side * (REACH + 0.75), PAVED, beside(place)), vec2(-side, 0.0));
        }
    }
    // And at the far end at the two rows that are turned.
    kit.customer(vec3(-4.0, PAVED, 31.0), vec2(-0.41, 0.91));
    kit.customer(vec3(4.0, PAVED, 31.5), vec2(0.67, 0.74));
}

/// What grows on the earth that the pavers leave: palms and bananas in its corners, and a tree with a bench in its
/// shade beside the way in.
fn garden(kit: &mut Kit<'_>, dice: &Dice) {
    let mut dice = dice.fork(3);
    kit.plant("round_tree", vec3(LANE + 2.9, 0.0, FRONT - 3.3), 0.85, dice.seed());
    for (asset, x, z, size) in [
        ("coconut_palm", -11.6, 3.4, 1.0),
        ("banana", -13.0, 6.6, 1.0),
        ("banana", -13.6, 10.6, 0.85),
        ("shrub", -10.0, 2.2, 1.0),
        ("coconut_palm", 13.9, 3.6, 0.9),
        ("shrub", 13.8, 6.4, 0.9),
        ("banana", 13.4, 26.0, 0.9),
        ("banana", 13.6, 35.0, 1.0),
        ("coconut_palm", 12.6, 37.4, 1.05),
        ("banana", 9.0, 38.6, 0.85),
        ("banana", -13.2, 36.4, 1.0),
        ("coconut_palm", -12.4, 39.0, 0.95),
        ("banana", -7.0, 38.8, 0.9),
        ("frangipani", 11.9, 12.8, 0.9),
        ("taro", 2.4, 37.6, 1.0),
        ("taro", 3.4, 4.2, 0.9),
    ] {
        kit.plant(asset, vec3(x, 0.0, z), size * dice.range(0.92, 1.08), dice.seed());
    }
}

/// What stands between the street and the tents: places for scooters and for a car, a bench, and what sells
/// something to eat where the wall on the right gives way.
fn forecourt(kit: &mut Kit<'_>) {
    for bay in 0..4 {
        kit.bay(vec3(-7.3 + 0.95 * bay as f32, 0.0, 2.7));
    }
    kit.car_bay(vec3(9.4, 0.0, 2.5), Vec2::X);
    kit.furnished(|kit| {
        // Whoever sits on the bench looks at the way in.
        kit.prop(Prop::Bench, vec3(LANE + 2.3, 0.0, FRONT - 2.1), -FRAC_PI_2);
        kit.prop(Prop::LitterBin, vec3(-9.1, 0.0, FRONT - 1.6), PI - 0.4);
        kit.prop(Prop::HatStand, vec3(-(LANE + 1.0), PAVED, FRONT - 1.2), 0.3);
        kit.prop(Prop::TrinketTable, vec3(8.9, PAVED, FRONT + 9.6), FRAC_PI_2);
        kit.prop(Prop::FoodCart, vec3(11.6, PAVED, FRONT + 1.9), PI + 0.5);
        kit.prop(Prop::CafeSet, vec3(9.8, PAVED, FRONT + 4.6), 0.4);
        kit.prop(Prop::CafeSet, vec3(12.3, PAVED, FRONT + 7.4), -0.6);
        kit.prop_there(Prop::PlasticChair, vec3(10.3, PAVED, FRONT + 2.3), FRAC_PI_2, 1.0, Some(Dye::Colour([44, 96, 160])));
    });
}

/// Pale pavers in the yard at the street, dark ones from there on, the tiled floors that the tents stand on, and the
/// white lines across the lane in the middle.
fn ground(kit: &mut Kit<'_>) {
    let on = |corners: &[Vec2]| -> Vec<Vec3> { corners.iter().map(|it| vec3(it.x, PAVED, it.y)).collect() };
    let last = LAND[LAND.len() - 1];
    kit.fan(&on(&[LAND[0], LAND[1], YARD_END, last]), Vec3::Y, 0.95, YARD);
    let mut market = vec![last, YARD_END];
    market.extend(&LAND[2..LAND.len() - 1]);
    kit.fan(&on(&market), Vec3::Y, 0.95, PAVERS);
    for row in rows() {
        let long = TENT * row.wares.len() as f32;
        let mut kit = kit.at(vec3(row.first.x, 0.0, row.first.y), row.turn);
        kit.block_shaded(vec3(-HALF, 0.0, -HALF), vec3(long - HALF, FLOOR, HALF), TILES, [0.85, 0.8], false);
    }
    if kit.near() {
        let mut kit = kit.little();
        for step in 0..=ROW {
            let z = FRONT + TENT * step as f32;
            kit.level([-LANE, z - 0.05, LANE, z + 0.05], PAVED + 0.005, 0.9, LINE);
        }
    }
}

/// The walls of the neighbours around the paved land, from where the first tents stand on, and the rails of sarongs
/// that stand in front of three of them.
fn walls(kit: &mut Kit<'_>, dice: &Dice) {
    const HIGH: f32 = 1.95;
    let mut corners = vec![YARD_END];
    corners.extend(&LAND[2..]);
    for (number, pair) in corners.windows(2).enumerate() {
        let (way, long) = ((pair[1] - pair[0]).normalize(), pair[0].distance(pair[1]));
        // In this frame x runs along the wall, and z from it into the market. Every other wall is a little
        // higher, so that no two of their faces lie in the same place where they meet.
        let mut wall = kit.at(vec3(pair[0].x, 0.0, pair[0].y), (-way.y).atan2(way.x));
        let high = HIGH + 0.012 * (number % 2) as f32;
        wall.block_shaded(vec3(-0.1, 0.0, -0.2), vec3(long + 0.1, high, 0.0), WALL, [0.7, 1.0], false);
        // Rails of sarongs stand at the long walls beside the lanes, and look into the market.
        let stretch = match number {
            2 => Some([0.6, long - 0.6]),
            5 => Some([0.6, 7.4]),
            6 => Some([0.6, long - 0.8]),
            _ => None,
        };
        if let Some([from, to]) = stretch {
            let mut dice = dice.fork(40 + number as u32);
            let rails = ((to - from) / 2.5) as usize;
            for rail in 0..rails {
                let x = from + (to - from) * (rail as f32 + 0.5) / rails as f32;
                let colours = dice.pick(&[0.0, 0.2, 0.45, 0.7]);
                wall.prop_there(Prop::SarongRail, vec3(x, PAVED, 0.36), dice.range(-0.04, 0.04), 1.0, (colours > 0.0).then_some(Dye::Turned(colours)));
            }
        }
    }
}

/// The way in: a frame of steel over the lane in the middle, with the name of the market on it in letters of rusty
/// sheet, and a lamp at each of its posts.
fn gate(kit: &mut Kit<'_>) {
    const HIGH: f32 = 3.3;
    let (x, z) = (LANE + 0.3, FRONT - 0.85);
    for side in [-1.0, 1.0] {
        kit.lamp(vec3(side * (x - 0.3), HIGH - 0.35, z - 0.3), vec3(1.0, 0.86, 0.62) * 5.0, 8.0);
        kit.solid(vec3(side * x - 0.06, 0.0, z - 0.06), vec3(side * x + 0.06, HIGH, z + 0.06), true);
    }
    if !kit.sees(1.2) {
        return;
    }
    for side in [-1.0, 1.0] {
        kit.post(vec3(side * x, 0.0, z), vec3(0.1, HIGH, 0.1), GANTRY);
        // A strut from each post to the beam.
        kit.beam(vec3(side * x, HIGH - 0.75, z), vec3(side * (x - 0.75), HIGH, z), 0.05, 0.05, GANTRY);
    }
    kit.block_shaded(vec3(-x - 0.25, HIGH, z - 0.06), vec3(x + 0.25, HIGH + 0.14, z + 0.06), GANTRY, [0.8, 1.0], true);
    if !kit.sees(0.5) {
        return;
    }
    // The sheet is seen from both of its sides, and from behind the name reads backwards.
    for (out, z) in [(Vec3::NEG_Z, z - 0.025), (Vec3::Z, z + 0.025)] {
        let at = |it: Vec2| vec3(it.x, HIGH + 0.14 + it.y, z);
        kit.centred(Hand::Heavy, "fleamarket", [0.84, 2.0 * x + 0.3], &at, out, RUST);
    }
    if kit.near() {
        let mut kit = kit.little();
        for side in [-1.0, 1.0] {
            kit.lathe(vec3(side * (x - 0.3), HIGH - 0.42, z - 0.3), &[(0.0, 0.0), (0.05, 0.03), (0.05, 0.08), (0.02, 0.13)], 10, BULB);
        }
    }
}

/// The net over the lane in the middle: posts of white pipe at the corners of the tents, pipes across from one to
/// the other, and on them a dark net that sags from pipe to pipe. A bulb hangs below every other pipe.
fn net(kit: &mut Kit<'_>) {
    let x = LANE - 0.1;
    let pipe_at = |step: usize| FRONT + TENT * step as f32;
    for step in (1..ROW).step_by(2) {
        kit.lamp(vec3(0.0, NET - 0.4, pipe_at(step)), vec3(1.0, 0.84, 0.6) * 4.5, 9.0);
    }
    for step in 0..=ROW {
        for side in [-1.0, 1.0] {
            kit.solid(vec3(side * x - 0.05, 0.0, pipe_at(step) - 0.05), vec3(side * x + 0.05, NET, pipe_at(step) + 0.05), true);
        }
    }
    if kit.detail >= Detail::Far {
        // From far away it is one dark sheet, which stops nobody.
        kit.little().level([-x, FRONT, x, END], NET, 1.0, SHADE_NET);
        return;
    }
    let sides = kit.sides(8);
    for step in 0..=ROW {
        let z = pipe_at(step);
        for side in [-1.0, 1.0] {
            kit.tube(&[vec3(side * x, 0.0, z), vec3(side * x, NET, z)], &[0.032], sides, PIPE);
        }
        kit.tube(&[vec3(-x, NET, z), vec3(x, NET, z)], &[0.024], sides, PIPE);
    }
    for side in [-1.0, 0.0, 1.0] {
        kit.tube(&[vec3(side * x, NET, FRONT), vec3(side * x, NET, END)], &[0.022], sides, PIPE);
    }
    let faces = if kit.near() { [4, 6] } else { [1, 2] };
    for bay in 0..ROW {
        // It lies on the pipes, hangs between them, and more so in the middle of the lane.
        let at = |u: f32, v: f32| {
            let hangs = (PI * v).sin() * (0.07 + 0.09 * (PI * u).sin()) + 0.012 * (17.0 * u + 5.0 * bay as f32).sin();
            vec3(x * (2.0 * u - 1.0), NET + 0.03 - hangs, pipe_at(bay) + TENT * v)
        };
        kit.surface(faces, vec2(2.0 * x, TENT), &at, &|_| Vec3::Y, 1.0, SHADE_NET);
    }
    if kit.near() {
        let mut kit = kit.little();
        for step in (1..ROW).step_by(2) {
            let top = vec3(0.0, NET - 0.02, pipe_at(step));
            kit.tube(&[top, top - Vec3::Y * 0.3], &[0.004], 4, GANTRY);
            kit.lathe(top - Vec3::Y * 0.43, &[(0.0, 0.0), (0.045, 0.03), (0.045, 0.075), (0.02, 0.13)], 10, BULB);
        }
    }
}

/// A tent over the origin of this frame: four legs, a roof that sweeps up to a point, a hem of scallops that the wind
/// moves, a wall of tarpaulin at its back and one on its right, and one on its left if no other tent stands there.
/// On a side that is `open` to the yard it has none.
fn tent(kit: &mut Kit<'_>, ends: bool, open: Option<f32>) {
    let legs = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].map(|(x, z)| vec3(x, 0.0, z) * (HALF - 0.05));
    let sides: Vec<f32> = [1.0, -1.0].into_iter().filter(|&side| (side > 0.0 || ends) && open != Some(side)).collect();
    // Nobody gets through its walls, and whoever drives into one of its legs stops there.
    kit.solid(vec3(-HALF, 0.0, HALF - 0.08), vec3(HALF, EAVE, HALF - 0.02), false);
    for &side in &sides {
        let (inner, outer) = (side * (HALF - 0.03), side * (HALF + 0.03));
        kit.solid(vec3(inner.min(outer), 0.0, 0.35 - HALF), vec3(inner.max(outer), EAVE, HALF), false);
    }
    for foot in legs {
        kit.solid(foot - vec3(0.04, 0.0, 0.04), foot + vec3(0.04, EAVE, 0.04), true);
    }
    // From its eaves, where `share` is 1, the roof rises to its point ever more steeply.
    let rise = |share: f32| EAVE + (PEAK - EAVE) * (1.0 - share).powf(1.7);
    let around = |side: usize| {
        let (sin, cos) = (side as f32 * FRAC_PI_2).sin_cos();
        (vec3(cos, 0.0, sin), vec3(-sin, 0.0, cos))
    };
    if kit.detail >= Detail::Far {
        // From far away four flat faces and its back wall are enough, and none of them stops anybody.
        let mut kit = kit.little();
        for side in 0..4 {
            let (out, along) = around(side);
            let eave = |way: f32| (out + along * way) * HALF + Vec3::Y * EAVE;
            kit.tri([eave(-1.0), eave(1.0), Vec3::Y * (PEAK - 0.45)], out + Vec3::Y, 1.0, TARP);
        }
        if kit.sees(TENT - 1.0) {
            kit.upright(vec2(-HALF, HALF - 0.05), vec2(HALF, HALF - 0.05), 0.0, EAVE, [0.6, 0.9], TARP);
        }
        return;
    }
    let pipe = kit.sides(8);
    for foot in legs {
        kit.tube(&[foot, foot + Vec3::Y * EAVE], &[0.021], pipe, PIPE);
    }
    for pair in 0..4 {
        let [from, to] = [legs[pair], legs[(pair + 1) % 4]].map(|it| it + Vec3::Y * (EAVE - 0.02));
        kit.tube(&[from, to], &[0.017], pipe, PIPE);
    }
    let faces = if kit.near() { [6, 5] } else { [2, 3] };
    for side in 0..4 {
        let (out, along) = around(side);
        let at = |u: f32, v: f32| (out + along * (2.0 * u - 1.0)) * (HALF * (1.0 - v)) + Vec3::Y * rise(1.0 - v);
        kit.surface(faces, vec2(TENT, 2.3), &at, &|_| out + Vec3::Y, 1.0, TARP);
    }
    kit.tube(&[Vec3::Y * (PEAK - 0.08), Vec3::Y * (PEAK + 0.32)], &[0.035, 0.006], pipe, TARP);
    // The walls hang from the pipes around its eaves.
    drape(kit, vec2(-HALF, HALF - 0.05), vec2(HALF, HALF - 0.05));
    for &side in &sides {
        drape(kit, vec2(side * HALF, 0.35 - HALF), vec2(side * HALF, HALF - 0.05));
    }
    let mut hem = kit.hanging(EAVE);
    for side in 0..4 {
        let (out, along) = around(side);
        let at = |way: f32, down: f32| (out + along * way) * HALF + Vec3::Y * (EAVE - down);
        if !hem.near() {
            // A little before the walls.
            hem.face([at(-1.0, 0.0), at(1.0, 0.0), at(1.0, 0.2), at(-1.0, 0.2)].map(|it| it + 0.02 * out), out, 0.95, TARP);
            continue;
        }
        const SCALLOPS: usize = 6;
        for scallop in 0..SCALLOPS {
            let [from, to] = [scallop, scallop + 1].map(|it| 2.0 * it as f32 / SCALLOPS as f32 - 1.0);
            hem.face([at(from, 0.0), at(to, 0.0), at(to, 0.13), at(from, 0.13)], out, 0.95, TARP);
            hem.tri([at(from, 0.13), at(to, 0.13), at(0.5 * (from + to), 0.27)], out, 0.95, TARP);
        }
    }
    if kit.near() {
        // What is rolled up of its front walls is tied to the legs there.
        let mut kit = kit.little();
        for side in [-1.0, 1.0] {
            let foot = vec3(side * (HALF - 0.1), 0.95, 0.1 - HALF);
            kit.tube(&[foot, foot + Vec3::Y * 0.6, foot + Vec3::Y * (EAVE - 1.1)], &[0.05, 0.04, 0.046], 8, LINING);
        }
    }
}

/// A wall of tarpaulin from one place on the plan of a tent to another. It hangs from the pipe at the eaves in folds
/// that get deeper towards the ground, where less of the light gets to it.
fn drape(kit: &mut Kit<'_>, from: Vec2, to: Vec2) {
    let (low, high) = (0.03, EAVE - 0.02);
    if !kit.near() {
        return kit.upright(from, to, low, high, [0.45, 0.8], LINING);
    }
    let long = from.distance(to);
    let across = vec2(from.y - to.y, to.x - from.x) / long;
    let folds = (long / 0.21).round();
    let at = |u: f32, v: f32| {
        let deep = (0.008 + 0.022 * v) * (u * folds * TAU).sin() + 0.012 * v * (u * folds * 2.7 + 1.3).sin();
        let place = from.lerp(to, u) + across * deep;
        vec3(place.x, high - (high - low) * v, place.y)
    };
    const STRIPS: usize = 4;
    for strip in 0..STRIPS {
        // From the eaves down in strips, each a little darker than the one above it.
        let part = |u: f32, v: f32| at(u, (strip as f32 + v) / STRIPS as f32);
        let shade = 0.82 - 0.08 * strip as f32;
        kit.surface([4 * folds as usize, 1], vec2(long, (high - low) / STRIPS as f32), &part, &|_| vec3(across.x, 0.0, across.y), shade, LINING);
    }
}

/// Chairs of plastic in the lanes, where those who sell sit when nobody buys.
fn seats(kit: &mut Kit<'_>) {
    const RED: [u8; 3] = [190, 42, 38];
    const GREY: [u8; 3] = [150, 150, 148];
    const PINK: [u8; 3] = [236, 84, 150];
    let beside = |place: f32| FRONT + TENT * place;
    for (prop, x, place, dye) in [
        (Prop::PlasticChair, -(LANE - 0.4), 1.05, RED),
        (Prop::PlasticChair, LANE - 0.4, 2.95, GREY),
        (Prop::Stool, LANE - 0.45, 4.1, PINK),
        (Prop::PlasticChair, -(LANE - 0.4), 5.0, RED),
        (Prop::Stool, -(REACH + 0.5), 2.1, PINK),
        (Prop::PlasticChair, REACH + 0.45, 4.9, GREY),
    ] {
        // They look across their lane.
        let turn = if (x < 0.0) == (x.abs() < REACH) { FRAC_PI_2 } else { -FRAC_PI_2 };
        kit.prop_there(prop, vec3(x, PAVED, beside(place)), turn, 0.8, Some(Dye::Colour(dye)));
    }
}

#[cfg(test)]
mod tests {
    use studio_core::BuildingKind;

    use super::*;
    use crate::inside::ways::Ways;
    use crate::mesh::Mesh;
    use crate::tests::some_lot;

    fn built(detail: Detail) -> Mesh {
        let size = BuildingKind::FleaMarket.size();
        let lot = Lot { front: Vec2::ZERO, into: vec2(0.0, 1.0), level: 0.0, street: 0.0, low: 0.0, width: size.x, depth: size.y, ..some_lot(BuildingKind::FleaMarket, 1) };
        let mut mesh = Mesh::default();
        flea_market(&mut Kit::new(&mut mesh, detail, Vec3::ZERO, lot.into), &lot);
        mesh
    }

    #[test]
    fn it_fits_its_land_and_gets_plainer_with_the_distance() {
        let size = BuildingKind::FleaMarket.size();
        assert!(LAND.iter().all(|it| it.x.abs() < 0.5 * size.x - 0.25 && (0.5..size.y - 0.25).contains(&it.y)));
        let mut last = usize::MAX;
        for detail in Detail::ALL {
            let mesh = built(detail);
            let (low, high) = mesh.bounds();
            assert!(low.x >= -0.5 * size.x - 0.01 && high.x <= 0.5 * size.x + 0.01, "{detail:?}: from {low} to {high}");
            assert!(high.z <= size.y + 0.01 && high.y < PEAK + 0.5, "{detail:?}: up to {high}");
            assert!(mesh.triangles() < last, "{detail:?} has {} triangles", mesh.triangles());
            last = mesh.triangles();
        }
        let near = built(Detail::Near);
        assert!(near.triangles() < 160_000 && built(Detail::Distant).triangles() < 400);
        // Its stalls are full, but not of more things than a street of shops.
        assert!((400..900).contains(&near.props.len()), "{} props", near.props.len());
    }

    #[test]
    fn every_tent_stands_on_the_paved_land_and_none_in_another() {
        let stalls = stalls();
        assert_eq!(stalls.len(), 34);
        let axes = |it: &Stall| [vec2(it.turn.cos(), -it.turn.sin()), vec2(it.turn.sin(), it.turn.cos())];
        let corners = |it: &Stall| {
            let [along, back] = axes(it);
            [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].map(|(x, z)| it.at + (along * x + back * z) * HALF)
        };
        // On the land, and a hand away from its edge or further: a line from there to the east crosses an odd
        // number of its edges.
        let inside = |at: Vec2| {
            let mut within = false;
            for corner in 0..LAND.len() {
                let (a, b) = (LAND[corner], LAND[(corner + 1) % LAND.len()]);
                let share = ((at - a).dot(b - a) / (b - a).length_squared()).clamp(0.0, 1.0);
                if at.distance(a.lerp(b, share)) < 0.2 {
                    return false;
                }
                within ^= (a.y > at.y) != (b.y > at.y) && at.x < a.x + (at.y - a.y) * (b.x - a.x) / (b.y - a.y);
            }
            within
        };
        // Whether a place lies below a tent, a hand away from its edge or further in.
        let below = |tent: &Stall, at: Vec2| axes(tent).into_iter().all(|axis| axis.dot(at - tent.at).abs() < HALF - 0.08);
        for stall in &stalls {
            assert!(corners(stall).into_iter().all(inside), "tent {} at {} reaches over the wall", stall.number, stall.at);
            for other in stalls.iter().filter(|it| it.number != stall.number) {
                let reaches = corners(stall).into_iter().chain([stall.at]).any(|at| below(other, at));
                assert!(!reaches, "tents {} and {} stand in each other", stall.number, other.number);
            }
        }
    }

    #[test]
    fn one_gets_through_every_lane_and_to_everybody() {
        let mesh = built(Detail::Far);
        let size = BuildingKind::FleaMarket.size();
        let flat = |it: Vec3| vec2(it.x, it.z);
        let ways = Ways::new(&mesh, [vec2(-0.5 * size.x, -1.0), vec2(0.5 * size.x, size.y)], vec2(0.0, 1.5), 0.28);
        // Seen along z, x runs to the other side than in the world.
        let lanes = [vec2(0.0, END + 1.5), vec2(REACH + 1.3, FRONT + 6.0), vec2(-REACH - 1.3, END - 9.0), vec2(0.5, END + 3.0)];
        for (name, place) in lanes.into_iter().map(|it| ("a lane", it)).chain(mesh.facts.customers.iter().map(|it| ("a customer", flat(it.0)))) {
            assert!(ways.get_to(place), "{name} at {place}\n{}", ways.plan());
        }
        assert_eq!(mesh.facts.keepers.len(), 11);
        let register = mesh.facts.register.expect("somebody takes the money");
        // Whoever stands there is behind the table, on the floor of the stall.
        assert!((register.y - 1.05 - FLOOR).abs() < 1e-4, "{register}");
        for keeper in mesh.facts.keepers.iter().map(|it| it.0).chain([register + vec3(0.86, -1.05, 0.0)]) {
            let chest = keeper + Vec3::Y * 0.9;
            assert!((keeper.y - FLOOR).abs() < 1e-4 && mesh.firm.iter().all(|it| !inside(it.places, chest)), "somebody stands in something at {keeper}");
        }
    }

    /// Whether a place lies in the box around a body.
    fn inside(places: [Vec3; 8], at: Vec3) -> bool {
        let (low, high) = places.iter().fold((Vec3::MAX, Vec3::MIN), |(low, high), it| (low.min(*it), high.max(*it)));
        at.cmpgt(low + 0.02).all() && at.cmplt(high - 0.02).all()
    }

    #[test]
    fn the_same_lamps_burn_and_the_same_people_stand_there_at_every_distance() {
        let near = built(Detail::Near);
        assert_eq!(near.lamps.len(), 5);
        for detail in [Detail::Middle, Detail::Far, Detail::Distant] {
            let mesh = built(detail);
            assert_eq!(mesh.lamps, near.lamps, "{detail:?}");
            assert_eq!((&mesh.facts.keepers, &mesh.facts.customers, &mesh.facts.bays), (&near.facts.keepers, &near.facts.customers, &near.facts.bays));
            assert_eq!((mesh.facts.plants.len(), mesh.facts.car_bays.len()), (17, 1));
        }
    }
}
