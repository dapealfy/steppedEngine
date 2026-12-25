//! What grows beside and between roads: shrubs on the planted middle of a
//! boulevard, some of them in flower, with small trees and grass between them,
//! rows of trees along the finest streets and the lanes of parks, and weeds in
//! the joints of other pavements.

use glam::{Vec2, vec2, vec3};
use studio_core::structures::{MEDIAN, median_lamps};
use studio_core::{HeightField, Network, Pavement, RoadKind, Trees, Way};

use crate::dice::Dice;
use crate::layout::Lot;
use crate::lines::Pole;
use crate::mesh::{Facts, Plant};
use crate::signals::Post;

/// The forms of the asset `shrub`, as in library.rs of studio-assets: with small
/// leaves, with flowers, with orange leaves, and with large leaves.
const KINDS: [&[u32]; 4] = [&[0, 1, 2], &[3, 4], &[5], &[6, 7]];

pub fn boulevards(network: &Network) -> Vec<Plant> {
    let mut plants = Vec::new();
    for (index, way) in network.ways.iter().enumerate() {
        let runs = network.islands(index);
        if runs.is_empty() {
            continue;
        }
        let lamps = median_lamps(network, index);
        let lights: Vec<f32> = network.approaches(index).map(|it| it.before(it.lights())).collect();
        // Nothing takes root on a bridge, or right below a lamp.
        let rooted = |along: f32, room: f32| {
            let bridge = way.bridges.iter().any(|it| (it.start - 2.0..it.end + 2.0).contains(&along));
            !bridge && lamps.iter().all(|lamp| (lamp - along).abs() > room)
        };
        let at = |along: f32, aside: f32| {
            let station = way.course.at(along);
            let place = station.place + station.right() * aside;
            vec3(place.x, station.height + MEDIAN - 0.05, place.y)
        };
        // As far from its middle as there is earth.
        let earth = way.median - 0.22;
        for run in runs {
            let mut dice = Dice::new(way.id.0.wrapping_mul(7919) ^ run.start as u32);
            let (mut first, mut last) = (run.start + 0.6 * way.median, run.end - 0.6 * way.median);
            // Traffic lights keep the end that they stand on to themselves.
            for light in lights.iter().filter(|it| run.contains(it)) {
                if light - run.start < run.end - light {
                    first = first.max(light + 0.8);
                } else {
                    last = last.min(light - 0.8);
                }
            }
            let mut turf = dice.fork(5);
            let mut from = first + 0.3;
            while from < last - 1.0 {
                // One kind of shrub for a while, and here and there another one.
                let to = (from + dice.range(6.0, 17.0)).min(last - 0.3);
                let main = dice.weigh(&[(0, 2.6), (1, 2.0), (2, 0.5), (3, 1.3)]);
                let mut along = from + 0.35;
                while along < to - 0.2 {
                    let near_end = (along - from).min(to - along);
                    // They get smaller towards both ends of their row.
                    let size = dice.range(0.62, 1.08) * if near_end < 1.0 { 0.72 } else { 1.0 };
                    let kind = if dice.chance(0.84) { main } else { dice.below(KINDS.len()) };
                    let aside = dice.range(-0.42, 0.42) * earth;
                    if rooted(along, 0.75) {
                        plants.push(Plant {
                            asset: "shrub",
                            form: dice.pick(KINDS[kind]),
                            place: at(along, aside),
                            scale: size,
                            turn: dice.range(0.0, std::f32::consts::TAU),
                        });
                    }
                    // A small one on the other side fills the gap.
                    if dice.chance(0.5) && rooted(along, 0.6) {
                        plants.push(Plant {
                            asset: "shrub",
                            form: dice.pick(KINDS[kind]),
                            place: at(along + 0.3, -aside.signum() * dice.range(0.45, 0.75) * earth),
                            scale: dice.range(0.34, 0.56),
                            turn: dice.range(0.0, std::f32::consts::TAU),
                        });
                    }
                    along += dice.range(0.62, 1.02) * size.max(0.7);
                }
                let gap = dice.range(1.8, 3.4);
                let middle = to + 0.5 * gap;
                if to + gap < last && rooted(middle, 1.6) {
                    let tree = dice.weigh(&[("slim_tree", 1.6), ("round_tree", 1.0), ("", 0.6)]);
                    let scale = if tree == "slim_tree" { dice.range(0.36, 0.55) } else { dice.range(0.24, 0.36) };
                    let station = way.course.at(middle);
                    let hides = lights.iter().any(|it| (it - middle).abs() < 16.0);
                    if !tree.is_empty() && !hides && network.room(station.place, station.height + studio_core::STOREY..f32::MAX) > 3.0 {
                        plants.push(Plant { asset: tree, form: dice.next() % 8, place: at(middle, 0.0), scale, turn: dice.range(0.0, std::f32::consts::TAU) });
                    }
                    let below = dice.pick(&["calathea", "anthurium", "taro", "fern"]);
                    for number in 0..4 {
                        plants.push(Plant {
                            asset: below,
                            form: dice.next() % 8,
                            place: at(middle + (number as f32 - 1.5) * 0.5, dice.range(-0.7, 0.7) * earth),
                            scale: dice.range(0.45, 0.75) * if below == "taro" { 0.6 } else { 1.0 },
                            turn: dice.range(0.0, std::f32::consts::TAU),
                        });
                    }
                }
                from = to + gap;
            }
            // Grass covers all of it, taller where the mower does not reach.
            let mut along = run.start + 0.35;
            while along < run.end - 0.35 {
                // Its ends are round.
                let round = (along - run.start).min(run.end - along).min(way.median) / way.median;
                let reach = earth * (1.0 - (1.0 - round) * (1.0 - round)).sqrt();
                let bridge = way.bridges.iter().any(|it| (it.start - 1.0..it.end + 1.0).contains(&along));
                for number in 0..if bridge { 0 } else { 6 } {
                    // Four patches of the lawn side by side, and what else comes up.
                    let lawn = number < 4;
                    let aside = if lawn { (number as f32 - 1.5) / 1.75 + turf.range(-0.12, 0.12) } else { turf.range(-1.0, 1.0) };
                    let other = turf.weigh(&[("grass", 3.0), ("tall_grass", 0.9), ("weed", 0.2), ("fern", 0.12)]);
                    let kind = if lawn { "turf" } else { other };
                    let scale = match kind {
                        "turf" => turf.range(0.80, 1.20),
                        "grass" => turf.range(0.45, 0.85),
                        "tall_grass" => turf.range(0.30, 0.50),
                        _ => turf.range(0.25, 0.45),
                    };
                    plants.push(Plant {
                        asset: kind,
                        form: turf.next() % 8,
                        place: at(along + turf.range(-0.2, 0.2), aside * reach),
                        scale,
                        turn: turf.range(0.0, std::f32::consts::TAU),
                    });
                }
                along += 0.40;
            }
        }
    }
    plants
}

