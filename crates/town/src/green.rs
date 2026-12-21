//! What grows beside and between roads: shrubs on the planted middle of a
//! boulevard, some of them in flower, with small trees and grass between them,
//! rows of trees along the pavements of the finest streets, and weeds in the
//! joints of the others.

use glam::{Vec2, vec2, vec3};
use studio_core::structures::{MEDIAN, median_lamps};
use studio_core::{HeightField, Network, Pavement};

use crate::dice::Dice;
use crate::lines::Pole;
use crate::mesh::{Facts, Plant};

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
            let (first, last) = (run.start + 0.6 * way.median, run.end - 0.6 * way.median);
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
                            turn: dice.range(0.0, 6.28),
                        });
                    }
                    // A small one on the other side fills the gap.
                    if dice.chance(0.5) && rooted(along, 0.6) {
                        plants.push(Plant {
                            asset: "shrub",
                            form: dice.pick(KINDS[kind]),
                            place: at(along + 0.3, -aside.signum() * dice.range(0.45, 0.75) * earth),
                            scale: dice.range(0.34, 0.56),
                            turn: dice.range(0.0, 6.28),
                        });
                    }
                    along += dice.range(0.62, 1.02) * size.max(0.7);
                }
                let gap = dice.range(1.8, 3.4);
                let middle = to + 0.5 * gap;
                if to + gap < last && rooted(middle, 1.6) {
                    let tree = dice.weigh(&[("slim_tree", 1.6), ("round_tree", 1.0), ("", 0.6)]);
                    let scale = if tree == "slim_tree" { dice.range(0.36, 0.55) } else { dice.range(0.24, 0.36) };
                    if !tree.is_empty() {
                        plants.push(Plant { asset: tree, form: dice.next() % 8, place: at(middle, 0.0), scale, turn: dice.range(0.0, 6.28) });
                    }
                    let below = dice.pick(&["calathea", "anthurium", "taro", "fern"]);
                    for number in 0..4 {
                        plants.push(Plant {
                            asset: below,
                            form: dice.next() % 8,
                            place: at(middle + (number as f32 - 1.5) * 0.5, dice.range(-0.7, 0.7) * earth),
                            scale: dice.range(0.45, 0.75) * if below == "taro" { 0.6 } else { 1.0 },
                            turn: dice.range(0.0, 6.28),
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
                        turn: turf.range(0.0, 6.28),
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
                        turn: dice.range(0.0, 6.28),
                    });
                }
            }
        }
    }
    plants
}

/// Trees along the pavements of boulevards and of streets with ornaments. They
/// leave room for gates, poles and corners.
pub fn street_trees(network: &Network, heights: &HeightField, poles: &[Pole], facts: &[Facts]) -> Vec<Plant> {
    /// From the edge of the road to the trunks.
    const ASIDE: f32 = 0.62;
    let flat = |at: glam::Vec3| vec2(at.x, at.z);
    let mut plants = Vec::new();
    let lined = |it: &studio_core::Way| it.pavement != Pavement::None && (it.median > 0.0 || it.pavement == Pavement::Patterned);
    for (index, way) in network.ways.iter().enumerate().filter(|(_, way)| !way.river && lined(way)) {
        // Whatever is near this road, so that not every pole of the world is asked.
        let (low, high) = way.course.pieces.iter().map(|it| it.bounds()).fold(
            (Vec2::MAX, Vec2::MIN),
            |(low, high), it| (low.min(it.0), high.max(it.1)),
        );
        let close = |at: &Vec2| at.cmpgt(low - 14.0).all() && at.cmplt(high + 14.0).all();
        let poles: Vec<Vec2> = poles.iter().map(|it| flat(it.foot)).filter(close).collect();
        let gates: Vec<[Vec2; 2]> = facts.iter().flat_map(|it| &it.ways_in).map(|it| it.map(flat)).filter(|it| close(&it[0])).collect();
        for side in [-1.0, 1.0] {
            let mut dice = Dice::new(way.id.0.wrapping_mul(31) ^ if side > 0.0 { 0x7ee5 } else { 0x0ee7 });
            let mut along = 9.0;
            while along < way.course.length - 9.0 {
                let station = way.course.at(along);
                let place = station.place + station.right() * side * (way.half_at(along) + ASIDE);
                along += dice.range(9.0, 15.0);
                let bridge = way.bridges.iter().any(|it| (it.start - 3.0..it.end + 3.0).contains(&along));
                let corner = network.at_without(place, index).is_some_and(|near| near.edge < 6.5);
                let pole = poles.iter().any(|it| it.distance(place) < 2.4);
                let gate = gates.iter().any(|[a, b]| {
                    let t = ((place - *a).dot(*b - *a) / a.distance_squared(*b).max(1e-3)).clamp(0.0, 1.0);
                    a.lerp(*b, t).distance(place) < 2.6
                });
                if bridge || corner || pole || gate || dice.chance(0.12) {
                    continue;
                }
                let level = heights.height(place.x, place.y) + way.kerb();
                let (tree, scale) = if dice.chance(0.7) { ("slim_tree", dice.range(0.62, 0.86)) } else { ("round_tree", dice.range(0.38, 0.50)) };
                plants.push(Plant { asset: tree, form: dice.next() % 8, place: vec3(place.x, level - 0.03, place.y), scale, turn: dice.range(0.0, 6.28) });
                // A few leaves hide where it comes out of the pavement.
                for turn in 0..3 {
                    let foot = place + Vec2::from_angle(turn as f32 * 2.1 + dice.unit()) * dice.range(0.10, 0.22);
                    plants.push(Plant {
                        asset: dice.pick(&["calathea", "weed", "grass"]),
                        form: dice.next() % 8,
                        place: vec3(foot.x, level, foot.y),
                        scale: dice.range(0.34, 0.5),
                        turn: dice.range(0.0, 6.28),
                    });
                }
            }
        }
    }
    plants
}
