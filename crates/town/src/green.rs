//! What grows beside and between roads: clipped hedges on the planted middle of
//! a boulevard, some of them in flower, with small trees between them, and rows
//! of trees along the pavements of the finest streets.

use glam::{Vec2, vec2, vec3};
use studio_core::structures::{MEDIAN, median_lamps};
use studio_core::{HeightField, Network, Pavement};

use crate::dice::Dice;
use crate::lines::Pole;
use crate::mesh::{Facts, Plant};

/// The forms of the asset `hedge`: green ones, some with pink flowers, and one
/// with orange leaves. See hedge.rs of studio-assets.
const GREEN: [u32; 3] = [0, 1, 2];
const FLOWERING: [u32; 2] = [3, 4];
const ORANGE: [u32; 1] = [5];

pub fn boulevards(network: &Network) -> Vec<Plant> {
    /// From one piece of hedge to the next, which are a metre long.
    const STEP: f32 = 0.93;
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
        for run in runs {
            let mut dice = Dice::new(way.id.0.wrapping_mul(7919) ^ run.start as u32);
            let (mut from, last) = (run.start + 0.75 * way.median, run.end - 0.75 * way.median);
            while from < last - 1.0 {
                let to = (from + dice.range(7.0, 18.0)).min(last);
                let forms: &[u32] = dice.weigh(&[(&GREEN[..], 3.0), (&FLOWERING[..], 2.0), (&ORANGE[..], 0.45)]);
                let mut along = from + 0.5;
                while along + 0.4 < to {
                    if rooted(along, 0.8) {
                        let ahead = way.course.at(along).ahead;
                        // Nobody notices that every other piece is turned round.
                        let half_turn = if dice.chance(0.5) { std::f32::consts::PI } else { 0.0 };
                        plants.push(Plant {
                            asset: "hedge",
                            form: dice.pick(forms),
                            place: at(along, dice.range(-0.04, 0.04)),
                            scale: dice.range(0.95, 1.04),
                            turn: (-ahead.y).atan2(ahead.x) + half_turn,
                        });
                    }
                    along += STEP;
                }
                let gap = dice.range(1.7, 2.6);
                let middle = to + 0.5 * gap;
                if to + gap < last && rooted(middle, 1.6) {
                    let tree = dice.weigh(&[("slim_tree", 1.6), ("round_tree", 1.0), ("", 0.5)]);
                    let scale = if tree == "slim_tree" { dice.range(0.36, 0.52) } else { dice.range(0.24, 0.34) };
                    if !tree.is_empty() {
                        plants.push(Plant { asset: tree, form: dice.next() % 8, place: at(middle, 0.0), scale, turn: dice.range(0.0, 6.28) });
                    }
                    let below = dice.pick(&["calathea", "anthurium", "taro"]);
                    for number in 0..3 {
                        plants.push(Plant {
                            asset: below,
                            form: dice.next() % 8,
                            place: at(middle + (number as f32 - 1.0) * 0.55, dice.range(-0.45, 0.45)),
                            scale: dice.range(0.55, 0.8) * if below == "taro" { 0.6 } else { 1.0 },
                            turn: dice.range(0.0, 6.28),
                        });
                    }
                }
                from = to + gap;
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
                let level = heights.height(place.x, place.y) + way.pavement.kerb();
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