/// Weeds and grass in the joints of pavements that nobody looks after.
pub fn weeds(network: &Network, heights: &HeightField) -> Vec<Plant> {
    let mut plants = Vec::new();
    for (index, way) in network.ways.iter().enumerate().filter(|(_, way)| way.damage > 0.0 && way.pavement != Pavement::None) {
        for side in [-1.0, 1.0] {
            let mut dice = Dice::new(way.id.0.wrapping_mul(613) ^ if side > 0.0 { 0x3eed } else { 0x5eed });
            let mut along = 2.0;
            while along < way.course.length - 2.0 {
                let station = way.course.at(along);
                // Behind the kerb, or along the wall.
                let aside = if dice.chance(0.45) { dice.range(0.20, 0.30) } else { dice.range(1.52, 1.74) };
                let place = station.place + station.right() * side * (way.half_at(along) + aside);
                along += dice.range(3.0, 13.0) / (0.4 + way.damage);
                let bridge = way.bridges.iter().any(|it| (it.start - 3.0..it.end + 3.0).contains(&along));
                if bridge || network.at_without(place, index).is_some_and(|near| near.edge < 1.0) {
                    continue;
                }
                let level = heights.height(place.x, place.y) + way.kerb();
                for _ in 0..1 + dice.below(3) {
                    let shift = station.ahead * dice.range(-0.3, 0.3);
                    let kind = dice.weigh(&[("grass", 3.0), ("weed", 1.0), ("tall_grass", 0.8)]);
                    plants.push(Plant {
                        asset: kind,
                        form: dice.next() % 8,
                        place: vec3(place.x + shift.x, level - 0.02, place.y + shift.y),
                        scale: dice.range(0.22, 0.50) * if kind == "tall_grass" { 0.7 } else { 1.0 },
                        turn: dice.range(0.0, std::f32::consts::TAU),
                    });
                }
            }
        }
    }
    plants
}

/// How far from the edge of a road its trees stand, how far apart they are, and
/// how much that differs, in metres.
fn row(way: &Way) -> (f32, f32, f32) {
    // On a pavement they stand close to the kerb, where there is a gap in it.
    let aside = if way.pavement == Pavement::None { 1.9 } else { 0.62 };
    match way.trees {
        Trees::Columns if way.kind == RoadKind::Lane => (aside, 4.0, 0.0),
        Trees::Columns => (aside, 7.0, 0.0),
        Trees::Palms => (aside + 0.3, 9.0, 0.6),
        _ => (aside, 9.0, 6.0),
    }
}

