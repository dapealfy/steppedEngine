//! Walks along every road of the island and says where something is wrong with
//! it: where the ground sticks out of it or falls away below it, also where it
//! meets others, where it is too
//! steep or has a hump, where a bridge leaves the ground, where roads that meet
//! lie at different heights, and where one ends in nothing.
//! `cargo run --release -p studio-core --example road_check [-- NAME]`
//! With a name it lists every problem of the roads that have it in theirs.

use std::sync::Arc;

use glam::Vec2;
use studio_core::*;

/// One problem: how bad it is, where, and what.
struct Problem {
    size: f32,
    place: Vec2,
    along: f32,
    what: &'static str,
}

fn main() {
    let wanted = std::env::args().nth(1);
    let gpu = Gpu::open().expect("a GPU");
    let scene = Scene::island();
    let network = Arc::new(Network::of(&scene));
    let mut terrain = Terrain::new(&gpu, scene.size, scene.resolution());
    terrain.lay(&network);
    terrain.flood(scene.sea);
    terrain.build(&gpu, &scene.layers);
    let heights = terrain.heights_now(&gpu).clone();

    let mut totals: Vec<(&'static str, u32, f32)> = Vec::new();
    let mut worst: Vec<(f32, String)> = Vec::new();
    for (index, way) in network.ways.iter().enumerate().filter(|(_, way)| !way.river) {
        let name = &scene.roads[index].name;
        let mut problems: Vec<Problem> = Vec::new();
        let steepest = if way.kind == RoadKind::Highway { 0.06 } else { way.kind.steepest() * 1.25 };
        let long = way.course.length;
        let mut along = 0.0;
        while along <= long {
            let at = way.course.at(along);
            let bridge = way.bridges.iter().any(|it| (it.start..it.end).contains(&along));
            // There the deck covers the ground, which may sink below it.
            let decked = way.bridges.iter().any(|it| (it.start - 3.0..it.end + 3.0).contains(&along));
            let mut add = |size: f32, place: Vec2, what: &'static str| problems.push(Problem { size, place, along, what });
            if at.grade.abs() > steepest {
                add(at.grade.abs(), at.place, "too steep");
            }
            // A hump or a dip: how far it is from a straight line over some metres.
            let reach = 6.0;
            if along > reach && along < long - reach {
                let (before, after) = (way.course.at(along - reach).height, way.course.at(along + reach).height);
                let off = at.height - 0.5 * (before + after);
                if off.abs() > 0.32 {
                    add(off.abs(), at.place, if off > 0.0 { "hump" } else { "dip" });
                }
            }
            for share in [-0.95, -0.5, 0.0, 0.5, 0.95] {
                let place = at.place + at.right() * share * way.half_at(along);
                let across = share * way.half_at(along);
                let camber = 0.02 * ((across * across + 0.25).sqrt() - 0.5);
                let ground = heights.height(place.x, place.y);
                // Where roads meet, the ground lies between them, because the more
                // important one decides.
                let other = network.at_without(place, index).filter(|near| near.edge < 11.0 && !near.bridge);
                let other = other.map(|near| near.station.height).filter(|it| (it - at.height).abs() < STOREY);
                if let Some(other) = other.filter(|_| !bridge) {
                    let (low, high) = (at.height.min(other), at.height.max(other));
                    if ground > high + 0.12 {
                        add(ground - high, place, "ground above a junction");
                    } else if ground < low - 0.12 - camber - 0.06 {
                        add(low - ground, place, "ground below a junction");
                    }
                    continue;
                }
                let off = ground - (at.height - camber);
                if bridge {
                    if off > -0.25 {
                        add(off + 0.25, place, "ground in a bridge");
                    }
                } else if off > if decked { 0.03 } else { 0.12 } {
                    add(off, place, "ground above the road");
                } else if off < -0.12 && !decked {
                    add(-off, place, "ground below the road");
                }
            }
            along += 1.0;
        }
        // Other roads that it meets.
        for junction in network.junctions(index) {
            let along = 0.5 * (junction.from + junction.to) as f32;
            let at = way.course.at(along.min(long));
            let other = &network.ways[junction.with];
            let Some((there, _)) = other.course.nearest(at.place) else { continue };
            let gap = (other.course.at(there).height - at.height).abs();
            if gap > 0.25 {
                problems.push(Problem { size: gap, place: at.place, along, what: "meets at another height" });
            }
        }
        if problems.is_empty() {
            continue;
        }
        // Neighbouring metres are one problem.
        let mut merged: Vec<Problem> = Vec::new();
        for it in problems {
            match merged.iter_mut().rev().find(|last| last.what == it.what) {
                Some(last) if it.along - last.along < 12.0 => {
                    last.along = it.along;
                    if it.size > last.size {
                        (last.size, last.place) = (it.size, it.place);
                    }
                }
                _ => merged.push(it),
            }
        }
        for it in &merged {
            match totals.iter_mut().find(|total| total.0 == it.what) {
                Some(total) => (total.1, total.2) = (total.1 + 1, total.2.max(it.size)),
                None => totals.push((it.what, 1, it.size)),
            }
            let line = format!("{:7.2}  {:24} {name} at {:.0} m, [{:.0}, {:.0}]", it.size, it.what, it.along, it.place.x, it.place.y);
            if wanted.as_ref().is_some_and(|wanted| name.contains(wanted.as_str())) {
                println!("{line}");
            }
            let weight = if it.what == "too steep" { 10.0 } else { 1.0 };
            worst.push((it.size * weight, line));
        }
    }
    for (name, place) in scene.dead_ends(&network) {
        println!("{name} leads nowhere: it ends at [{:.0}, {:.0}]", place.x, place.y);
    }
    if wanted.is_none() {
        worst.sort_by(|a, b| b.0.total_cmp(&a.0));
        for (_, line) in worst.iter().take(60) {
            println!("{line}");
        }
    }
    println!();
    for (what, count, most) in totals {
        println!("{what:24} {count:4} times, {most:.2} at most");
    }
}
