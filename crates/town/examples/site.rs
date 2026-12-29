//! Writes what stands around a place of the island into a file, to look for free land and to see what a new
//! place moves: `cargo run --release -p studio-town --example site -- X Z HALF OUT.json` takes everything within
//! HALF metres east, west, north and south of X, Z. `scripts/site-map.py` draws a map of that file.
//! `PROBE="x,z;x,z"` before it also says how far those places are from the next road, and `WITHOUT=FleaMarket`
//! leaves the buildings of a kind out: the two files, with and without, show what else has changed.

use std::fmt::Write;
use std::sync::Arc;

use glam::vec2;
use studio_core::*;
use studio_town::Settled;

fn main() {
    let words: Vec<String> = std::env::args().skip(1).collect();
    let number = |index: usize| words[index].parse::<f32>().expect("a number");
    let (middle, half) = (vec2(number(0), number(1)), number(2));
    let gpu = Gpu::open().expect("a GPU");
    let mut scene = Scene::island();
    // `WITHOUT=FleaMarket` leaves the buildings of that kind out, to see what else changes with them.
    if let Ok(kind) = std::env::var("WITHOUT") {
        scene.buildings.retain(|it| format!("{:?}", it.kind) != kind);
    }
    let network = Arc::new(Network::of(&scene));
    let mut terrain = Terrain::new(&gpu, scene.size, scene.resolution());
    terrain.lay(&network);
    terrain.flood(scene.sea);
    terrain.build(&gpu, &scene.layers);
    let heights = terrain.heights_now(&gpu).clone();
    let pools: Vec<Pool> = scene.lakes.iter().filter_map(|lake| lake.fill(&heights, scene.sea)).collect();
    let settled = Settled::new(&scene, &network, &heights, &pools);
    let inside = |at: glam::Vec2| (at - middle).abs().max_element() < half;
    let mut out = String::from("{\n");
    let sea = scene.sea.map_or("null".into(), |it| it.to_string());
    writeln!(out, "\"middle\": [{}, {}], \"half\": {half}, \"sea\": {sea},", middle.x, middle.y).unwrap();
    out.push_str("\"towns\": [");
    let towns: Vec<String> = scene.towns.iter().map(|it| format!("[{:?}, {:.1}, {:.1}, {:.1}, {:.2}]", it.name, it.centre.x, it.centre.y, it.radius, it.density)).collect();
    out.push_str(&towns.join(", "));
    out.push_str("],\n\"roads\": [\n");
    let roads: Vec<String> = scene
        .roads
        .iter()
        .filter(|road| road.points.iter().any(|it| inside(it.place)))
        .map(|road| {
            let points: Vec<String> = road.points.iter().map(|it| format!("[{:.1},{:.1},{:.2}]", it.place.x, it.place.y, it.height)).collect();
            format!("[{:?}, \"{:?}\", {:.1}, [{}]]", road.name, road.kind, road.width, points.join(","))
        })
        .collect();
    out.push_str(&roads.join(",\n"));
    out.push_str("\n],\n\"paths\": [\n");
    let paths: Vec<String> = settled
        .paths
        .iter()
        .filter(|path| path.points.iter().any(|it| inside(it.0)))
        .map(|path| {
            let points: Vec<String> = path.points.iter().map(|it| format!("[{:.1},{:.1}]", it.0.x, it.0.y)).collect();
            format!("[{:.2}, [{}]]", path.half, points.join(","))
        })
        .collect();
    out.push_str(&paths.join(",\n"));
    out.push_str("\n],\n\"lots\": [\n");
    let lots: Vec<String> = settled
        .lots
        .iter()
        .enumerate()
        .filter(|(_, lot)| inside(lot.middle()))
        .map(|(index, lot)| {
            let corners: Vec<String> = lot.corners().iter().map(|it| format!("[{:.1},{:.1}]", it.x, it.y)).collect();
            format!(
                "[{index}, \"{:?}\", [{}], {:.2}, {:.2}, {:.2}, {:.1}, {:.1}, {}, [{:.2},{:.2}], [{:.3},{:.3}]]",
                lot.kind,
                corners.join(","),
                lot.level,
                lot.street,
                lot.low,
                lot.width,
                lot.depth,
                lot.inner,
                lot.front.x,
                lot.front.y,
                lot.into.x,
                lot.into.y
            )
        })
        .collect();
    out.push_str(&lots.join(",\n"));
    out.push_str("\n],\n\"camps\": [");
    let camps: Vec<String> = settled.camps.iter().filter(|it| inside(vec2(it.foot.x, it.foot.z))).map(|it| format!("[{:.1},{:.1}]", it.foot.x, it.foot.z)).collect();
    out.push_str(&camps.join(","));
    out.push_str("],\n\"green\": [");
    let green: Vec<String> = settled.green.iter().filter(|it| inside(vec2(it.place.x, it.place.z))).map(|it| format!("[{:.1},{:.1},{:?}]", it.place.x, it.place.z, it.asset)).collect();
    out.push_str(&green.join(","));
    // The ground every four metres, row after row from the north.
    let step = (half / 130.0).max(4.0);
    let count = (2.0 * half / step) as usize + 1;
    write!(out, "],\n\"step\": {step}, \"count\": {count}, \"heights\": [").unwrap();
    let mut all = Vec::with_capacity(count * count);
    for row in 0..count {
        for column in 0..count {
            let at = middle - half + vec2(column as f32, row as f32) * step;
            all.push(format!("{:.2}", heights.height(at.x, at.y)));
        }
    }
    out.push_str(&all.join(","));
    out.push_str("]\n}\n");
    std::fs::write(&words[3], out).expect("it can be written");
    // What the road is like at places that were asked about: `PROBE="x,z;x,z"`.
    for place in std::env::var("PROBE").unwrap_or_default().split(';').filter(|it| !it.is_empty()) {
        let (x, z) = place.split_once(',').expect("x,z");
        let at = vec2(x.trim().parse().expect("a number"), z.trim().parse().expect("a number"));
        match network.at(at) {
            Some(near) => {
                let way = &network.ways[near.way];
                println!(
                    "{at}: edge {:.2}, across {:.2}, along {:.1}, road at {} going {} at {:.2} m, half {:.2}, kerb {:.2}, setback {:.2}, {:?}, ground {:.2}",
                    near.edge,
                    near.across,
                    near.along,
                    near.station.place,
                    near.station.ahead,
                    near.station.height,
                    way.half,
                    way.kerb(),
                    studio_town::setback(way),
                    way.kind,
                    heights.height(at.x, at.y)
                );
            }
            None => println!("{at}: no road is close, ground {:.2}", heights.height(at.x, at.y)),
        }
    }
    println!("{} lots, {} roads around {middle}", lots.len(), roads.len());
}