/// Trees along the roads that have any. They leave room for gates, poles, corners
/// and paths, which are only in the second network.
pub fn street_trees(
    network: &Network,
    paths: &Network,
    heights: &HeightField,
    poles: &[Pole],
    posts: &[Post],
    lots: &[Lot],
    facts: &[Facts],
) -> Vec<Plant> {
    let flat = |at: glam::Vec3| vec2(at.x, at.z);
    let mut plants = Vec::new();
    for (index, way) in network.ways.iter().enumerate().filter(|(_, way)| !way.river && way.trees != Trees::None) {
        let (aside, apart, loose) = row(way);
        let paved = way.pavement != Pavement::None;
        // Whatever is near this road, so that not every pole of the world is asked.
        let (low, high) = way.course.pieces.iter().map(|it| it.bounds()).fold(
            (Vec2::MAX, Vec2::MIN),
            |(low, high), it| (low.min(it.0), high.max(it.1)),
        );
        let close = |at: &Vec2| at.cmpgt(low - 14.0).all() && at.cmplt(high + 14.0).all();
        let poles: Vec<Vec2> = poles.iter().map(|it| flat(it.foot)).filter(close).collect();
        let lights: Vec<Vec2> = posts.iter().map(|it| flat(it.foot)).filter(close).collect();
        let gates: Vec<[Vec2; 2]> = facts.iter().flat_map(|it| &it.ways_in).map(|it| it.map(flat)).filter(|it| close(&it[0])).collect();
        let around = |it: &&Lot| it.middle().cmpgt(low - 60.0).all() && it.middle().cmplt(high + 60.0).all();
        let lots: Vec<&Lot> = lots.iter().filter(|it| !it.kind.is_green()).filter(around).collect();
        let ends = if paved { 9.0 } else { 0.5 * apart };
        for side in [-1.0, 1.0] {
            let mut dice = Dice::new(way.id.0.wrapping_mul(31) ^ if side > 0.0 { 0x7ee5 } else { 0x0ee7 });
            let mut along = ends;
            while along < way.course.length - ends {
                let station = way.course.at(along);
                let place = station.place + station.right() * side * (way.half_at(along) + aside);
                along += apart + dice.range(0.0, 1.0) * loose;
                let bridge = way.bridges.iter().any(|it| (it.start - 3.0..it.end + 3.0).contains(&along));
                let room = if paved { 6.5 } else { 1.9 };
                let corner = network.at_without(place, index).is_some_and(|near| near.edge < room)
                    || paths.at_without(place, index).is_some_and(|near| near.edge < 1.2);
                let built = lots.iter().any(|it| it.distance(place) < 0.9);
                // A crown would hide the lights from those who drive up to them.
                let pole = poles.iter().any(|it| it.distance(place) < 2.4) || lights.iter().any(|it| it.distance(place) < 13.0);
                let gate = gates.iter().any(|[a, b]| {
                    let t = ((place - *a).dot(*b - *a) / a.distance_squared(*b).max(1e-3)).clamp(0.0, 1.0);
                    a.lerp(*b, t).distance(place) < 2.6
                });
                if bridge || corner || built || pole || gate || dice.chance(if loose > 1.0 { 0.12 } else { 0.0 }) {
                    continue;
                }
                let level = heights.height(place.x, place.y) + way.kerb();
                let (tree, scale) = match way.trees {
                    Trees::Columns => ("column_tree", dice.range(0.86, 1.08)),
                    Trees::Palms => ("coconut_palm", dice.range(0.72, 0.92)),
                    _ if dice.chance(0.7) => ("slim_tree", dice.range(0.62, 0.86)),
                    _ => ("round_tree", dice.range(0.38, 0.50)),
                };
                plants.push(Plant { asset: tree, form: dice.next() % 8, place: vec3(place.x, level - 0.03, place.y), scale, turn: dice.range(0.0, std::f32::consts::TAU) });
                // A few leaves hide where it comes out of the pavement.
                for turn in 0..if paved { 3 } else { 0 } {
                    let foot = place + Vec2::from_angle(turn as f32 * 2.1 + dice.unit()) * dice.range(0.10, 0.22);
                    plants.push(Plant {
                        asset: dice.pick(&["calathea", "weed", "grass"]),
                        form: dice.next() % 8,
                        place: vec3(foot.x, level, foot.y),
                        scale: dice.range(0.34, 0.5),
                        turn: dice.range(0.0, std::f32::consts::TAU),
                    });
                }
            }
        }
    }
    plants
}
